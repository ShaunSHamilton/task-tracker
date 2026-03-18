use apalis_redis::RedisStorage;
use axum::{
    routing::{get, post},
    Router,
};
use reqwest::Client;
use sqlx::PgPool;
use tower_http::{
    cors::{Any, CorsLayer},
    trace::TraceLayer,
};

use crate::routes::{auth, github, health, oauth, orgs, reports, share};
use shared::{
    config::Config,
    jobs::{github_sync::GithubSyncJob, report_generation::ReportGenerationJob},
};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Config,
    pub http: Client,
    pub github_sync_queue: RedisStorage<GithubSyncJob>,
    pub report_queue: RedisStorage<ReportGenerationJob>,
}

pub fn build(
    db: PgPool,
    config: Config,
    github_sync_queue: RedisStorage<GithubSyncJob>,
    report_queue: RedisStorage<ReportGenerationJob>,
) -> Router {
    let state = AppState {
        db,
        config,
        http: Client::new(),
        github_sync_queue,
        report_queue,
    };

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        // Health
        .route("/health", get(health::handler))
        // Auth
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/me", get(auth::me))
        .route("/auth/password/request", post(auth::password_reset_request))
        .route("/auth/password/reset", post(auth::password_reset_confirm))
        // OAuth (login / account connection)
        .route("/auth/oauth/github", get(oauth::github_initiate))
        .route("/auth/oauth/github/callback", get(oauth::github_callback))
        .route("/auth/oauth/google", get(oauth::google_initiate))
        .route("/auth/oauth/google/callback", get(oauth::google_callback))
        // GitHub sync
        .route("/github/connect/start", post(github::connect_start))
        .route("/github/connect/callback", get(github::connect_callback))
        .route("/github/sync", post(github::trigger_sync))
        .route("/github/status", get(github::status))
        // Reports
        .route("/reports", post(reports::create).get(reports::list))
        .route("/reports/:id", get(reports::get))
        .route("/reports/:id/share", post(reports::share))
        // Organisations
        .route("/orgs", post(orgs::create).get(orgs::list))
        .route("/orgs/:slug", get(orgs::detail))
        .route("/orgs/:slug/invites", post(orgs::invite))
        .route("/orgs/:slug/reports", get(orgs::list_reports))
        // Invite accept — literal "invites" segment takes precedence over :slug
        .route("/orgs/invites/:token/accept", post(orgs::accept_invite))
        // Public share (no auth)
        .route("/share/:token", get(share::public_report))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}
