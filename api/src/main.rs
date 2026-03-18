use anyhow::Context;
use std::net::SocketAddr;
use tracing::info;

mod email;
mod error;
mod middleware;
mod router;
mod routes;
mod spaces;
mod utils;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load .env in non-production environments
    let _ = dotenvy::dotenv();

    // Initialise tracing
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "api=debug,shared=debug,tower_http=debug".into()),
        )
        .pretty()
        // .json()
        .finish();
    tracing::subscriber::set_global_default(subscriber).context("setting tracing subscriber")?;

    // Load config
    let config = shared::config::Config::from_env().context("loading config")?;
    let port = config.api_port;

    // Connect to database
    let pool = shared::db::connect(&config.database_url)
        .await
        .context("connecting to database")?;

    // Run migrations
    sqlx::migrate!("../migrations")
        .run(&pool)
        .await
        .context("running migrations")?;

    // Connect to Redis for the job queues (ConnectionManager is Clone)
    let redis_conn = apalis_redis::connect(config.redis_url.clone())
        .await
        .context("connecting to Redis")?;
    let github_sync_queue =
        apalis_redis::RedisStorage::<shared::jobs::github_sync::GithubSyncJob>::new(
            redis_conn.clone(),
        );
    let report_queue = apalis_redis::RedisStorage::<
        shared::jobs::report_generation::ReportGenerationJob,
    >::new(redis_conn.clone());
    let pdf_export_queue =
        apalis_redis::RedisStorage::<shared::jobs::pdf_export::PdfExportJob>::new(redis_conn);

    info!(env = %config.app_env, "starting api");

    let app = router::build(
        pool,
        config,
        github_sync_queue,
        report_queue,
        pdf_export_queue,
    );
    let addr = SocketAddr::from(([0, 0, 0, 0], port));

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .context("binding listener")?;

    info!(%addr, "listening");

    axum::serve(listener, app).await.context("serving")?;

    Ok(())
}
