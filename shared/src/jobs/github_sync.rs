use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Job payload enqueued when a user requests a GitHub sync.
/// The worker picks this up and fetches events via the GitHub Events API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GithubSyncJob {
    pub user_id: Uuid,
}
