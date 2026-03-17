use anyhow::Context;
use apalis::prelude::Data;
use reqwest::Client;
use sqlx::PgPool;
use tracing::{info, warn};
use uuid::Uuid;

use shared::jobs::github_sync::GithubSyncJob;

use crate::github::{client::GithubClient, normalize};

pub async fn handle(
    job: GithubSyncJob,
    pool: Data<PgPool>,
) -> Result<(), anyhow::Error> {
    let user_id = job.user_id;
    info!(%user_id, "starting GitHub sync");

    let http = Client::new();
    run_sync(user_id, &pool, &http)
        .await
        .with_context(|| format!("github sync failed for user {user_id}"))?;

    info!(%user_id, "GitHub sync completed");
    Ok(())
}

async fn run_sync(user_id: Uuid, pool: &PgPool, http: &Client) -> anyhow::Result<()> {
    let conn = sqlx::query!(
        "SELECT github_username, access_token, last_fetched_at
         FROM github_connections WHERE user_id = $1",
        user_id
    )
    .fetch_optional(pool)
    .await
    .context("fetching github connection")?
    .ok_or_else(|| anyhow::anyhow!("no GitHub connection for user {}", user_id))?;

    let client = GithubClient::new(conn.access_token.clone(), http.clone());
    let last_fetched_at = conn.last_fetched_at;
    let username = conn.github_username.clone();
    let mut inserted: u32 = 0;

    // GitHub Events API returns at most 300 events (3 pages × 100).
    // We stop early once we hit events older than our last-fetched cursor.
    'pages: for page in 1u32..=3 {
        let events = client
            .fetch_events_page(&username, page)
            .await
            .with_context(|| format!("fetching events page {page}"))?;

        if events.is_empty() {
            break;
        }

        for raw in &events {
            if let Some(last) = last_fetched_at {
                if raw.created_at <= last {
                    break 'pages;
                }
            }

            let Some(event) = normalize::normalize(raw) else {
                continue;
            };

            let result = sqlx::query!(
                "INSERT INTO github_events
                    (user_id, github_event_id, event_type, repo_full_name,
                     title, url, occurred_at, metadata)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                 ON CONFLICT (github_event_id) DO NOTHING",
                user_id,
                event.github_event_id,
                event.event_type,
                event.repo_full_name,
                event.title,
                event.url,
                event.occurred_at,
                event.metadata,
            )
            .execute(pool)
            .await
            .context("inserting github event")?;

            if result.rows_affected() > 0 {
                inserted += 1;
            }
        }

        // Fewer than 100 results means this is the last page
        if events.len() < 100 {
            break;
        }
    }

    sqlx::query!(
        "UPDATE github_connections SET last_fetched_at = now() WHERE user_id = $1",
        user_id
    )
    .execute(pool)
    .await
    .context("updating last_fetched_at")?;

    if inserted == 0 {
        warn!(%user_id, "sync complete — no new events");
    } else {
        info!(%user_id, inserted, "sync complete");
    }

    Ok(())
}
