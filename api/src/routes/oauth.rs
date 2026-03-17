use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Redirect},
};
use chrono::Utc;
use serde::Deserialize;
use sqlx::Row;
use uuid::Uuid;

use shared::{error::AppError, models::user::User};

use crate::{
    error::ApiError,
    router::AppState,
    utils::{
        cookies::{self, set_refresh_token, OAUTH_STATE_COOKIE, REFRESH_TOKEN_TTL_SECS},
        jwt,
    },
};

// ─── Shared types ─────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct OAuthCallback {
    pub code: String,
    pub state: String,
}

// ─── GitHub ───────────────────────────────────────────────────────────────────

pub async fn github_initiate(State(state): State<AppState>) -> impl IntoResponse {
    let oauth_state = Uuid::new_v4().to_string();
    let redirect_uri = format!("{}/auth/oauth/github/callback", state.config.app_base_url);
    let url = format!(
        "https://github.com/login/oauth/authorize?client_id={}&redirect_uri={}&state={}&scope=user:email",
        state.config.github_client_id,
        urlencoding::encode(&redirect_uri),
        oauth_state,
    );

    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        cookies::set_oauth_state(&oauth_state, state.config.is_production()),
    );

    (headers, Redirect::temporary(&url))
}

pub async fn github_callback(
    State(state): State<AppState>,
    Query(params): Query<OAuthCallback>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    verify_oauth_state(&headers, &params.state)?;

    #[derive(Deserialize)]
    struct GithubToken {
        access_token: String,
        scope: Option<String>,
    }

    let token: GithubToken = state
        .http
        .post("https://github.com/login/oauth/access_token")
        .header("Accept", "application/json")
        .form(&[
            ("client_id", state.config.github_client_id.as_str()),
            ("client_secret", state.config.github_client_secret.as_str()),
            ("code", params.code.as_str()),
        ])
        .send()
        .await?
        .json()
        .await?;

    #[derive(Deserialize)]
    struct GithubUser {
        id: i64,
        login: String,
        name: Option<String>,
        email: Option<String>,
        avatar_url: Option<String>,
    }

    let gh_user: GithubUser = state
        .http
        .get("https://api.github.com/user")
        .bearer_auth(&token.access_token)
        .header("User-Agent", "task-tracker")
        .send()
        .await?
        .json()
        .await?;

    let email = if let Some(e) = gh_user.email.filter(|e| !e.is_empty()) {
        e
    } else {
        #[derive(Deserialize)]
        struct GithubEmail {
            email: String,
            primary: bool,
            verified: bool,
        }

        let emails: Vec<GithubEmail> = state
            .http
            .get("https://api.github.com/user/emails")
            .bearer_auth(&token.access_token)
            .header("User-Agent", "task-tracker")
            .send()
            .await?
            .json()
            .await?;

        emails
            .into_iter()
            .find(|e| e.primary && e.verified)
            .map(|e| e.email)
            .ok_or(AppError::BadRequest(
                "no verified primary email on GitHub account".into(),
            ))?
    };

    let display_name = gh_user.name.unwrap_or_else(|| gh_user.login.clone());
    let scopes: Vec<String> = token
        .scope
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .map(str::to_string)
        .collect();

    let user = find_or_create_oauth_user(
        &state,
        "github",
        &gh_user.id.to_string(),
        &email,
        &display_name,
        gh_user.avatar_url.as_deref(),
        &token.access_token,
        &scopes,
    )
    .await?;

    redirect_with_auth(user, state).await
}

// ─── Google ───────────────────────────────────────────────────────────────────

pub async fn google_initiate(State(state): State<AppState>) -> impl IntoResponse {
    let oauth_state = Uuid::new_v4().to_string();
    let redirect_uri = format!("{}/auth/oauth/google/callback", state.config.app_base_url);
    let url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope=openid+email+profile&state={}",
        state.config.google_client_id,
        urlencoding::encode(&redirect_uri),
        oauth_state,
    );

    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        cookies::set_oauth_state(&oauth_state, state.config.is_production()),
    );

    (headers, Redirect::temporary(&url))
}

pub async fn google_callback(
    State(state): State<AppState>,
    Query(params): Query<OAuthCallback>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    verify_oauth_state(&headers, &params.state)?;

    #[derive(Deserialize)]
    struct GoogleToken {
        access_token: String,
    }

    let redirect_uri = format!("{}/auth/oauth/google/callback", state.config.app_base_url);

    let token: GoogleToken = state
        .http
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("client_id", state.config.google_client_id.as_str()),
            ("client_secret", state.config.google_client_secret.as_str()),
            ("code", params.code.as_str()),
            ("grant_type", "authorization_code"),
            ("redirect_uri", redirect_uri.as_str()),
        ])
        .send()
        .await?
        .json()
        .await?;

    #[derive(Deserialize)]
    struct GoogleUser {
        id: String,
        email: String,
        name: String,
        picture: Option<String>,
        verified_email: bool,
    }

    let g_user: GoogleUser = state
        .http
        .get("https://www.googleapis.com/oauth2/v2/userinfo")
        .bearer_auth(&token.access_token)
        .send()
        .await?
        .json()
        .await?;

    if !g_user.verified_email {
        return Err(AppError::BadRequest("Google email is not verified".into()).into());
    }

    let user = find_or_create_oauth_user(
        &state,
        "google",
        &g_user.id,
        &g_user.email,
        &g_user.name,
        g_user.picture.as_deref(),
        &token.access_token,
        &[],
    )
    .await?;

    redirect_with_auth(user, state).await
}

// ─── Helpers ──────────────────────────────────────────────────────────────────

fn verify_oauth_state(headers: &HeaderMap, state_param: &str) -> Result<(), ApiError> {
    let cookie_header = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let stored = cookies::get_cookie(cookie_header, OAUTH_STATE_COOKIE)
        .ok_or(AppError::BadRequest("missing oauth state cookie".into()))?;

    if stored != state_param {
        return Err(AppError::BadRequest("oauth state mismatch".into()).into());
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn find_or_create_oauth_user(
    state: &AppState,
    provider: &str,
    provider_uid: &str,
    email: &str,
    display_name: &str,
    avatar_url: Option<&str>,
    access_token: &str,
    _scopes: &[String],
) -> Result<User, ApiError> {
    let email = email.to_lowercase();

    // 1. Existing OAuth connection for this provider + uid?
    let existing = sqlx::query(
        "SELECT user_id FROM oauth_connections WHERE provider = $1 AND provider_uid = $2",
    )
    .bind(provider)
    .bind(provider_uid)
    .fetch_optional(&state.db)
    .await?;

    let user_id: Uuid = if let Some(row) = existing {
        sqlx::query(
            "UPDATE oauth_connections SET access_token = $1 WHERE provider = $2 AND provider_uid = $3",
        )
        .bind(access_token)
        .bind(provider)
        .bind(provider_uid)
        .execute(&state.db)
        .await?;

        row.try_get("user_id")?
    } else {
        // Find user by email or create one
        let uid = if let Some(user) =
            sqlx::query_as::<_, User>("SELECT * FROM users WHERE email = $1")
                .bind(&email)
                .fetch_optional(&state.db)
                .await?
        {
            user.id
        } else {
            let new_user = sqlx::query_as::<_, User>(
                "INSERT INTO users (email, display_name, avatar_url) VALUES ($1, $2, $3) RETURNING *",
            )
            .bind(&email)
            .bind(display_name)
            .bind(avatar_url)
            .fetch_one(&state.db)
            .await?;

            new_user.id
        };

        sqlx::query(
            "INSERT INTO oauth_connections (user_id, provider, provider_uid, access_token)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(uid)
        .bind(provider)
        .bind(provider_uid)
        .bind(access_token)
        .execute(&state.db)
        .await?;

        // Backfill avatar if the user doesn't have one yet
        if avatar_url.is_some() {
            sqlx::query(
                "UPDATE users SET avatar_url = COALESCE(avatar_url, $1), updated_at = now() WHERE id = $2",
            )
            .bind(avatar_url)
            .bind(uid)
            .execute(&state.db)
            .await?;
        }

        uid
    };

    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(&state.db)
        .await?;

    Ok(user)
}

async fn redirect_with_auth(
    user: User,
    state: AppState,
) -> Result<impl IntoResponse, ApiError> {
    let _access_token =
        jwt::encode_access_token(user.id, &user.email, &state.config.jwt_secret)?;
    let refresh_token = Uuid::new_v4().to_string();
    let expires_at = Utc::now() + chrono::Duration::seconds(REFRESH_TOKEN_TTL_SECS);

    sqlx::query("INSERT INTO refresh_tokens (user_id, token, expires_at) VALUES ($1, $2, $3)")
        .bind(user.id)
        .bind(&refresh_token)
        .bind(expires_at)
        .execute(&state.db)
        .await?;

    // Set refresh cookie and redirect to frontend /auth/callback.
    // The frontend calls POST /auth/refresh to exchange the cookie for an access token.
    let redirect_url = format!("{}/auth/callback", state.config.frontend_base_url);

    let mut headers = HeaderMap::new();
    headers.insert(
        header::SET_COOKIE,
        set_refresh_token(&refresh_token, state.config.is_production()),
    );
    headers.insert(
        header::LOCATION,
        redirect_url.parse().expect("valid redirect URL"),
    );

    Ok((StatusCode::FOUND, headers))
}
