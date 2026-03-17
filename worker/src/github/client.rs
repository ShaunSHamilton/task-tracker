use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use reqwest::{Client, Response};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct RawEvent {
    pub id: String,
    #[serde(rename = "type")]
    pub event_type: String,
    pub repo: RawRepo,
    pub payload: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct RawRepo {
    /// Full name in the form "owner/repo"
    pub name: String,
}

pub struct GithubClient {
    token: String,
    http: Client,
}

impl GithubClient {
    pub fn new(token: String, http: Client) -> Self {
        Self { token, http }
    }

    /// Fetch a single page of the authenticated user's public events.
    /// Returns an empty vec on 304 Not Modified.
    pub async fn fetch_events_page(&self, username: &str, page: u32) -> Result<Vec<RawEvent>> {
        let url = format!(
            "https://api.github.com/users/{}/events/public?per_page=100&page={}",
            username, page
        );

        let response: Response = self
            .http
            .get(&url)
            .bearer_auth(&self.token)
            .header("User-Agent", "task-tracker/1.0")
            .header("Accept", "application/vnd.github.v3+json")
            .send()
            .await
            .context("sending request to GitHub Events API")?;

        let status = response.status();

        if status.as_u16() == 304 {
            return Ok(vec![]);
        }

        // Surface rate-limit errors so apalis can retry with backoff
        if status.as_u16() == 429 || status.as_u16() == 403 {
            let reset_ts = response
                .headers()
                .get("X-RateLimit-Reset")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            let wait = (reset_ts - Utc::now().timestamp()).max(0);
            return Err(anyhow!("GitHub rate limit hit, retry after {}s", wait));
        }

        if !status.is_success() {
            return Err(anyhow!("GitHub API returned {}", status));
        }

        // Warn when rate limit budget is low
        if let Some(remaining) = response
            .headers()
            .get("X-RateLimit-Remaining")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u32>().ok())
        {
            if remaining < 10 {
                tracing::warn!(remaining, "GitHub rate limit running low");
            }
        }

        let events = response
            .json::<Vec<RawEvent>>()
            .await
            .context("parsing GitHub Events API response")?;

        Ok(events)
    }
}
