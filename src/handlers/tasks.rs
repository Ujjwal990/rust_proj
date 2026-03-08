use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use uuid::Uuid;
use validator::Validate;

use crate::{
    error::{AppError, AppResult},
    middleware::auth::AuthUser,
    models::task::{
        CreateTaskRequest, Paginated, Task, TaskListQuery, UpdateTaskRequest,
        VALID_PRIORITIES, VALID_STATUSES,
    },
    AppState,
};

// ── List tasks ───────────────────────────────────────────────────────────────

/// `GET /api/v1/tasks`
///
/// Returns all tasks owned by or assigned to the authenticated user,
/// with optional `status` / `priority` filters and cursor-free pagination.
pub async fn list_tasks(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(q): Query<TaskListQuery>,
) -> AppResult<Json<Paginated<Task>>> {
    let page     = q.page.unwrap_or(1).max(1);
    let per_page = q.per_page.unwrap_or(20).clamp(1, 100);
    let offset   = (page - 1) * per_page;

    // Dynamic filters — we build the WHERE clause incrementally.
    // For brevity we handle them with CASE expressions in SQL.
    let status_filter   = q.status.as_deref().unwrap_or("%");   // '%' means "any" in LIKE
    let priority_filter = q.priority.as_deref().unwrap_or("%");

    let tasks: Vec<Task> = sqlx::query_as(
        "SELECT * FROM tasks
          WHERE (owner_id = ? OR assignee_id = ?)
            AND status   LIKE ?
            AND priority LIKE ?
          ORDER BY created_at DESC
          LIMIT ? OFFSET ?",
    )
    .bind(&auth_user.user_id)
    .bind(&auth_user.user_id)
    .bind(status_filter)
    .bind(priority_filter)
    .bind(per_page as i64)
    .bind(offset as i64)
    .fetch_all(&state.pool)
    .await?;

    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM tasks
          WHERE (owner_id = ? OR assignee_id = ?)
            AND status   LIKE ?
            AND priority LIKE ?",
    )
    .bind(&auth_user.user_id)
    .bind(&auth_user.user_id)
    .bind(status_filter)
    .bind(priority_filter)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(Paginated::new(tasks, total, page, per_page)))
}

// ── Create task ──────────────────────────────────────────────────────────────

/// `POST /api/v1/tasks`
pub async fn create_task(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(req): Json<CreateTaskRequest>,
) -> AppResult<(StatusCode, Json<Task>)> {
    req.validate().map_err(|e| AppError::BadRequest(e.to_string()))?;

    let status   = req.status.unwrap_or_else(|| "todo".into());
    let priority = req.priority.unwrap_or_else(|| "medium".into());

    validate_status(&status)?;
    validate_priority(&priority)?;

    // Validate assignee exists when provided
    if let Some(ref assignee_id) = req.assignee_id {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE id = ?")
                .bind(assignee_id)
                .fetch_one(&state.pool)
                .await?;
        if count == 0 {
            return Err(AppError::BadRequest(format!("Assignee '{}' not found", assignee_id)));
        }
    }

    let id  = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    sqlx::query(
        "INSERT INTO tasks
             (id, title, description, status, priority, owner_id, assignee_id, due_date, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&req.title)
    .bind(&req.description)
    .bind(&status)
    .bind(&priority)
    .bind(&auth_user.user_id)
    .bind(&req.assignee_id)
    .bind(&req.due_date)
    .bind(&now)
    .bind(&now)
    .execute(&state.pool)
    .await?;

    let task = fetch_task_or_404(&state, &id).await?;
    Ok((StatusCode::CREATED, Json(task)))
}

// ── Get single task ──────────────────────────────────────────────────────────

/// `GET /api/v1/tasks/:id`
pub async fn get_task(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(task_id): Path<String>,
) -> AppResult<Json<Task>> {
    let task = fetch_task_or_404(&state, &task_id).await?;
    ensure_can_read(&task, &auth_user)?;
    Ok(Json(task))
}

// ── Update task ──────────────────────────────────────────────────────────────

/// `PUT /api/v1/tasks/:id`
pub async fn update_task(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(task_id): Path<String>,
    Json(req): Json<UpdateTaskRequest>,
) -> AppResult<Json<Task>> {
    req.validate().map_err(|e| AppError::BadRequest(e.to_string()))?;
    validate_status(&req.status)?;
    validate_priority(&req.priority)?;

    let task = fetch_task_or_404(&state, &task_id).await?;
    ensure_owner(&task, &auth_user)?;

    // Validate new assignee when changing
    if let Some(ref assignee_id) = req.assignee_id {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE id = ?")
                .bind(assignee_id)
                .fetch_one(&state.pool)
                .await?;
        if count == 0 {
            return Err(AppError::BadRequest(format!("Assignee '{}' not found", assignee_id)));
        }
    }

    let now = Utc::now().to_rfc3339();

    sqlx::query(
        "UPDATE tasks
            SET title       = ?,
                description = ?,
                status      = ?,
                priority    = ?,
                assignee_id = ?,
                due_date    = ?,
                updated_at  = ?
          WHERE id = ?",
    )
    .bind(&req.title)
    .bind(&req.description)
    .bind(&req.status)
    .bind(&req.priority)
    .bind(&req.assignee_id)
    .bind(&req.due_date)
    .bind(&now)
    .bind(&task_id)
    .execute(&state.pool)
    .await?;

    let updated = fetch_task_or_404(&state, &task_id).await?;
    Ok(Json(updated))
}

// ── Delete task ──────────────────────────────────────────────────────────────

/// `DELETE /api/v1/tasks/:id`
pub async fn delete_task(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(task_id): Path<String>,
) -> AppResult<StatusCode> {
    let task = fetch_task_or_404(&state, &task_id).await?;
    ensure_owner(&task, &auth_user)?;

    sqlx::query("DELETE FROM tasks WHERE id = ?")
        .bind(&task_id)
        .execute(&state.pool)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

// ── Private helpers ──────────────────────────────────────────────────────────

async fn fetch_task_or_404(state: &AppState, task_id: &str) -> AppResult<Task> {
    sqlx::query_as("SELECT * FROM tasks WHERE id = ?")
        .bind(task_id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Task '{}' not found", task_id)))
}

fn ensure_owner(task: &Task, auth: &AuthUser) -> AppResult<()> {
    if task.owner_id != auth.user_id {
        return Err(AppError::Forbidden(
            "Only the task owner can perform this action".into(),
        ));
    }
    Ok(())
}

fn ensure_can_read(task: &Task, auth: &AuthUser) -> AppResult<()> {
    if task.owner_id != auth.user_id
        && task.assignee_id.as_deref() != Some(&auth.user_id)
    {
        return Err(AppError::Forbidden("You do not have access to this task".into()));
    }
    Ok(())
}

fn validate_status(s: &str) -> AppResult<()> {
    if !VALID_STATUSES.contains(&s) {
        return Err(AppError::BadRequest(format!(
            "Invalid status '{}'. Must be one of: {}",
            s,
            VALID_STATUSES.join(", ")
        )));
    }
    Ok(())
}

fn validate_priority(p: &str) -> AppResult<()> {
    if !VALID_PRIORITIES.contains(&p) {
        return Err(AppError::BadRequest(format!(
            "Invalid priority '{}'. Must be one of: {}",
            p,
            VALID_PRIORITIES.join(", ")
        )));
    }
    Ok(())
}
