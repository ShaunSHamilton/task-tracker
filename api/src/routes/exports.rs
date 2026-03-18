use axum::{
    extract::{Path, State},

    response::IntoResponse,
    Json,
};
use serde_json::json;
use uuid::Uuid;

use shared::{error::AppError, jobs::pdf_export::PdfExportJob};

use crate::{error::ApiError, middleware::auth::AuthUser, router::AppState, spaces};

// ─── POST /reports/:id/export/pdf ─────────────────────────────────────────────

pub async fn create_pdf_export(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(report_id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    // Verify report ownership and completion
    let report = sqlx::query!(
        "SELECT status FROM reports WHERE id = $1 AND user_id = $2",
        report_id,
        auth.user_id,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;

    if report.status != "completed" {
        return Err(
            AppError::BadRequest("report must be completed before exporting".into()).into(),
        );
    }

    // Return existing completed export if one exists
    let existing = sqlx::query!(
        "SELECT id, status, storage_key, error_message, created_at
         FROM report_exports
         WHERE report_id = $1 AND format = 'pdf'
         ORDER BY created_at DESC
         LIMIT 1",
        report_id,
    )
    .fetch_optional(&state.db)
    .await?;

    if let Some(ref e) = existing {
        if e.status == "completed" {
            let download_url = spaces::presigned_download_url(&state.config, e.storage_key.as_deref().unwrap_or(""))
                .await
                .unwrap_or_default();
            return Ok(Json(json!({
                "id": e.id,
                "status": e.status,
                "download_url": download_url,
                "created_at": e.created_at,
            })));
        }
        if e.status == "pending" {
            return Ok(Json(json!({
                "id": e.id,
                "status": e.status,
                "download_url": null,
                "created_at": e.created_at,
            })));
        }
        // If "failed", fall through to create a new attempt
    }

    // Create new export record
    let export = sqlx::query!(
        "INSERT INTO report_exports (report_id, format, status)
         VALUES ($1, 'pdf', 'pending')
         RETURNING id, status, created_at",
        report_id,
    )
    .fetch_one(&state.db)
    .await?;

    // Enqueue job
    use apalis::prelude::Storage as _;
    let job = PdfExportJob { export_id: export.id };
    let mut queue = state.pdf_export_queue.clone();
    queue
        .push(job)
        .await
        .map_err(|e| anyhow::anyhow!("failed to enqueue pdf export job: {e}"))?;

    Ok(Json(json!({
        "id": export.id,
        "status": export.status,
        "download_url": null,
        "created_at": export.created_at,
    })))
}

// ─── GET /reports/:id/export/pdf ──────────────────────────────────────────────

pub async fn get_pdf_export(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(report_id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    // Verify ownership
    sqlx::query!(
        "SELECT id FROM reports WHERE id = $1 AND user_id = $2",
        report_id,
        auth.user_id,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;

    let export = sqlx::query!(
        "SELECT id, status, storage_key, error_message, created_at
         FROM report_exports
         WHERE report_id = $1 AND format = 'pdf'
         ORDER BY created_at DESC
         LIMIT 1",
        report_id,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;

    let download_url = if export.status == "completed" {
        let key = export.storage_key.as_deref().unwrap_or("");
        spaces::presigned_download_url(&state.config, key).await.ok()
    } else {
        None
    };

    Ok(Json(json!({
        "id": export.id,
        "status": export.status,
        "download_url": download_url,
        "error_message": export.error_message,
        "created_at": export.created_at,
    })))
}
