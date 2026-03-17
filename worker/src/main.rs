use anyhow::Context;
use tracing::info;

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

    // Run migrations (worker also runs migrations so it can start independently)
    sqlx::migrate!("../migrations")
        .run(&pool)
        .await
        .context("running migrations")?;

    info!(env = %config.app_env, "starting worker");

    // Job processors will be registered here in Phase 2+
    // e.g. apalis::WorkerBuilder::new(storage).build_fn(handle_job).run().await

    // Keep alive until signal
    tokio::signal::ctrl_c().await.context("waiting for signal")?;
    info!("shutting down worker");

    Ok(())
}
