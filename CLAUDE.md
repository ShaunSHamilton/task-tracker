# Claude Code Instructions

## Project

Task tracker SaaS for software teams. Auto-syncs GitHub activity and generates AI weekly update reports.
See `docs/` for full architecture, data model, and implementation plan.

## Stack

- **Backend:** Rust + Axum + sqlx (Cargo workspace: `shared` + `api` + `worker` crates)
- **Frontend:** React 19 + TypeScript + Vite + TanStack Query + Tailwind + shadcn/ui
- **DB:** PostgreSQL via sqlx migrations
- **Queue:** apalis + Redis
- **LLM:** Anthropic Claude, behind `ReportGenerator` trait
- **Storage:** DO Spaces; PDF via Gotenberg sidecar

Do not suggest alternative stack choices unless asked.

## Git commits

Suggest running `/commit` at natural milestones:

- A phase or sub-task from `docs/implementation-plan.md` is complete
- A migration is added
- A working endpoint or UI feature is added
- Tests are passing after a meaningful change

Do not commit on every small edit. Batch related changes.

### Format

```
<kind>(<scope>): <message>
```

- `kind`: chore, fix, feat, refactor, breaking
- `scope`: top level directory (e.g. `api`, `client`, `.github`) or left out
- `message`: short description of change

## Code conventions

- Rust: use `anyhow` for application errors, `thiserror` for typed domain errors
- Avoid `unwrap()` in non-test code
- sqlx queries use compile-time checked macros (`query!`, `query_as!`) where possible
- React components in `frontend/src/components/`, pages in `frontend/src/pages/`
- Use TanStack Query for all server state; no manual fetch + useState patterns
