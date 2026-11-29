# He Desk

Personal Media Command Center unifying **HE Manager** and **HE MangaFinder** with Rust (Axum + Tokio + SQLx SQLite/FTS5) and Vue 3 + TypeScript.

## Quick Start (Docker Compose)

1. Copy `.env.example` to `.env` and customize public URLs or optional secrets.
2. Build and start:
   ```bash
   docker compose up -d --build
   ```
3. Open `http://<host>:8020` in your browser:
   - On first visit, create your **He Desk** admin account.
   - Go to **Settings (设置)** to configure **HE Manager** credentials (and optional **MangaFinder** admin password for authorized writes) and test connectivity.

## Local Development

### Backend
```bash
cd backend
HEDESK_STATIC_DIR=../frontend/dist cargo run
```

### Frontend
```bash
cd frontend
npm install
npm run dev
```

## Architecture Principles

- Independent HTTP adapters (`ReadAdapter` vs authorized `WriteAdapter`), zero direct writes to upstream SQLite databases.
- Read-only by default: never calls mutating `GET /media/{id}` on HE Manager (uses `GET /mobile/media/{id}`); upstream writes require explicit per-source opt-in and are recorded in `audit_logs`.
- Three-tier incremental sync + local SQLite WAL/FTS5 mirror + evidence-backed identity matching.
