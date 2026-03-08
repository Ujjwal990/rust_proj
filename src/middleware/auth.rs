use axum::{
    async_trait,
    extract::FromRequestParts,
    http::{request::Parts, HeaderMap},
};
use jsonwebtoken::{decode, Algorithm, DecodingKey, Validation};
use serde::{Deserialize, Serialize};

use crate::{
    config::Config,
    error::AppError,
};

/// JWT claims stored in the token payload.
#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    /// Subject: user ID
    pub sub: String,
    pub username: String,
    /// Issued-at (Unix timestamp)
    pub iat: u64,
    /// Expiration (Unix timestamp)
    pub exp: u64,
}

/// Axum extractor that validates the Bearer JWT and exposes the caller's identity.
///
/// Usage in handlers:
/// ```ignore
/// async fn my_handler(auth: AuthUser, ...) -> AppResult<...> { ... }
/// ```
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: String,
    pub username: String,
}

/// Helper: extract and validate the JWT from the `Authorization: Bearer <token>` header.
pub fn validate_token(headers: &HeaderMap, jwt_secret: &str) -> Result<Claims, AppError> {
    let auth_value = headers
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::Unauthorized("Missing Authorization header".into()))?;

    let token = auth_value
        .strip_prefix("Bearer ")
        .ok_or_else(|| AppError::Unauthorized("Authorization header must start with 'Bearer '".into()))?;

    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(jwt_secret.as_bytes()),
        &Validation::new(Algorithm::HS256),
    )
    .map_err(|e| AppError::Unauthorized(format!("Invalid token: {}", e)))?;

    Ok(token_data.claims)
}

// We need to pull the Config out of the axum state inside the extractor.
// `FromRef<S>` lets us be generic over any state that *contains* a Config.
use axum::extract::FromRef;

#[async_trait]
impl<S> FromRequestParts<S> for AuthUser
where
    Config: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let config = Config::from_ref(state);
        let claims = validate_token(&parts.headers, &config.jwt_secret)?;

        Ok(AuthUser {
            user_id: claims.sub,
            username: claims.username,
        })
    }
}
