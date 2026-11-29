# Stage 1: Build Vue 3 frontend
FROM node:22-alpine AS frontend-builder
WORKDIR /build/frontend
COPY frontend/package*.json ./
RUN npm ci --no-audit --no-fund
COPY frontend/ ./
RUN npm run typecheck && npm run build

# Stage 2: Build Rust backend
FROM rust:1-slim-bookworm AS backend-builder
WORKDIR /build/backend
COPY backend/Cargo.toml backend/Cargo.lock* ./
# Pre-cache dependencies cleanly
RUN mkdir -p src migrations && echo 'fn main() {}' > src/main.rs && cargo build --release && rm -rf src migrations
COPY backend/src ./src
COPY backend/migrations ./migrations
RUN touch src/main.rs && cargo build --release

# Stage 3: Docker CLI & Compose binary source
FROM docker:27-cli AS docker-cli

# Stage 4: Minimal runtime image
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl tzdata && rm -rf /var/lib/apt/lists/*
COPY --from=docker-cli /usr/local/bin/docker /usr/local/bin/docker
COPY --from=docker-cli /usr/local/libexec/docker/cli-plugins/docker-compose /usr/local/libexec/docker/cli-plugins/docker-compose
RUN docker --version && docker compose version
WORKDIR /app
COPY --from=backend-builder /build/backend/target/release/he-desk /app/he-desk
COPY --from=frontend-builder /build/frontend/dist /app/static
RUN mkdir -p /app/data/cache
ENV HEDESK_BIND=0.0.0.0:8020 \
    HEDESK_DATA_DIR=/app/data \
    HEDESK_STATIC_DIR=/app/static \
    HEDESK_STACKS_DIR=/opt/stacks \
    RUST_LOG=he_desk=info,tower_http=info
EXPOSE 8020
HEALTHCHECK --interval=30s --timeout=5s --retries=3 --start-period=10s \
  CMD curl -sf http://127.0.0.1:8020/api/v1/health || exit 1
CMD ["/app/he-desk"]
