use anyhow::Context;
use apalis::prelude::{Monitor, WorkerBuilder, WorkerFactoryFn};
use apalis_redis::RedisStorage;
use std::sync::Arc;
use tracing::info;

mod github;
mod jobs;
mod report;
mod spaces;

use shared::jobs::{
    github_sync::GithubSyncJob,
    pdf_export::PdfExportJob,
    report_generation::ReportGenerationJob,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();

    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "worker=debug,shared=debug".into()),
        )
        .json()
        .finish();
    tracing::subscriber::set_global_default(subscriber).context("setting tracing subscriber")?;

    let config = shared::config::Config::from_env().context("loading config")?;

    let pool = shared::db::connect(&config.database_url)
        .await
        .context("connecting to database")?;

    sqlx::migrate!("../migrations")
        .run(&pool)
        .await
        .context("running migrations")?;

    let report_state = Arc::new(jobs::report_generation::ReportWorkerState {
        pool: pool.clone(),
        anthropic: report::anthropic::AnthropicProvider::new(config.anthropic_api_key.clone()),
    });

    let pdf_state = Arc::new(jobs::pdf_export::PdfWorkerState {
        pool: pool.clone(),
        config: config.clone(),
    });

    let redis_conn = apalis_redis::connect(config.redis_url.clone())
        .await
        .context("connecting to Redis")?;
    let github_storage = RedisStorage::<GithubSyncJob>::new(redis_conn.clone());
    let report_storage = RedisStorage::<ReportGenerationJob>::new(redis_conn.clone());
    let pdf_storage = RedisStorage::<PdfExportJob>::new(redis_conn);

    info!(env = %config.app_env, "starting worker");

    Monitor::new()
        .register(
            WorkerBuilder::new("github-sync-worker")
                .data(pool.clone())
                .backend(github_storage)
                .build_fn(jobs::github_sync::handle),
        )
        .register(
            WorkerBuilder::new("report-generation-worker")
                .data(report_state)
                .backend(report_storage)
                .build_fn(jobs::report_generation::handle),
        )
        .register(
            WorkerBuilder::new("pdf-export-worker")
                .data(pdf_state)
                .backend(pdf_storage)
                .build_fn(jobs::pdf_export::handle),
        )
        .run()
        .await
        .context("running worker monitor")?;

    Ok(())
}
