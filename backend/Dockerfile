# syntax=docker/dockerfile:1
# ============================================================================
# TechMart API — multi-stage Rust build
# ----------------------------------------------------------------------------
# The final image contains just the static binary and CA certificates.
# Migrations are compiled into the binary, so starting the container creates
# the schema and seeds the demo data automatically (DB_AUTO_MIGRATE=true).
# ============================================================================

FROM rust:1-bookworm AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

RUN cargo build --release --locked -p server

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home app

COPY --from=builder /app/target/release/dbm-server /usr/local/bin/dbm-server

USER app
WORKDIR /app
# Inside a container the API must listen on every interface: nginx reaches
# it over the Compose network. A standalone download stays on 127.0.0.1.
ENV PORT=8080 \
    HOST=0.0.0.0 \
    RUST_LOG=info

EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s --start-period=25s --retries=3 \
    CMD curl -fsS http://localhost:8080/api/health || exit 1

CMD ["dbm-server"]
