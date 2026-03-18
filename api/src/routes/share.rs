use axum::{
    extract::{Path, State},
    response::IntoResponse,
    Json,
};

use shared::{error::AppError, models::report::Report};

use crate::{error::ApiError, router::AppState};

/// GET /share/:token — public, no auth required.
pub async fn public_report(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let report = sqlx::query_as!(
        Report,
        "SELECT * FROM reports WHERE share_token = $1 AND status = 'completed'",
        token,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(Json(report))
}
