use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use shared::{
    error::AppError,
    models::report::{Report, ReportSummary},
};

use crate::{error::ApiError, middleware::auth::AuthUser, router::AppState};

// ─── Request types ────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct CreateReportRequest {
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    /// Replaces the default structured-sections prompt when provided.
    pub custom_instructions: Option<String>,
    /// Org IDs whose members should be able to see this report.
    pub org_ids: Option<Vec<Uuid>>,
}

#[derive(Deserialize)]
pub struct UpdateOrgsRequest {
    pub org_ids: Vec<Uuid>,
}

#[derive(Deserialize)]
pub struct RenameReportRequest {
    pub title: String,
}

// ─── Handlers ─────────────────────────────────────────────────────────────────

pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<CreateReportRequest>,
) -> Result<impl IntoResponse, ApiError> {
    if req.period_end < req.period_start {
        return Err(AppError::BadRequest("period_end must be >= period_start".into()).into());
    }
    if let Some(ref instructions) = req.custom_instructions {
        if instructions.len() > 5000 {
            return Err(AppError::BadRequest(
                "custom_instructions must be ≤ 5000 characters".into(),
            )
            .into());
        }
    }

    // If org_ids supplied, verify the user is actually a member of each org
    if let Some(ref ids) = req.org_ids {
        if !ids.is_empty() {
            let member_count: i64 = sqlx::query_scalar!(
                "SELECT COUNT(*) FROM org_memberships
                 WHERE user_id = $1 AND org_id = ANY($2)",
                auth.user_id,
                ids as &[Uuid],
            )
            .fetch_one(&state.db)
            .await?
            .unwrap_or(0);

            if member_count != ids.len() as i64 {
                return Err(
                    AppError::BadRequest("one or more org_ids are invalid".into()).into()
                );
            }
        }
    }

    let title = format!("Report {} to {}", req.period_start, req.period_end);

    let report = sqlx::query_as!(
        Report,
        "INSERT INTO reports
            (user_id, title, period_start, period_end, custom_instructions)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING *",
        auth.user_id,
        title,
        req.period_start,
        req.period_end,
        req.custom_instructions,
    )
    .fetch_one(&state.db)
    .await?;

    // Set org visibility
    if let Some(ids) = req.org_ids.as_ref().filter(|v| !v.is_empty()) {
        sqlx::query!(
            "INSERT INTO report_org_visibility (report_id, org_id)
             SELECT $1, unnest($2::uuid[])
             ON CONFLICT DO NOTHING",
            report.id,
            ids as &[Uuid],
        )
        .execute(&state.db)
        .await?;
    }

    // Enqueue the generation job
    use apalis::prelude::Storage as _;
    let job = shared::jobs::report_generation::ReportGenerationJob {
        report_id: report.id,
    };
    let mut queue = state.report_queue.clone();
    queue
        .push(job)
        .await
        .map_err(|e| anyhow::anyhow!("failed to enqueue report job: {e}"))?;

    Ok((StatusCode::CREATED, Json(report)))
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<impl IntoResponse, ApiError> {
    let reports = sqlx::query_as!(
        ReportSummary,
        "SELECT id, title, period_start, period_end, status, generated_at, created_at
         FROM reports
         WHERE user_id = $1
         ORDER BY created_at DESC
         LIMIT 50",
        auth.user_id,
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(json!({ "reports": reports })))
}

pub async fn get(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(report_id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    let report = sqlx::query_as!(
        Report,
        "SELECT * FROM reports WHERE id = $1 AND user_id = $2",
        report_id,
        auth.user_id,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(Json(report))
}

pub async fn rename(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(report_id): Path<Uuid>,
    Json(req): Json<RenameReportRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let title = req.title.trim().to_string();
    if title.is_empty() {
        return Err(AppError::BadRequest("title must not be empty".into()).into());
    }
    if title.len() > 200 {
        return Err(AppError::BadRequest("title must be ≤ 200 characters".into()).into());
    }

    let result = sqlx::query!(
        "UPDATE reports SET title = $1 WHERE id = $2 AND user_id = $3",
        title,
        report_id,
        auth.user_id,
    )
    .execute(&state.db)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound.into());
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(report_id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    let result = sqlx::query!(
        "DELETE FROM reports WHERE id = $1 AND user_id = $2",
        report_id,
        auth.user_id,
    )
    .execute(&state.db)
    .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound.into());
    }

    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_orgs(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(report_id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    // Verify ownership
    let exists = sqlx::query_scalar!(
        "SELECT 1 FROM reports WHERE id = $1 AND user_id = $2",
        report_id,
        auth.user_id,
    )
    .fetch_optional(&state.db)
    .await?;

    if exists.is_none() {
        return Err(AppError::NotFound.into());
    }

    let org_ids: Vec<Uuid> = sqlx::query_scalar!(
        "SELECT org_id FROM report_org_visibility WHERE report_id = $1",
        report_id,
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(json!({ "org_ids": org_ids })))
}

pub async fn update_orgs(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(report_id): Path<Uuid>,
    Json(req): Json<UpdateOrgsRequest>,
) -> Result<impl IntoResponse, ApiError> {
    // Verify ownership
    let exists = sqlx::query_scalar!(
        "SELECT 1 FROM reports WHERE id = $1 AND user_id = $2",
        report_id,
        auth.user_id,
    )
    .fetch_optional(&state.db)
    .await?;

    if exists.is_none() {
        return Err(AppError::NotFound.into());
    }

    // Verify user is a member of all provided orgs
    if !req.org_ids.is_empty() {
        let member_count: i64 = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM org_memberships
             WHERE user_id = $1 AND org_id = ANY($2)",
            auth.user_id,
            &req.org_ids as &[Uuid],
        )
        .fetch_one(&state.db)
        .await?
        .unwrap_or(0);

        if member_count != req.org_ids.len() as i64 {
            return Err(AppError::BadRequest("one or more org_ids are invalid".into()).into());
        }
    }

    // Replace visibility in a transaction
    let mut tx = state.db.begin().await?;

    sqlx::query!(
        "DELETE FROM report_org_visibility WHERE report_id = $1",
        report_id,
    )
    .execute(&mut *tx)
    .await?;

    if !req.org_ids.is_empty() {
        sqlx::query!(
            "INSERT INTO report_org_visibility (report_id, org_id)
             SELECT $1, unnest($2::uuid[])
             ON CONFLICT DO NOTHING",
            report_id,
            &req.org_ids as &[Uuid],
        )
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn share(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(report_id): Path<Uuid>,
) -> Result<impl IntoResponse, ApiError> {
    // Generate a short 16-char URL-safe token (idempotent — keep existing token if already shared)
    let new_token = &Uuid::new_v4().simple().to_string()[..16];

    let report = sqlx::query_as!(
        Report,
        "UPDATE reports
         SET share_token = COALESCE(share_token, $1),
             shared_at   = COALESCE(shared_at, now())
         WHERE id = $2 AND user_id = $3
         RETURNING *",
        new_token,
        report_id,
        auth.user_id,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;

    let token = report.share_token.as_deref().unwrap_or(new_token);
    let url = format!("{}/share/{}", state.config.frontend_base_url, token);

    Ok(Json(json!({ "url": url, "token": token })))
}
