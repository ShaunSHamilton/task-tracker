# Task Tracker

Auto-syncs GitHub activity and generates AI weekly update reports.

## Prerequisites

- [Rust](https://rustup.rs/) (stable)
- [sqlx-cli](https://github.com/launchbain/sqlx-cli): `cargo install sqlx-cli --no-default-features --features postgres`
- [Docker](https://docs.docker.com/get-docker/) + Docker Compose
- [Bun](https://bun.sh/)

---

## Local development

### 1. Environment

```sh
cp .env.example .env
cp frontend/.env.example frontend/.env
```

Minimum required to run locally — fill these in `.env`:

| Variable                          | Required                | Notes                                        |
| --------------------------------- | ----------------------- | -------------------------------------------- |
| `DATABASE_URL`                    | yes                     | Prefilled in example                         |
| `REDIS_URL`                       | yes                     | Prefilled in example                         |
| `JWT_SECRET`                      | yes                     | Any long random string                       |
| `ANTHROPIC_API_KEY`               | for reports             | Get from console.anthropic.com               |
| `GITHUB_CLIENT_ID/SECRET`         | for GitHub OAuth + sync | GitHub OAuth App                             |
| `GOOGLE_CLIENT_ID/SECRET`         | for Google OAuth        | Google Cloud Console                         |
| `POSTMARK_API_KEY` / `FROM_EMAIL` | for org invites         | Leave blank to skip email in dev             |
| `DO_SPACES_*`                     | for PDF export          | Leave as `placeholder` to skip upload in dev |

### 2. Start backing services

```sh
docker compose up -d postgres redis
```

### 3. Run migrations

```sh
sqlx migrate run
```

### 4. Start the API

```sh
cargo run -p api
```

API is available at `http://localhost:8080`.

### 5. Start the worker (optional — needed for GitHub sync, report generation, PDF export)

```sh
cargo run -p worker
```

### 6. Start the frontend

```sh
cd frontend && bun install && bun run dev
```

Frontend is available at `http://localhost:5173`.

---

## Feature testing guide

The following sections walk through each feature using curl. Assumes the API is running at `http://localhost:8080`.

> **Tip:** Save the `access_token` from login/register to a shell variable:
>
> ```sh
> TOKEN=<paste_access_token_here>
> ```

---

### Auth

#### Register

```sh
curl -s -X POST http://localhost:8080/auth/register \
  -H 'Content-Type: application/json' \
  -d '{"email":"you@example.com","password":"hunter2!!","display_name":"Your Name"}' | jq
```

#### Login

```sh
curl -s -c cookies.txt -X POST http://localhost:8080/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"email":"you@example.com","password":"hunter2!!"}' | jq
```

The response includes `access_token`. The refresh token is set as an HttpOnly cookie saved to `cookies.txt`.

#### Refresh / logout

```sh
# Refresh
curl -s -b cookies.txt -c cookies.txt -X POST http://localhost:8080/auth/refresh | jq

# Logout
curl -s -b cookies.txt -c cookies.txt -X POST http://localhost:8080/auth/logout
```

#### Password reset (logs URL to stdout — no email in dev)

```sh
curl -s -X POST http://localhost:8080/auth/password/request \
  -H 'Content-Type: application/json' \
  -d '{"email":"you@example.com"}'

# Check API stdout for the reset URL, then:
curl -s -X POST http://localhost:8080/auth/password/reset \
  -H 'Content-Type: application/json' \
  -d '{"token":"<token-from-log>","new_password":"newpassword123"}' | jq
```

---

### OAuth (GitHub / Google)

Set the client ID and secret in `.env`, then navigate in a browser to:

- GitHub login: `http://localhost:8080/auth/oauth/github`
- Google login: `http://localhost:8080/auth/oauth/google`

The OAuth flow sets a refresh cookie and redirects to `http://localhost:5173/auth/callback`.

**Callback URLs to register with each provider:**

| Provider | Callback URL                                       |
| -------- | -------------------------------------------------- |
| GitHub   | `http://localhost:8080/auth/oauth/github/callback` |
| Google   | `http://localhost:8080/auth/oauth/google/callback` |

---

### GitHub sync

Requires `GITHUB_CLIENT_ID` and `GITHUB_CLIENT_SECRET` in `.env`, and the worker running.

#### 1. Connect your GitHub account (browser flow)

```sh
# Get the OAuth redirect URL
curl -s -X POST http://localhost:8080/github/connect/start \
  -H "Authorization: Bearer $TOKEN" | jq
# Open the returned "url" in a browser — it redirects back and links the account.
```

#### 2. Check connection status

```sh
curl -s http://localhost:8080/github/status \
  -H "Authorization: Bearer $TOKEN" | jq
```

#### 3. Trigger a sync

```sh
curl -s -X POST http://localhost:8080/github/sync \
  -H "Authorization: Bearer $TOKEN" | jq
# The worker processes the job in the background. Re-check /github/status to see last_fetched_at update.
```

---

### Reports

Requires the worker running and `ANTHROPIC_API_KEY` set in `.env`.

#### Create a report

```sh
curl -s -X POST http://localhost:8080/reports \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
    "period_start": "2026-01-01",
    "period_end": "2026-01-07"
  }' | jq
# Save the returned "id" as REPORT_ID
```

With custom instructions and org visibility:

```sh
curl -s -X POST http://localhost:8080/reports \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{
    "period_start": "2026-01-01",
    "period_end": "2026-01-07",
    "custom_instructions": "Focus on PRs reviewed and code quality themes.",
    "org_ids": []
  }' | jq
```

#### Poll until completed

```sh
curl -s http://localhost:8080/reports/$REPORT_ID \
  -H "Authorization: Bearer $TOKEN" | jq '.status'
# Repeat until "completed" or "failed". The worker updates status: pending → generating → completed.
```

#### List all reports

```sh
curl -s http://localhost:8080/reports \
  -H "Authorization: Bearer $TOKEN" | jq
```

#### Share a report (generates a public link)

```sh
curl -s -X POST http://localhost:8080/reports/$REPORT_ID/share \
  -H "Authorization: Bearer $TOKEN" | jq
# Returns {"url": "http://localhost:5173/share/<token>", "token": "..."}
```

#### View a shared report (no auth required)

```sh
curl -s http://localhost:8080/share/<share_token> | jq '.title'
```

#### Export to PDF

Requires the worker running and DO Spaces configured (or placeholder values — upload will fail gracefully in dev).

```sh
# Enqueue the export job
curl -s -X POST http://localhost:8080/reports/$REPORT_ID/export/pdf \
  -H "Authorization: Bearer $TOKEN" | jq

# Poll until completed
curl -s http://localhost:8080/reports/$REPORT_ID/export/pdf \
  -H "Authorization: Bearer $TOKEN" | jq '{status,download_url}'
```

---

### Organisations

#### Create an org

```sh
curl -s -X POST http://localhost:8080/orgs \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"name":"Acme Corp"}' | jq
# Save the returned "slug" as ORG_SLUG
```

#### List your orgs

```sh
curl -s http://localhost:8080/orgs \
  -H "Authorization: Bearer $TOKEN" | jq
```

#### Org detail + members

```sh
curl -s http://localhost:8080/orgs/$ORG_SLUG \
  -H "Authorization: Bearer $TOKEN" | jq
```

#### Invite a member (admin only; sends email via Postmark if configured)

```sh
curl -s -X POST http://localhost:8080/orgs/$ORG_SLUG/invites \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"email":"colleague@example.com"}'
# HTTP 204 on success. In dev with no POSTMARK_API_KEY, the invite is created but email is skipped (logged to stdout).
```

#### Accept an invite (as the invitee)

```sh
curl -s -X POST http://localhost:8080/orgs/invites/<invite_token>/accept \
  -H "Authorization: Bearer $INVITEE_TOKEN" | jq
```

#### View reports shared with an org

```sh
curl -s http://localhost:8080/orgs/$ORG_SLUG/reports \
  -H "Authorization: Bearer $TOKEN" | jq
```

---

### E2E tests (Playwright)

Requires the API and frontend running locally (steps 1–6 above).

```sh
cd frontend

# Run all E2E tests headlessly
bun run test:e2e

# Open the interactive Playwright UI
bun run test:e2e:ui
```

---

## Full stack via Docker Compose

Builds and runs the API, worker, and all services. Requires a populated `.env`.

```sh
docker compose up --build
```

---

## Useful commands

| Task                | Command                            |
| ------------------- | ---------------------------------- |
| Run all Rust checks | `cargo check`                      |
| Run Clippy          | `cargo clippy -- -D warnings`      |
| Run tests           | `cargo test`                       |
| Add a migration     | `sqlx migrate add <name>`          |
| Frontend lint       | `cd frontend && bun run lint`      |
| Frontend type-check | `cd frontend && bunx tsc --noEmit` |
| E2E tests           | `cd frontend && bun run test:e2e`  |
