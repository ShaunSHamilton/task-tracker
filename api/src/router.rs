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

use crate::routes::{auth, health, oauth};
use shared::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Config,
    pub http: Client,
}

pub fn build(db: PgPool, config: Config) -> Router {
    let state = AppState {
        db,
        config,
        http: Client::new(),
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
        // OAuth
        .route("/auth/oauth/github", get(oauth::github_initiate))
        .route("/auth/oauth/github/callback", get(oauth::github_callback))
        .route("/auth/oauth/google", get(oauth::google_initiate))
        .route("/auth/oauth/google/callback", get(oauth::google_callback))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}
