use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::{extract::State, http::StatusCode, Json};
use chrono::Utc;
use jsonwebtoken::{encode, EncodingKey, Header};
use uuid::Uuid;
use validator::Validate;

use crate::{
    error::{AppError, AppResult},
    middleware::auth::Claims,
    models::user::{AuthResponse, LoginRequest, RegisterRequest, User, UserResponse},
    AppState,
};

/// `POST /api/v1/auth/register`
pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    req.validate().map_err(|e| AppError::BadRequest(e.to_string()))?;

    // Check username uniqueness
    let username_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE username = ?")
            .bind(&req.username)
            .fetch_one(&state.pool)
            .await?;

    if username_count > 0 {
        return Err(AppError::Conflict(format!(
            "Username '{}' is already taken",
            req.username
        )));
    }

    // Check email uniqueness
    let email_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE email = ?")
            .bind(&req.email)
            .fetch_one(&state.pool)
            .await?;

    if email_count > 0 {
        return Err(AppError::Conflict(format!(
            "Email '{}' is already registered",
            req.email
        )));
    }

    // Hash password with Argon2id
    let salt = SaltString::generate(&mut OsRng);
    let password_hash = Argon2::default()
        .hash_password(req.password.as_bytes(), &salt)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Password hashing failed: {}", e)))?
        .to_string();

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    sqlx::query(
        "INSERT INTO users (id, username, email, password_hash, full_name, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&req.username)
    .bind(&req.email)
    .bind(&password_hash)
    .bind(&req.full_name)
    .bind(&now)
    .bind(&now)
    .execute(&state.pool)
    .await?;

    let user = User {
        id,
        username: req.username,
        email: req.email,
        password_hash,
        full_name: req.full_name,
        created_at: now.clone(),
        updated_at: now,
    };

    let token = create_jwt(&user.id, &user.username, &state.config.jwt_secret, state.config.jwt_expiry_hours)?;

    Ok((
        StatusCode::CREATED,
        Json(AuthResponse {
            token,
            user: UserResponse::from(user),
        }),
    ))
}

/// `POST /api/v1/auth/login`
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> AppResult<Json<AuthResponse>> {
    let user: Option<User> =
        sqlx::query_as("SELECT * FROM users WHERE email = ?")
            .bind(&req.email)
            .fetch_optional(&state.pool)
            .await?;

    let user = user.ok_or_else(|| AppError::Unauthorized("Invalid email or password".into()))?;

    // Verify password
    let parsed_hash = PasswordHash::new(&user.password_hash)
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Corrupt password hash: {}", e)))?;

    Argon2::default()
        .verify_password(req.password.as_bytes(), &parsed_hash)
        .map_err(|_| AppError::Unauthorized("Invalid email or password".into()))?;

    let token = create_jwt(&user.id, &user.username, &state.config.jwt_secret, state.config.jwt_expiry_hours)?;

    Ok(Json(AuthResponse {
        token,
        user: UserResponse::from(user),
    }))
}

// ── Helper ───────────────────────────────────────────────────────────────────

pub fn create_jwt(
    user_id: &str,
    username: &str,
    secret: &str,
    expiry_hours: i64,
) -> AppResult<String> {
    let now = Utc::now();
    let exp = (now + chrono::Duration::hours(expiry_hours)).timestamp() as u64;
    let iat = now.timestamp() as u64;

    let claims = Claims {
        sub: user_id.to_owned(),
        username: username.to_owned(),
        iat,
        exp,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(anyhow::anyhow!("JWT encoding failed: {}", e)))
}
