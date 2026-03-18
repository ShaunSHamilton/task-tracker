use anyhow::Context;
use apalis::prelude::Data;
use reqwest::Client;
use sqlx::PgPool;
use std::sync::Arc;
use tracing::{error, info};

use shared::jobs::report_generation::ReportGenerationJob;

use crate::{
    github::client::GithubClient,
    report::{
        anthropic::AnthropicProvider,
        generator::{EventSummary, ReportContext, ReportGenerator},
    },
};

/// Shared state injected into the report generation worker via a single `Data<T>`.
/// Apalis's `WorkerFactoryFn` supports exactly one `Data<T>` extractor per handler.
pub struct ReportWorkerState {
    pub pool: PgPool,
    pub anthropic: AnthropicProvider,
    pub http: Client,
}

pub async fn handle(
    job: ReportGenerationJob,
    state: Data<Arc<ReportWorkerState>>,
) -> Result<(), anyhow::Error> {
    let report_id = job.report_id;
    info!(%report_id, "starting report generation");

    sqlx::query!(
        "UPDATE reports SET status = 'generating', updated_at = now() WHERE id = $1",
        report_id
    )
    .execute(&state.pool)
    .await
    .context("setting report status to generating")?;

    match run_generation(report_id, &state.pool, &state.anthropic, &state.http).await {
        Ok(content_md) => {
            sqlx::query!(
                "UPDATE reports
                 SET status = 'completed', content_md = $1, generated_at = now(), updated_at = now()
                 WHERE id = $2",
                content_md,
                report_id,
            )
            .execute(&state.pool)
            .await
            .context("saving completed report")?;

            info!(%report_id, "report generation completed");
        }
        Err(e) => {
            error!(%report_id, error = %e, "report generation failed");

            let msg = e.to_string();
            sqlx::query!(
                "UPDATE reports SET status = 'failed', error_message = $1, updated_at = now() WHERE id = $2",
                msg,
                report_id,
            )
            .execute(&state.pool)
            .await
            .context("saving failed report status")?;
        }
    }

    // Always return Ok — failures are surfaced via the report's status field.
    Ok(())
}

async fn run_generation(
    report_id: uuid::Uuid,
    pool: &PgPool,
    anthropic: &AnthropicProvider,
    http: &Client,
) -> anyhow::Result<String> {
    let report = sqlx::query!(
        "SELECT user_id, period_start, period_end, custom_instructions FROM reports WHERE id = $1",
        report_id
    )
    .fetch_optional(pool)
    .await
    .context("fetching report")?
    .ok_or_else(|| anyhow::anyhow!("report {} not found", report_id))?;

    let display_name = sqlx::query_scalar!(
        "SELECT display_name FROM users WHERE id = $1",
        report.user_id
    )
    .fetch_one(pool)
    .await
    .context("fetching user display name")?;

    // Fetch GitHub events on-demand for the report period
    let events = match sqlx::query!(
        "SELECT access_token, github_username FROM github_connections WHERE user_id = $1",
        report.user_id
    )
    .fetch_optional(pool)
    .await
    .context("fetching github connection")?
    {
        Some(conn) => {
            let client = GithubClient::new(conn.access_token, http.clone());
            client
                .fetch_events_for_period(
                    &conn.github_username,
                    report.period_start,
                    report.period_end,
                )
                .await
                .context("fetching github events for period")?
                .into_iter()
                .map(|e| EventSummary {
                    event_type: e.event_type,
                    repo_full_name: e.repo_full_name,
                    title: e.title,
                    occurred_at: e.occurred_at,
                })
                .collect()
        }
        None => vec![],
    };

    let ctx = ReportContext {
        user_display_name: display_name,
        period_start: report.period_start,
        period_end: report.period_end,
        events,
        custom_instructions: report.custom_instructions,
    };

    anthropic.generate(&ctx).await
}
