use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct GithubEvent {
    pub id: Uuid,
    pub user_id: Uuid,
    pub github_event_id: String,
    pub event_type: String,
    pub repo_full_name: String,
    pub title: Option<String>,
    pub url: String,
    pub occurred_at: DateTime<Utc>,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}
