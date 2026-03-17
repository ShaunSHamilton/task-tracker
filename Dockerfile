# syntax=docker/dockerfile:1

# ─────────────────────────────────────────
# Stage 1: cargo-chef planner
# ─────────────────────────────────────────
FROM rust:1.94-slim AS chef
RUN cargo install cargo-chef --locked
WORKDIR /app

# ─────────────────────────────────────────
# Stage 2: generate dependency recipe
# ─────────────────────────────────────────
FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

# ─────────────────────────────────────────
# Stage 3: build dependencies (cached layer)
# ─────────────────────────────────────────
FROM chef AS builder
RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json
# Build application binaries
COPY . .
RUN cargo build --release --bin api --bin worker

# ─────────────────────────────────────────
# Stage 4: api runtime image
# ─────────────────────────────────────────
FROM debian:bookworm-slim AS api
RUN apt-get update \
    && apt-get install -y ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/api /usr/local/bin/api
EXPOSE 8080
CMD ["api"]

# ─────────────────────────────────────────
# Stage 5: worker runtime image
# ─────────────────────────────────────────
FROM debian:bookworm-slim AS worker
RUN apt-get update \
    && apt-get install -y ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/worker /usr/local/bin/worker
CMD ["worker"]
