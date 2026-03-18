use axum::{
    extract::State,
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use shared::{
    error::AppError,
    models::user::{User, UserDto},
};

use crate::{
    error::ApiError,
    middleware::auth::AuthUser,
    router::AppState,
    utils::{
        cookies::{self, REFRESH_TOKEN_COOKIE, REFRESH_TOKEN_TTL_SECS},
        jwt,
        password,
    },
};

// ─── Request / Response types ────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
    pub display_name: String,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct PasswordResetRequest {
    pub email: String,
}

#[derive(Deserialize)]
pub struct PasswordResetConfirm {
    pub token: String,
    pub new_password: String,
}

#[derive(Serialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub user: UserDto,
}

// ─── Handlers ────────────────────────────────────────────────────────────────

pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let email = req.email.trim().to_lowercase();
    if !email.contains('@') || email.len() > 254 {
        return Err(AppError::BadRequest("invalid email address".into()).into());
    }
    let display_name = req.display_name.trim().to_owned();
    if display_name.is_empty() || display_name.len() > 100 {
        return Err(AppError::BadRequest("display_name must be 1–100 characters".into()).into());
    }
    if req.password.len() < 8 || req.password.len() > 128 {
        return Err(
            AppError::BadRequest("password must be 8–128 characters".into()).into(),
        );
    }

    let password_hash = password::hash(&req.password)?;

    let user = sqlx::query_as::<_, User>(
        "INSERT INTO users (email, password_hash, display_name)
         VALUES ($1, $2, $3)
         RETURNING *",
    )
    .bind(&email)
    .bind(&password_hash)
    .bind(&display_name)
    .fetch_one(&state.db)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(ref db) if db.constraint() == Some("users_email_key") => {
            ApiError::from(AppError::Conflict("email already registered".into()))
        }
        e => ApiError::from(e),
    })?;

    issue_auth_response(user, state, StatusCode::CREATED).await
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE email = $1")
        .bind(req.email.to_lowercase().trim().to_string())
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::Unauthorized)?;

    let hash = user
        .password_hash
        .as_deref()
        .ok_or(AppError::BadRequest("this account uses OAuth login".into()))?;

    if !password::verify(&req.password, hash) {
        return Err(AppError::Unauthorized.into());
    }

    issue_auth_response(user, state, StatusCode::OK).await
}

pub async fn refresh(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let cookie_header = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let token = cookies::get_cookie(cookie_header, REFRESH_TOKEN_COOKIE)
        .ok_or(AppError::Unauthorized)?;

    // Delete and return user_id atomically (rotation: old token consumed on use)
    let row = sqlx::query(
        "DELETE FROM refresh_tokens
         WHERE token = $1 AND expires_at > now()
         RETURNING user_id",
    )
    .bind(&token)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::Unauthorized)?;

    let user_id: Uuid = row.try_get("user_id")?;

    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::Unauthorized)?;

    issue_auth_response(user, state, StatusCode::OK).await
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    let cookie_header = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    if let Some(token) = cookies::get_cookie(cookie_header, REFRESH_TOKEN_COOKIE) {
        sqlx::query("DELETE FROM refresh_tokens WHERE token = $1")
            .bind(&token)
            .execute(&state.db)
            .await?;
    }

    let mut response_headers = HeaderMap::new();
    response_headers.insert(
        header::SET_COOKIE,
        cookies::clear_refresh_token(state.config.is_production()),
    );

    Ok((StatusCode::NO_CONTENT, response_headers))
}

pub async fn me(
    State(_state): State<AppState>,
    auth: AuthUser,
) -> Result<impl IntoResponse, ApiError> {
    Ok(Json(serde_json::json!({
        "user_id": auth.user_id,
        "email": auth.email,
    })))
}

pub async fn password_reset_request(
    State(state): State<AppState>,
    Json(req): Json<PasswordResetRequest>,
) -> Result<impl IntoResponse, ApiError> {
    // Always return 204 regardless of whether email exists (prevents enumeration)
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE email = $1")
        .bind(req.email.to_lowercase().trim().to_string())
        .fetch_optional(&state.db)
        .await?;

    if let Some(user) = user {
        let token = Uuid::new_v4().to_string();
        let expires_at = Utc::now() + chrono::Duration::hours(1);

        sqlx::query(
            "INSERT INTO password_reset_tokens (user_id, token, expires_at) VALUES ($1, $2, $3)",
        )
        .bind(user.id)
        .bind(&token)
        .bind(expires_at)
        .execute(&state.db)
        .await?;

        let reset_url = format!(
            "{}/reset-password?token={}",
            state.config.frontend_base_url, token
        );

        // MVP: log the URL. Replace with email delivery in a future phase.
        tracing::info!(email = %user.email, reset_url = %reset_url, "password reset requested");
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn password_reset_confirm(
    State(state): State<AppState>,
    Json(req): Json<PasswordResetConfirm>,
) -> Result<impl IntoResponse, ApiError> {
    if req.new_password.len() < 8 {
        return Err(AppError::BadRequest("password must be at least 8 characters".into()).into());
    }

    let row = sqlx::query(
        "UPDATE password_reset_tokens
         SET used_at = now()
         WHERE token = $1 AND expires_at > now() AND used_at IS NULL
         RETURNING user_id",
    )
    .bind(&req.token)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::BadRequest("invalid or expired reset token".into()))?;

    let user_id: Uuid = row.try_get("user_id")?;
    let new_hash = password::hash(&req.new_password)?;

    sqlx::query("UPDATE users SET password_hash = $1, updated_at = now() WHERE id = $2")
        .bind(&new_hash)
        .bind(user_id)
        .execute(&state.db)
        .await?;

    // Invalidate all existing sessions for this user
    sqlx::query("DELETE FROM refresh_tokens WHERE user_id = $1")
        .bind(user_id)
        .execute(&state.db)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

async fn issue_auth_response(
    user: User,
    state: AppState,
    status: StatusCode,
) -> Result<impl IntoResponse, ApiError> {
    let access_token = jwt::encode_access_token(user.id, &user.email, &state.config.jwt_secret)?;
    let refresh_token = Uuid::new_v4().to_string();
    let expires_at = Utc::now() + chrono::Duration::seconds(REFRESH_TOKEN_TTL_SECS);

    sqlx::query(
        "INSERT INTO refresh_tokens (user_id, token, expires_at) VALUES ($1, $2, $3)",
    )
    .bind(user.id)
    .bind(&refresh_token)
    .bind(expires_at)
    .execute(&state.db)
    .await?;

    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        cookies::set_refresh_token(&refresh_token, state.config.is_production()),
    );

    let body = AuthResponse {
        access_token,
        user: user.into(),
    };

    Ok((status, headers, Json(body)))
}
