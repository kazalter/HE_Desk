use crate::{
    adapters::he_manager::HeManagerAdapter,
    auth::AuthUser,
    config::load_runtime_settings,
    error::AppError,
    state::AppState,
};
use axum::{extract::State, response::IntoResponse, Json};
use serde_json::{json, Value};
use sqlx::Row;

pub async fn get_overview(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;

    // 1. MangaFinder local snapshots + live jobs/storage/failed-downloads best-effort
    let mf_snap = sqlx::query(
        "SELECT payload_json, social_status_json, jobs_json, updated_at FROM mf_dashboard_snapshot WHERE id = 1",
    )
    .fetch_optional(&state.pool)
    .await?;

    let (mf_dash, mf_social_st, cached_jobs, mf_updated_at) = if let Some(r) = mf_snap {
        (
            serde_json::from_str::<Value>(r.get::<String, _>("payload_json").as_str())
                .unwrap_or_else(|_| json!({})),
            serde_json::from_str::<Value>(r.get::<String, _>("social_status_json").as_str())
                .unwrap_or_else(|_| json!({})),
            serde_json::from_str::<Value>(r.get::<String, _>("jobs_json").as_str())
                .unwrap_or_else(|_| json!([])),
            Some(r.get::<String, _>("updated_at")),
        )
    } else {
        (json!({}), json!({}), json!([]), None)
    };

    let mf_jobs = match state.mf.list_jobs(&cfg.mangafinder_url, 60).await {
        Ok(j) => json!(j),
        Err(_) => cached_jobs,
    };
    let mf_failed = state
        .mf
        .failed_downloads(&cfg.mangafinder_url, 30)
        .await
        .unwrap_or_else(|_| json!({ "items": [], "has_more": false }));
    let mf_storage = state
        .mf
        .downloads_storage(&cfg.mangafinder_url)
        .await
        .unwrap_or_else(|_| json!({}));

    // 2. HE Manager local snapshots + live folders/dedup candidates best-effort
    let he_snap = sqlx::query(
        "SELECT overview_json, dedup_summary_json, auto_sync_status_json, updated_at FROM he_stats_snapshot WHERE id = 1",
    )
    .fetch_optional(&state.pool)
    .await?;

    let (he_dedup_cached, he_auto_sync_cached, he_updated_at) = if let Some(r) = he_snap {
        (
            serde_json::from_str::<Value>(r.get::<String, _>("dedup_summary_json").as_str())
                .unwrap_or_else(|_| json!({})),
            serde_json::from_str::<Value>(r.get::<String, _>("auto_sync_status_json").as_str())
                .unwrap_or_else(|_| json!({})),
            Some(r.get::<String, _>("updated_at")),
        )
    } else {
        (json!({}), json!({}), None)
    };

    let (he_folders, he_auto_sync, he_dedup_summary, he_dedup_candidates) =
        if HeManagerAdapter::is_configured(&cfg) {
            let folders = state
                .he
                .list_folders(&cfg)
                .await
                .ok()
                .flatten()
                .unwrap_or_else(|| json!([]));
            let auto_sync = state
                .he
                .auto_sync_status(&cfg)
                .await
                .ok()
                .flatten()
                .unwrap_or(he_auto_sync_cached);
            let dedup_sum = state
                .he
                .dedup_summary(&cfg)
                .await
                .ok()
                .flatten()
                .unwrap_or(he_dedup_cached);
            let dedup_cand = state
                .he
                .list_dedup_candidates(&cfg, 20)
                .await
                .ok()
                .flatten()
                .unwrap_or_else(|| json!({ "items": [], "total": 0 }));
            (folders, auto_sync, dedup_sum, dedup_cand)
        } else {
            (
                json!([]),
                he_auto_sync_cached,
                he_dedup_cached,
                json!({ "items": [], "total": 0 }),
            )
        };

    let log_rows = sqlx::query(
        "SELECT id, source_type, source_id, action, status, synced_count, downloaded_count, failed_count, message, started_at, finished_at, duration_seconds
         FROM he_auto_sync_logs
         ORDER BY started_at DESC, id DESC
         LIMIT 40",
    )
    .fetch_all(&state.pool)
    .await?;

    let he_logs: Vec<Value> = log_rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<i64, _>("id"),
                "source_type": r.get::<String, _>("source_type"),
                "source_id": r.get::<i64, _>("source_id"),
                "action": r.get::<String, _>("action"),
                "status": r.get::<String, _>("status"),
                "synced_count": r.get::<i64, _>("synced_count"),
                "downloaded_count": r.get::<i64, _>("downloaded_count"),
                "failed_count": r.get::<i64, _>("failed_count"),
                "message": r.get::<String, _>("message"),
                "started_at": r.get::<String, _>("started_at"),
                "finished_at": r.get::<Option<String>, _>("finished_at"),
                "duration_seconds": r.get::<Option<f64>, _>("duration_seconds"),
            })
        })
        .collect();

    // 3. Pipeline summary metrics
    let unread_discoveries: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM mf_discovery_events WHERE state = 'unread'")
            .fetch_one(&state.pool)
            .await?;
    let he_missing_files: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM he_media WHERE is_deleted = 0 AND is_missing = 1")
            .fetch_one(&state.pool)
            .await?;

    let mf_active_jobs = mf_jobs
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter(|j| {
                    matches!(
                        j.get("status").and_then(|s| s.as_str()),
                        Some("pending") | Some("running")
                    )
                })
                .count()
        })
        .unwrap_or(0);
    let mf_failed_count = mf_failed
        .get("items")
        .and_then(|v| v.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let he_auto_sync_sources = he_auto_sync
        .get("sources")
        .and_then(|v| v.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let he_dedup_pending = he_dedup_summary
        .get("pending_pairs")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);

    Ok(Json(json!({
        "pipeline": {
            "unread_discoveries": unread_discoveries,
            "mf_active_jobs": mf_active_jobs,
            "mf_failed_downloads": mf_failed_count,
            "he_auto_sync_sources": he_auto_sync_sources,
            "he_dedup_pending": he_dedup_pending,
            "he_missing_files": he_missing_files,
        },
        "mangafinder": {
            "jobs": mf_jobs,
            "failed_downloads": mf_failed,
            "storage": mf_storage,
            "source_health": mf_dash.get("source_health").cloned().unwrap_or_else(|| json!([])),
            "social_status": mf_social_st,
            "updated_at": mf_updated_at,
        },
        "he_manager": {
            "folders": he_folders,
            "auto_sync_status": he_auto_sync,
            "auto_sync_logs": he_logs,
            "dedup_summary": he_dedup_summary,
            "dedup_candidates": he_dedup_candidates,
            "updated_at": he_updated_at,
        },
        "writes": {
            "he_manager_enabled": cfg.he_manager_writes_enabled,
            "mangafinder_enabled": cfg.mangafinder_writes_enabled,
        },
        "public_urls": {
            "he_manager": cfg.he_manager_public_url,
            "mangafinder": cfg.mangafinder_public_url,
        },
    })))
}
