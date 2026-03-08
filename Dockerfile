# ── Stage 1: Build ────────────────────────────────────────────────────────────
FROM rust:1.78-slim AS builder

WORKDIR /app

# Cache dependency compilation separately from source compilation
COPY Cargo.toml Cargo.lock* ./
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release && rm -rf src

# Now copy real source and migrations, then build the actual binary
COPY src        ./src
COPY migrations ./migrations

# Touch main.rs so Cargo re-compiles (avoids stale cache)
RUN touch src/main.rs
RUN cargo build --release

# ── Stage 2: Runtime ──────────────────────────────────────────────────────────
FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/target/release/taskflow-api .
COPY --from=builder /app/migrations ./migrations

EXPOSE 8080

ENV RUST_LOG=taskflow_api=info,tower_http=info

CMD ["./taskflow-api"]
