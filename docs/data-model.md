# Data Model

## Schema

```sql
-- ─────────────────────────────────────────
-- USERS & AUTH
-- ─────────────────────────────────────────

CREATE TABLE users (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email           TEXT UNIQUE NOT NULL,
    password_hash   TEXT,                    -- null for OAuth-only accounts
    display_name    TEXT NOT NULL,
    avatar_url      TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE oauth_connections (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider        TEXT NOT NULL,           -- 'github' | 'google'
    provider_uid    TEXT NOT NULL,           -- provider's user ID
    access_token    TEXT NOT NULL,           -- encrypted at rest
    refresh_token   TEXT,                    -- encrypted at rest
    expires_at      TIMESTAMPTZ,
    UNIQUE (provider, provider_uid)
);

-- ─────────────────────────────────────────
-- ORGANISATIONS
-- ─────────────────────────────────────────

CREATE TABLE organisations (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name            TEXT NOT NULL,
    slug            TEXT UNIQUE NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE org_memberships (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    org_id          UUID NOT NULL REFERENCES organisations(id) ON DELETE CASCADE,
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role            TEXT NOT NULL,           -- 'admin' | 'member'
    invited_by      UUID REFERENCES users(id),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (org_id, user_id)
);

-- ─────────────────────────────────────────
-- GITHUB INTEGRATION
-- ─────────────────────────────────────────

CREATE TABLE github_connections (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
    github_user_id  BIGINT UNIQUE NOT NULL,
    github_username TEXT NOT NULL,
    access_token    TEXT NOT NULL,           -- encrypted at rest
    scopes          TEXT[],
    connected_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_fetched_at TIMESTAMPTZ
);

CREATE TABLE github_events (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    github_event_id TEXT UNIQUE NOT NULL,    -- GitHub's ID, for deduplication
    event_type      TEXT NOT NULL,           -- see event types below
    repo_full_name  TEXT NOT NULL,           -- 'org/repo'
    title           TEXT,                    -- PR title, issue title, commit message
    url             TEXT NOT NULL,
    occurred_at     TIMESTAMPTZ NOT NULL,
    metadata        JSONB,                   -- type-specific extras (branch, PR number, etc.)
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_github_events_user_occurred ON github_events(user_id, occurred_at DESC);

-- event_type values:
--   commit
--   pr_opened | pr_merged | pr_closed | pr_review | pr_comment
--   issue_opened | issue_closed | issue_comment

-- ─────────────────────────────────────────
-- REPORTS
-- ─────────────────────────────────────────

CREATE TABLE reports (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    org_id          UUID REFERENCES organisations(id) ON DELETE SET NULL,  -- null = personal report
    title           TEXT NOT NULL,
    period_start    DATE NOT NULL,
    period_end      DATE NOT NULL,
    status          TEXT NOT NULL DEFAULT 'pending',  -- 'pending' | 'generating' | 'completed' | 'failed'
    content_md      TEXT,                    -- null until generated
    error_message   TEXT,                    -- populated on failure
    share_token     TEXT UNIQUE,             -- null until user shares; random UUID
    generated_at    TIMESTAMPTZ,
    shared_at       TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_reports_user ON reports(user_id, created_at DESC);
CREATE INDEX idx_reports_org ON reports(org_id, created_at DESC) WHERE org_id IS NOT NULL;
CREATE INDEX idx_reports_share_token ON reports(share_token) WHERE share_token IS NOT NULL;

CREATE TABLE report_exports (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    report_id       UUID NOT NULL REFERENCES reports(id) ON DELETE CASCADE,
    format          TEXT NOT NULL,           -- 'pdf' (extensible)
    storage_key     TEXT NOT NULL,           -- path in DO Spaces
    expires_at      TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

## Key Design Decisions

**`github_events.metadata JSONB`**
Common fields (type, repo, title, url, occurred_at) are strict columns. Per-event-type extras (branch name, PR number, review state, etc.) live in `metadata`. This gives structure where it matters and flexibility where event types diverge.

**`reports.org_id` nullable**
A report always belongs to a user. When `org_id` is set, all members of that org can view it. When null, it is private to the user (or shared via `share_token`).

**`reports.share_token`**
Public shareable link is `/share/:token`. No authentication required to view. Token is generated on demand — reports are private until the user explicitly shares.

**Tokens encrypted at rest**
`oauth_connections.access_token`, `oauth_connections.refresh_token`, and `github_connections.access_token` must be encrypted with a server-side key before storage. Decrypted only in memory when making API calls.

**`org_memberships` unique constraint**
A user can belong to multiple organisations, but only once per org. Role changes are an UPDATE, not a new row.

## Entity Relationships

```
users ──────────────────────── oauth_connections (0..n, provider+uid unique)
  │
  ├── github_connections (0..1)
  │     └── github_events (0..n)
  │
  ├── org_memberships (0..n)
  │     └── organisations (1)
  │           └── org_memberships (1..n)
  │
  └── reports (0..n)
        ├── org_id → organisations (optional)
        └── report_exports (0..n)
```
