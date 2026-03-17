use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct GithubConnection {
    pub id: Uuid,
    pub user_id: Uuid,
    pub github_user_id: i64,
    pub github_username: String,
    pub access_token: String,
    /// Nullable in the DB schema; the NOT NULL migration may not have run yet.
    pub scopes: Option<Vec<String>>,
    pub connected_at: DateTime<Utc>,
    pub last_fetched_at: Option<DateTime<Utc>>,
}

/// Safe public representation — no access_token.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GithubConnectionDto {
    pub github_username: String,
    pub scopes: Vec<String>,
    pub connected_at: DateTime<Utc>,
    pub last_fetched_at: Option<DateTime<Utc>>,
}

impl From<GithubConnection> for GithubConnectionDto {
    fn from(c: GithubConnection) -> Self {
        GithubConnectionDto {
            github_username: c.github_username,
            scopes: c.scopes.unwrap_or_default(),
            connected_at: c.connected_at,
            last_fetched_at: c.last_fetched_at,
        }
    }
}
