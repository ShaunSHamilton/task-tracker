# Tech Stack Decision Document

## Frontend

| Concern | Choice | Rationale |
|---|---|---|
| Framework | React 19 + TypeScript | Largest ecosystem, strong typing |
| Build tool | Vite | Fast HMR, first-class TS support |
| Routing | React Router v7 | MPA-style routing |
| Server state | TanStack Query | Polling for async report status, caching, mutations |
| Styling | Tailwind CSS | Shipping speed, no component thrash |
| UI components | shadcn/ui | Unstyled primitives, you own the code, TypeScript-first |

## Backend

| Concern | Choice | Rationale |
|---|---|---|
| Language | Rust | Performance, type safety |
| HTTP framework | Axum | Ergonomic, tower middleware ecosystem |
| Async runtime | Tokio | De facto standard for Axum |
| Database driver | sqlx | Async, compile-time query checking, no ORM overhead |
| Serialization | serde + serde_json | Standard in Rust ecosystem |
| Auth tokens | JWT via `jsonwebtoken` crate | Stateless, works across services |
| Password hashing | `argon2` | Industry best practice |
| Job queue | apalis + Redis backend | Rust-native, typed jobs, retries, visibility |
| HTTP client | reqwest | For GitHub API + Anthropic API calls |
| PDF generation | Gotenberg (sidecar container) | HTML→PDF via headless Chromium, keeps PDF complexity out of Rust |
| Tracing/logging | `tracing` + `tracing-subscriber` | Structured logs, integrates with Axum |

## Database & Storage

| Concern | Choice | Rationale |
|---|---|---|
| Primary database | DO Managed PostgreSQL | Strict structure preferred; Rust backend owns all auth and business logic so Supabase adds no meaningful value over DO's own managed Postgres — and keeps everything in one ecosystem and one bill |
| Object storage | DO Spaces (S3-compatible) | PDF report storage, same ecosystem as compute |
| Cache / Queue broker | DO Managed Redis (or Upstash) | Powers apalis job queue; Upstash is cheaper at low volume |

> **Supabase trade-off note:** Supabase shines when your frontend talks directly to the database (RLS, auto-generated APIs, real-time). Since the Rust backend owns every API route, we'd only be using Supabase as a managed Postgres + storage — which DO already provides, more cheaply, in the same platform we're deploying to.

## LLM

| Concern | Choice | Rationale |
|---|---|---|
| MVP provider | Anthropic (Claude) | Selected for MVP |
| Integration | Direct HTTP via `reqwest` + `async-anthropic` crate | No heavy SDK needed |
| Design | Abstract behind a `ReportGenerator` trait | Swap providers without changing business logic |

## Infrastructure

| Concern | Choice | Rationale |
|---|---|---|
| Hosting | DO App Platform | Managed containers, simple ops |
| Containerization | Docker (multi-stage builds) | Rust builds → small final image |
| Environments | `staging` + `production` | Separate DO apps, same spec |
| CI/CD | GitHub Actions → DO App Platform deploy | Native DO integration |
| Secrets management | DO App Platform environment variables | Sufficient for this scale |

## GitHub Integration

- **MVP:** GitHub OAuth App (simpler, sufficient for individual user activity fetching)
- **Future:** Migrate to GitHub App for org-level webhooks and higher rate limits
- **Design intent:** Abstract GitHub client behind a trait so the migration is mechanical, not architectural

### OAuth App vs GitHub App trade-off

| | OAuth App | GitHub App |
|---|---|---|
| Setup complexity | Low | Medium-High (JWT, private keys, installation flow) |
| Acts as | The user | Its own identity |
| Rate limits | 5,000 req/hr per user | 15,000 req/hr per installation |
| Webhooks | No | Yes (push events in real-time) |
| Org-level install | No — each user connects individually | Yes — one admin installs, covers whole org |

## Known Risks

- **GitHub API rate limits:** 5,000 req/hr per OAuth token. Initial sync for a user with years of history could be slow or throttled. Sync jobs must be resumable (cursor / `last_fetched_at`) and handle 429s with exponential backoff from day one.
