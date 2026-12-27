# Stage 1: Build React + TypeScript frontend
FROM node:22-alpine AS frontend-builder
WORKDIR /build/frontend
COPY frontend/package.json frontend/package-lock.json* ./
RUN npm install
COPY frontend/ ./
RUN npm run build

# Stage 2: Build Rust backend (Axum + SQLite + SIE4 + Paperless-ngx proxy)
FROM rust:1.85-bookworm AS backend-builder
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --release --bin web-server

# Stage 3: Minimal runtime image
FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    tar \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --shell /bin/bash konthr

WORKDIR /app
COPY --from=backend-builder /build/target/release/web-server /app/konthr-server
COPY --from=frontend-builder /build/frontend/dist /app/static

RUN mkdir -p /data && chown -R konthr:konthr /app /data

USER konthr

ENV BIND_ADDR=0.0.0.0:3001 \
    DATA_DIR=/data \
    DATABASE_URL=sqlite:/data/bokforing.db \
    STATIC_DIR=/app/static \
    RUST_LOG=web_server=info

EXPOSE 3001
VOLUME ["/data"]

HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD curl -fsS http://127.0.0.1:3001/api/health || exit 1

ENTRYPOINT ["/app/konthr-server"]
