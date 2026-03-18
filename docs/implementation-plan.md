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

- [x] `POST /reports` endpoint: creates report record (`status: pending`), enqueues `ReportGenerationJob`
- [x] `ReportGenerationJob`:
  - Query `github_events` for user + period
  - Build structured context object (event counts grouped by type and repo)
  - Construct Anthropic prompt using context
  - Call Anthropic API, parse response
  - Update report (`status: completed`, `content_md`)
- [x] `ReportGenerator` trait with `AnthropicProvider` implementation (provider-agnostic design)
- [x] `GET /reports/:id` endpoint: returns report with current status
- [x] `GET /reports` endpoint: returns list of past reports
- [x] Frontend: report creation form (date range picker + optional custom instructions)
- [x] Frontend: polling via TanStack Query until `status = completed`
- [x] Frontend: markdown renderer for completed reports

---

## Phase 4 — Orgs & Sharing

**Goal:** Teams can view each other's reports and reports can be shared externally.

- [x] Organisation creation endpoint
- [x] Slug generation
- [x] Admin invite flow: generate invite token → Postmark email → accept endpoint
- [x] Org member report listing (read-only — any member can view any other member's reports within the org)
- [x] Report org-scoping: multi-org visibility via `report_org_visibility` join table; `org_ids` on report creation
- [x] `POST /reports/:id/share`: generate `share_token`, return public URL
- [x] Public report view: `GET /share/:token` (no auth required)
- [x] Frontend: org settings page, invite flow, member list
- [x] Frontend: `/share/:token` public page

---

## Phase 5 — Export & Polish

**Goal:** Reports are exportable and the product is production-ready.

- [x] `PdfExportJob`: render report HTML → Gotenberg → upload to DO Spaces → signed URL (24h)
- [x] `POST /reports/:id/export/pdf` endpoint: enqueues `PdfExportJob`; `GET` polls status + returns presigned URL
- [x] mailto: link pre-filled with share URL on report view page
- [x] Rate limiting middleware: 30 req/min per IP via governor crate, using X-Real-IP/X-Forwarded-For
- [x] Input validation audit: email format, display_name length, password bounds, org name length, custom_instructions length
- [x] Security headers: X-Content-Type-Options, X-Frame-Options, Referrer-Policy, X-XSS-Protection
- [x] E2E tests with Playwright (critical paths: auth, report creation, share page); CI e2e job added
- [x] Production environment hardening (security headers, input validation)

---

## Deferred (Post-MVP)

- Google Calendar integration
- Google Docs / Sheets export
- GitLab integration
- Local git commit tracking (unpushed commits)
- GitHub App migration (org-level webhooks, higher rate limits)
- Report commenting / annotations
- Scheduled weekly report generation (cron)
