use axum::{extract::State, http::StatusCode, Json};
use serde_json::{json, Value};

use crate::router::AppState;

pub async fn handler(State(state): State<AppState>) -> (StatusCode, Json<Value>) {
    let db_ok = sqlx::query("SELECT 1")
        .execute(&state.db)
        .await
        .is_ok();

    let status = if db_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    (status, Json(json!({ "status": if db_ok { "ok" } else { "degraded" }, "db": db_ok })))
}
