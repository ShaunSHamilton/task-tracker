use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use shared::{
    error::AppError,
    models::organisation::{OrgMemberView, OrgReportSummary, Organisation},
};

use crate::{email, error::ApiError, middleware::auth::AuthUser, router::AppState};

// ─── Slug helpers ─────────────────────────────────────────────────────────────

fn slugify(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

async fn unique_slug(db: &PgPool, name: &str) -> anyhow::Result<String> {
    let base = slugify(name);
    if base.is_empty() {
        anyhow::bail!("name produces an empty slug");
    }

    let exists: bool = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 FROM organisations WHERE slug = $1)",
        base
    )
    .fetch_one(db)
    .await?
    .unwrap_or(false);

    if !exists {
        return Ok(base);
    }

    for i in 2i32..=99 {
        let candidate = format!("{base}-{i}");
        let exists: bool = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM organisations WHERE slug = $1)",
            candidate
        )
        .fetch_one(db)
        .await?
        .unwrap_or(false);
        if !exists {
            return Ok(candidate);
        }
    }

    anyhow::bail!("could not generate a unique slug for '{name}'")
}

// ─── Create org ───────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct CreateOrgRequest {
    pub name: String,
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<CreateOrgRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let name = req.name.trim().to_owned();
    if name.is_empty() || name.len() > 100 {
        return Err(AppError::BadRequest("name must be 1–100 characters".into()).into());
    }

    let slug = unique_slug(&state.db, &name).await?;

    let org = sqlx::query_as!(
        Organisation,
        "INSERT INTO organisations (name, slug) VALUES ($1, $2) RETURNING id, name, slug, created_at",
        name,
        slug,
    )
    .fetch_one(&state.db)
    .await?;

    sqlx::query!(
        "INSERT INTO org_memberships (org_id, user_id, role) VALUES ($1, $2, 'admin')",
        org.id,
        auth.user_id,
    )
    .execute(&state.db)
    .await?;

    Ok((StatusCode::CREATED, Json(org)))
}

// ─── List orgs ────────────────────────────────────────────────────────────────

pub async fn list(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<impl IntoResponse, ApiError> {
    let orgs = sqlx::query_as!(
        Organisation,
        "SELECT o.id, o.name, o.slug, o.created_at
         FROM organisations o
         JOIN org_memberships om ON om.org_id = o.id
         WHERE om.user_id = $1
         ORDER BY o.name",
        auth.user_id,
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(json!({ "orgs": orgs })))
}

// ─── Org detail (members) ─────────────────────────────────────────────────────

pub async fn detail(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(slug): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    // Verify caller is a member and fetch org
    let org = sqlx::query_as!(
        Organisation,
        "SELECT o.id, o.name, o.slug, o.created_at
         FROM organisations o
         JOIN org_memberships om ON om.org_id = o.id AND om.user_id = $1
         WHERE o.slug = $2",
        auth.user_id,
        slug,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;

    let members = sqlx::query_as!(
        OrgMemberView,
        "SELECT u.id as user_id, u.email, u.display_name, u.avatar_url,
                om.role, om.created_at as joined_at
         FROM org_memberships om
         JOIN users u ON u.id = om.user_id
         WHERE om.org_id = $1
         ORDER BY om.created_at",
        org.id,
    )
    .fetch_all(&state.db)
    .await?;

    // Caller's role (to determine admin capabilities on the frontend)
    let caller_role = members
        .iter()
        .find(|m| m.user_id == auth.user_id)
        .map(|m| m.role.as_str())
        .unwrap_or("member")
        .to_owned();

    Ok(Json(json!({
        "org": org,
        "members": members,
        "caller_role": caller_role,
    })))
}

// ─── Invite member ────────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub struct InviteRequest {
    pub email: String,
}

pub async fn invite(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(slug): Path<String>,
    Json(req): Json<InviteRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let email_addr = req.email.trim().to_lowercase();
    if !email_addr.contains('@') || email_addr.len() > 254 {
        return Err(AppError::BadRequest("invalid email address".into()).into());
    }

    // Verify caller is an admin of this org
    let org = sqlx::query_as!(
        Organisation,
        "SELECT o.id, o.name, o.slug, o.created_at
         FROM organisations o
         JOIN org_memberships om ON om.org_id = o.id AND om.user_id = $1 AND om.role = 'admin'
         WHERE o.slug = $2",
        auth.user_id,
        slug,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::Forbidden)?;

    let inviter_name = sqlx::query_scalar!(
        "SELECT display_name FROM users WHERE id = $1",
        auth.user_id,
    )
    .fetch_one(&state.db)
    .await?;

    // Generate a 32-char URL-safe token
    let token = Uuid::new_v4().simple().to_string();
    let expires_at = Utc::now() + Duration::days(7);

    sqlx::query!(
        "INSERT INTO org_invites (org_id, email, token, invited_by, expires_at)
         VALUES ($1, $2, $3, $4, $5)",
        org.id,
        email_addr,
        token,
        auth.user_id,
        expires_at,
    )
    .execute(&state.db)
    .await?;

    let invite_url = format!(
        "{}/orgs/invites/{}",
        state.config.frontend_base_url, token
    );

    email::send_invite_email(
        &state.http,
        state.config.postmark_api_key.as_deref(),
        state.config.from_email.as_deref(),
        &email_addr,
        &org.name,
        &invite_url,
        &inviter_name,
    )
    .await
    .map_err(|e| anyhow::anyhow!("{e}"))?;

    Ok(StatusCode::NO_CONTENT)
}

// ─── Accept invite ────────────────────────────────────────────────────────────

pub async fn accept_invite(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(token): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let invite = sqlx::query!(
        "SELECT id, org_id, invited_by, accepted_at, expires_at
         FROM org_invites
         WHERE token = $1",
        token,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;

    if invite.accepted_at.is_some() {
        return Err(AppError::BadRequest("invite already accepted".into()).into());
    }
    if invite.expires_at < Utc::now() {
        return Err(AppError::BadRequest("invite has expired".into()).into());
    }

    sqlx::query!(
        "INSERT INTO org_memberships (org_id, user_id, role, invited_by)
         VALUES ($1, $2, 'member', $3)
         ON CONFLICT (org_id, user_id) DO NOTHING",
        invite.org_id,
        auth.user_id,
        invite.invited_by,
    )
    .execute(&state.db)
    .await?;

    sqlx::query!(
        "UPDATE org_invites SET accepted_at = now() WHERE id = $1",
        invite.id,
    )
    .execute(&state.db)
    .await?;

    let org = sqlx::query_as!(
        Organisation,
        "SELECT id, name, slug, created_at FROM organisations WHERE id = $1",
        invite.org_id,
    )
    .fetch_one(&state.db)
    .await?;

    Ok(Json(org))
}

// ─── Org report listing ───────────────────────────────────────────────────────

pub async fn list_reports(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(slug): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    // Verify membership and resolve org id
    let org = sqlx::query!(
        "SELECT o.id FROM organisations o
         JOIN org_memberships om ON om.org_id = o.id AND om.user_id = $1
         WHERE o.slug = $2",
        auth.user_id,
        slug,
    )
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;

    let reports = sqlx::query_as!(
        OrgReportSummary,
        "SELECT r.id, r.title, r.period_start, r.period_end, r.status,
                r.generated_at, r.created_at, u.display_name as author_name
         FROM reports r
         JOIN report_org_visibility rov ON rov.report_id = r.id AND rov.org_id = $1
         JOIN users u ON u.id = r.user_id
         ORDER BY r.created_at DESC
         LIMIT 100",
        org.id,
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(json!({ "reports": reports })))
}
