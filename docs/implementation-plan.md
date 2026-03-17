# Implementation Plan

## Phase 0 — Foundation

**Goal:** Everything compiles, deploys, and is observable before any features.

- [x] Monorepo structure: Cargo workspace (`shared` + `api` + `worker` crates) + `frontend/` (Vite)
- [x] Docker Compose for local dev: Postgres, Redis, API, Gotenberg
- [x] Axum server skeleton: health check endpoint, error handling middleware, structured logging (`tracing`)
- [x] sqlx migrations setup; initial schema (users table)
- [x] GitHub Actions CI: lint (`clippy`, `eslint`), test, Docker build
- [x] DO App Platform spec: staging deploys from `master`, production deploys from version tags
- [x] Environment configuration: `.env.example`, secrets wired through DO App Platform env vars

---

## Phase 1 — Auth

**Goal:** Users can create accounts and log in.

- [x] Email + password registration and login
- [x] JWT access tokens + refresh tokens
- [x] Google OAuth login
- [x] GitHub OAuth — account connection (separate from login; links GitHub identity to existing account)
- [x] Password reset flow (generate token, mailto: link for MVP)
- [x] Frontend: register, login, forgot password pages
- [x] Frontend: protected route wrapper, auth context

---

## Phase 2 — GitHub Event Sync

**Goal:** A connected user's GitHub activity is queryable from the database.

- [x] GitHub REST API client (commits, PRs, PR reviews, PR comments, issues, issue comments)
- [x] Event normalization layer: raw GitHub JSON → typed `github_events` rows
- [x] Deduplication via `github_event_id`
- [x] `GithubSyncJob` via apalis: resumable with `last_fetched_at` cursor, exponential backoff on 429
- [x] `POST /github/sync` endpoint: enqueues sync job, returns job status
- [x] Frontend: "Connect GitHub" flow, sync status indicator

---

## Phase 3 — Report Generation

**Goal:** Users can generate an AI-written summary of their activity for a date range.

- [ ] `POST /reports` endpoint: creates report record (`status: pending`), enqueues `ReportGenerationJob`
- [ ] `ReportGenerationJob`:
  - Query `github_events` for user + period
  - Build structured context object (event counts grouped by type and repo)
  - Construct Anthropic prompt using context
  - Call Anthropic API, parse response
  - Update report (`status: completed`, `content_md`)
- [ ] `ReportGenerator` trait with `AnthropicProvider` implementation (provider-agnostic design)
- [ ] `GET /reports/:id` endpoint: returns report with current status
- [ ] Frontend: report creation form (date range picker)
- [ ] Frontend: polling via TanStack Query until `status = completed`
- [ ] Frontend: markdown renderer for completed reports

---

## Phase 4 — Orgs & Sharing

**Goal:** Teams can view each other's reports and reports can be shared externally.

- [ ] Organisation creation endpoint
- [ ] Slug generation
- [ ] Admin invite flow: generate invite token → mailto: link → accept endpoint
- [ ] Org member report listing (read-only — any member can view any other member's reports within the org)
- [ ] Report org-scoping: `org_id` on report creation
- [ ] `POST /reports/:id/share`: generate `share_token`, return public URL
- [ ] Public report view: `GET /share/:token` (no auth required)
- [ ] Frontend: org settings page, invite flow, member list
- [ ] Frontend: `/share/:token` public page

---

## Phase 5 — Export & Polish

**Goal:** Reports are exportable and the product is production-ready.

- [ ] `PdfExportJob`: render report HTML → Gotenberg → upload to DO Spaces → signed URL
- [ ] `POST /reports/:id/export/pdf` endpoint: enqueues `PdfExportJob`
- [ ] mailto: link pre-filled with report URL; option to attach PDF
- [ ] Rate limiting middleware (per-user, per-IP)
- [ ] Input validation audit
- [ ] Staging smoke tests
- [ ] E2E tests with Playwright (critical paths: auth, sync, report generation, share)
- [ ] Production environment hardening

---

## Deferred (Post-MVP)

- Google Calendar integration
- Google Docs / Sheets export
- GitLab integration
- Local git commit tracking (unpushed commits)
- GitHub App migration (org-level webhooks, higher rate limits)
- Report commenting / annotations
- Scheduled weekly report generation (cron)
