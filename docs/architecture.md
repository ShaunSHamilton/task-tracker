# Architecture

## High-Level Diagram

```
┌─────────────────────────────────────────────────────────────┐
│                        Browser                              │
│              React + TypeScript (Vite)                      │
│   Auth pages │ Dashboard │ Report viewer │ Org settings     │
└──────────────────────┬──────────────────────────────────────┘
                       │ HTTPS / REST
┌──────────────────────▼──────────────────────────────────────┐
│                   Axum HTTP API                             │
│  ┌─────────────┐ ┌──────────────┐ ┌───────────────────┐    │
│  │  Auth       │ │   GitHub     │ │     Reports       │    │
│  │  Routes     │ │  Integration │ │     Routes        │    │
│  │  /auth/**   │ │  /github/**  │ │     /reports/**   │    │
│  └─────────────┘ └──────────────┘ └───────────────────┘    │
│  ┌─────────────┐ ┌──────────────┐                          │
│  │  Users &    │ │    Share     │                          │
│  │  Orgs       │ │    Routes    │                          │
│  │  /orgs/**   │ │  /share/**   │                          │
│  └─────────────┘ └──────────────┘                          │
└───────┬──────────────────────┬──────────────────────────────┘
        │                      │ enqueue jobs
        │              ┌───────▼────────┐
        │              │  Redis         │
        │              │  (job queue)   │
        │              └───────┬────────┘
        │                      │ dequeue
        │              ┌───────▼────────────────────────────┐
        │              │  apalis Workers (same binary)       │
        │              │  ┌─────────────────────────────┐   │
        │              │  │ GithubSyncJob               │   │
        │              │  │  → GitHub REST API          │   │
        │              │  │  → normalize → write to DB  │   │
        │              │  ├─────────────────────────────┤   │
        │              │  │ ReportGenerationJob         │   │
        │              │  │  → read events from DB      │   │
        │              │  │  → build structured context │   │
        │              │  │  → Anthropic API            │   │
        │              │  │  → save markdown to DB      │   │
        │              │  ├─────────────────────────────┤   │
        │              │  │ PdfExportJob                │   │
        │              │  │  → Gotenberg sidecar        │   │
        │              │  │  → upload to DO Spaces      │   │
        │              │  └─────────────────────────────┘   │
        │              └────────────────────────────────────┘
        │
┌───────▼──────────────────────┐
│   DO Managed PostgreSQL      │
│   (staging + production DBs) │
└──────────────────────────────┘

External services:
  GitHub REST API  ←  GithubSyncJob
  Anthropic API    ←  ReportGenerationJob
  DO Spaces        ←  PdfExportJob
  Gotenberg        ←  sidecar container (same app spec)
```

## Key Request Flows

### Report Generation (async)

```
1. User selects date range
        ↓
2. POST /reports
   → create report record (status: pending)
   → enqueue ReportGenerationJob
   → return report ID
        ↓
3. ReportGenerationJob picks up from Redis
   → query github_events for user + period
   → build structured context object
      (event counts, grouped by type and repo)
   → construct Anthropic prompt
   → call Anthropic API
   → update report (status: completed, content_md)
        ↓
4. Frontend polls GET /reports/:id (TanStack Query)
   until status = completed
        ↓
5. Report rendered in browser
```

### GitHub Activity Sync (on-demand)

```
1. POST /github/sync
   → enqueue GithubSyncJob with cursor (last_fetched_at)
        ↓
2. GithubSyncJob picks up from Redis
   → fetch commits, PRs, reviews, comments from GitHub REST API
   → normalize each event into typed github_events rows
   → deduplicate via github_event_id
   → update github_connections.last_fetched_at
   → handle 429s with exponential backoff
```

### Public Report Share

```
1. POST /reports/:id/share
   → generate share_token (random UUID)
   → record shared_at
   → return public URL: /share/:token
        ↓
2. Anyone visits /share/:token (no auth required)
   → GET /share/:token
   → fetch report by share_token
   → return report content
```

## Deployment Topology

```
DO App Platform
├── app (Axum API + apalis workers, same binary)
├── frontend (static Vite build, or served by Axum)
└── gotenberg (sidecar container)

DO Managed PostgreSQL
├── task_tracker_staging
└── task_tracker_production

DO Managed Redis (or Upstash)
├── staging instance
└── production instance

DO Spaces
└── task-tracker-reports/ (PDF exports)
```

Two environments (`staging`, `production`) run identical specs.
`staging` deploys from merges to `main`; `production` deploys from version tags.
