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

Only `DATABASE_URL`, `REDIS_URL`, and `JWT_SECRET` are required to run locally. OAuth logins will not work without the corresponding client IDs/secrets set in `.env`.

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

### 5. Start the frontend

```sh
cd frontend
bun install
bun run dev
```

Frontend is available at `http://localhost:5173`.

---

## Testing the auth API

The following assumes the API is running on `http://localhost:8080`.

### Register

```sh
curl -s -X POST http://localhost:8080/auth/register \
  -H 'Content-Type: application/json' \
  -d '{"email":"you@example.com","password":"hunter2","display_name":"Your Name"}' | jq
```

### Login

```sh
curl -s -c cookies.txt -X POST http://localhost:8080/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"email":"you@example.com","password":"hunter2"}' | jq
```

The response includes `access_token`. The refresh token is set as an HttpOnly cookie saved to `cookies.txt`.

### Get current user

```sh
curl -s http://localhost:8080/auth/me \
  -H 'Authorization: Bearer <access_token>' | jq
```

### Refresh access token

```sh
curl -s -b cookies.txt -c cookies.txt -X POST http://localhost:8080/auth/refresh | jq
```

### Logout

```sh
curl -s -b cookies.txt -c cookies.txt -X POST http://localhost:8080/auth/logout
```

### Password reset (logs reset URL to stdout — no email in MVP)

```sh
curl -s -X POST http://localhost:8080/auth/password-reset/request \
  -H 'Content-Type: application/json' \
  -d '{"email":"you@example.com"}' | jq
```

Check API stdout for the reset URL, then:

```sh
curl -s -X POST http://localhost:8080/auth/password-reset/confirm \
  -H 'Content-Type: application/json' \
  -d '{"token":"<token-from-log>","new_password":"newpassword123"}' | jq
```

### Health check

```sh
curl -s http://localhost:8080/health | jq
```

---

## OAuth (GitHub / Google)

Set the client ID and secret in `.env`, then navigate to:

- GitHub: `http://localhost:8080/auth/oauth/github`
- Google: `http://localhost:8080/auth/oauth/google`

The OAuth flow sets a refresh cookie and redirects to `http://localhost:5173/auth/callback`, which exchanges it for an access token and lands you on the dashboard.

**Callback URLs to register with each provider:**

| Provider | Callback URL |
|---|---|
| GitHub | `http://localhost:8080/auth/oauth/github/callback` |
| Google | `http://localhost:8080/auth/oauth/google/callback` |

---

## Full stack via Docker Compose

Builds and runs the API, worker, and all services together. Requires a populated `.env`.

```sh
docker compose up --build
```

---

## Useful commands

| Task | Command |
|---|---|
| Run all Rust checks | `cargo check` |
| Run Clippy | `cargo clippy -- -D warnings` |
| Run tests | `cargo test` |
| Add a migration | `sqlx migrate add <name>` |
| Frontend lint | `cd frontend && bun run lint` |
| Frontend type-check | `cd frontend && bunx tsc --noEmit` |
