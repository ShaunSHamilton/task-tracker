use anyhow::Context;
use apalis::prelude::Data;
use sqlx::PgPool;
use std::sync::Arc;
use tracing::{error, info};

use shared::jobs::report_generation::ReportGenerationJob;

use crate::report::{
    anthropic::AnthropicProvider,
    generator::{EventSummary, ReportContext, ReportGenerator},
};

/// Shared state injected into the report generation worker via a single `Data<T>`.
/// Apalis's `WorkerFactoryFn` supports exactly one `Data<T>` extractor per handler.
pub struct ReportWorkerState {
    pub pool: PgPool,
    pub anthropic: AnthropicProvider,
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

    match run_generation(report_id, &state.pool, &state.anthropic).await {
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

    let rows = sqlx::query!(
        "SELECT event_type, repo_full_name, title, occurred_at
         FROM github_events
         WHERE user_id = $1
           AND occurred_at::date >= $2
           AND occurred_at::date <= $3
         ORDER BY occurred_at DESC",
        report.user_id,
        report.period_start,
        report.period_end,
    )
    .fetch_all(pool)
    .await
    .context("fetching github events")?;

    let events: Vec<EventSummary> = rows
        .into_iter()
        .map(|r| EventSummary {
            event_type: r.event_type,
            repo_full_name: r.repo_full_name,
            title: r.title,
            occurred_at: r.occurred_at,
        })
        .collect();

    let ctx = ReportContext {
        user_display_name: display_name,
        period_start: report.period_start,
        period_end: report.period_end,
        events,
        custom_instructions: report.custom_instructions,
    };

    anthropic.generate(&ctx).await
}
