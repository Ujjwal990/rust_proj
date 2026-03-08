use axum::{extract::State, Json};
use chrono::Utc;
use validator::Validate;

use crate::{
    error::{AppError, AppResult},
    middleware::auth::AuthUser,
    models::user::{UpdateProfileRequest, User, UserResponse},
    AppState,
};

/// `GET /api/v1/users/me` — return the authenticated user's profile.
pub async fn get_me(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> AppResult<Json<UserResponse>> {
    let user: Option<User> =
        sqlx::query_as("SELECT * FROM users WHERE id = ?")
            .bind(&auth_user.user_id)
            .fetch_optional(&state.pool)
            .await?;

    let user = user.ok_or_else(|| AppError::NotFound("User not found".into()))?;

    Ok(Json(UserResponse::from(user)))
}

/// `PATCH /api/v1/users/me` — update username or full name.
pub async fn update_me(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Json(req): Json<UpdateProfileRequest>,
) -> AppResult<Json<UserResponse>> {
    req.validate().map_err(|e| AppError::BadRequest(e.to_string()))?;

    // Guard: new username must be unique if provided
    if let Some(ref new_username) = req.username {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE username = ? AND id != ?")
                .bind(new_username)
                .bind(&auth_user.user_id)
                .fetch_one(&state.pool)
                .await?;

        if count > 0 {
            return Err(AppError::Conflict(format!(
                "Username '{}' is already taken",
                new_username
            )));
        }
    }

    let now = Utc::now().to_rfc3339();

    sqlx::query(
        "UPDATE users
            SET username   = COALESCE(?, username),
                full_name  = COALESCE(?, full_name),
                updated_at = ?
          WHERE id = ?",
    )
    .bind(&req.username)
    .bind(&req.full_name)
    .bind(&now)
    .bind(&auth_user.user_id)
    .execute(&state.pool)
    .await?;

    let updated: User = sqlx::query_as("SELECT * FROM users WHERE id = ?")
        .bind(&auth_user.user_id)
        .fetch_one(&state.pool)
        .await?;

    Ok(Json(UserResponse::from(updated)))
}
