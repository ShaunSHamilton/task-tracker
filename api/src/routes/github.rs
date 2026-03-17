use axum::{
    extract::{Query, State},
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use shared::{error::AppError, models::github_connection::GithubConnectionDto};

use crate::{
    error::ApiError,
    middleware::auth::AuthUser,
    router::AppState,
    utils::jwt,
};

// ─── Connect GitHub OAuth flow ────────────────────────────────────────────────

/// Returns a GitHub OAuth URL. The frontend redirects the browser to this URL.
/// Embeds the authenticated user_id in a signed JWT state parameter so we can
/// recover it in the callback without server-side session storage.
pub async fn connect_start(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<impl IntoResponse, ApiError> {
    let connect_state = jwt::encode_connect_state(auth.user_id, &state.config.jwt_secret)
        .map_err(anyhow::Error::from)?;

    let redirect_uri = format!("{}/github/connect/callback", state.config.app_base_url);
    let url = format!(
        "https://github.com/login/oauth/authorize?client_id={}&redirect_uri={}&scope=public_repo&state={}",
        state.config.github_client_id,
        urlencoding::encode(&redirect_uri),
        urlencoding::encode(&connect_state),
    );

    Ok(Json(json!({ "url": url })))
}

/// GitHub redirects here after the user authorises access.
/// Exchanges the OAuth code for an access token and upserts `github_connections`.
#[derive(Deserialize)]
pub struct ConnectCallback {
    pub code: String,
    pub state: String,
}

pub async fn connect_callback(
    State(state): State<AppState>,
    Query(params): Query<ConnectCallback>,
) -> Result<impl IntoResponse, ApiError> {
    // Verify and decode the state JWT to recover the user_id
    let claims = jwt::decode_connect_state(&params.state, &state.config.jwt_secret)
        .map_err(|_| AppError::BadRequest("invalid or expired connect state".into()))?;

    let user_id = Uuid::parse_str(&claims.sub)
        .map_err(|_| AppError::BadRequest("malformed user_id in state".into()))?;

    // Exchange OAuth code for access token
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

    // Fetch the GitHub user's profile
    #[derive(Deserialize)]
    struct GithubUser {
        id: i64,
        login: String,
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

    let scopes: Vec<String> = token
        .scope
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();

    // Upsert the github_connections row
    sqlx::query!(
        "INSERT INTO github_connections
            (user_id, github_user_id, github_username, access_token, scopes)
         VALUES ($1, $2, $3, $4, $5)
         ON CONFLICT (user_id) DO UPDATE SET
            github_user_id  = EXCLUDED.github_user_id,
            github_username = EXCLUDED.github_username,
            access_token    = EXCLUDED.access_token,
            scopes          = EXCLUDED.scopes,
            connected_at    = now()",
        user_id,
        gh_user.id,
        gh_user.login,
        token.access_token,
        &scopes,
    )
    .execute(&state.db)
    .await?;

    // Redirect to the frontend dashboard
    let redirect_url = format!("{}/dashboard", state.config.frontend_base_url);
    let mut headers = axum::http::HeaderMap::new();
    headers.insert(
        header::LOCATION,
        redirect_url.parse().expect("valid redirect URL"),
    );

    Ok((StatusCode::FOUND, headers))
}

// ─── Sync ─────────────────────────────────────────────────────────────────────

/// Enqueue a GitHub sync job for the authenticated user.
pub async fn trigger_sync(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<impl IntoResponse, ApiError> {
    use apalis::prelude::Storage as _;

    // Confirm the user has a github_connections row before queuing
    let connected = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM github_connections WHERE user_id = $1)",
        auth.user_id
    )
    .fetch_one(&state.db)
    .await?
    .unwrap_or(false);

    if !connected {
        return Err(AppError::BadRequest("GitHub account not connected".into()).into());
    }

    let job = shared::jobs::github_sync::GithubSyncJob {
        user_id: auth.user_id,
    };

    let mut queue = state.github_sync_queue.clone();
    queue
        .push(job)
        .await
        .map_err(|e| anyhow::anyhow!("failed to enqueue sync job: {e}"))?;

    Ok((StatusCode::ACCEPTED, Json(json!({ "queued": true }))))
}

// ─── Status ───────────────────────────────────────────────────────────────────

/// Returns the current GitHub connection status for the authenticated user.
pub async fn status(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<impl IntoResponse, ApiError> {
    let connection = sqlx::query_as!(
        shared::models::github_connection::GithubConnection,
        "SELECT * FROM github_connections WHERE user_id = $1",
        auth.user_id
    )
    .fetch_optional(&state.db)
    .await?;

    match connection {
        None => Ok(Json(json!({ "connected": false }))),
        Some(conn) => {
            let dto: GithubConnectionDto = conn.into();
            Ok(Json(json!({ "connected": true, "connection": dto })))
        }
    }
}
