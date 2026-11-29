use crate::{
    auth::AuthUser,
    config::load_runtime_settings,
    error::AppError,
    state::{
        he_media_deep_link, he_proxy_thumb_url, mf_author_deep_link, mf_proxy_media_url,
        mf_signal_deep_link, AppState,
    },
};
use axum::{extract::State, response::IntoResponse, Json};
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::HashMap;

pub async fn get_home(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let he_pub = &cfg.he_manager_public_url;
    let mf_pub = &cfg.mangafinder_public_url;

    // 1. Continue Reading / Watching
    let cont_rows = sqlx::query(
        "SELECT id, title, media_type, cover_path, duration, page_count, progress, view_status, rating, favorite, artist, last_opened_at
         FROM he_media
         WHERE is_deleted = 0 AND is_missing = 0 AND last_opened_at IS NOT NULL
         ORDER BY CASE WHEN view_status = 'viewing' THEN 0 ELSE 1 END, last_opened_at DESC
         LIMIT 12",
    )
    .fetch_all(&state.pool)
    .await?;

    let continue_items: Vec<Value> = cont_rows
        .into_iter()
        .map(|r| {
            let id: i64 = r.get("id");
            let mtype: String = r.get("media_type");
            let progress: i64 = r.get("progress");
            let duration: Option<i64> = r.get("duration");
            let page_count: Option<i64> = r.get("page_count");
            let cover_path: Option<String> = r.get("cover_path");

            let progress_percent = match mtype.as_str() {
                "video" => duration
                    .filter(|&d| d > 0)
                    .map(|d| ((progress as f64 / d as f64) * 100.0).clamp(0.0, 100.0)),
                "manga" => page_count
                    .filter(|&p| p > 0)
                    .map(|p| (((progress + 1) as f64 / p as f64) * 100.0).clamp(0.0, 100.0)),
                _ => None,
            };

            json!({
                "id": id,
                "title": r.get::<String, _>("title"),
                "media_type": mtype,
                "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                "duration": duration,
                "page_count": page_count,
                "progress": progress,
                "progress_percent": progress_percent,
                "view_status": r.get::<String, _>("view_status"),
                "rating": r.get::<i64, _>("rating"),
                "favorite": r.get::<i64, _>("favorite") != 0,
                "artist": r.get::<Option<String>, _>("artist"),
                "last_opened_at": r.get::<Option<String>, _>("last_opened_at"),
                "deep_link": he_media_deep_link(he_pub, id, &mtype),
            })
        })
        .collect();

    // 2. Attention Counters
    let unread_discoveries: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM mf_discovery_events WHERE state = 'unread'",
    )
    .fetch_one(&state.pool)
    .await?;
    let pending_signals: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM mf_social_signals WHERE status = 'pending'",
    )
    .fetch_one(&state.pool)
    .await?;
    let unread_activities: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM mf_social_activities WHERE is_read = 0",
    )
    .fetch_one(&state.pool)
    .await?;
    let upcoming_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM mf_planned_releases WHERE status IN ('announced', 'discovered', 'linked')",
    )
    .fetch_one(&state.pool)
    .await?;
    let pending_work_suggestions: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM work_links WHERE status = 'suggested'",
    )
    .fetch_one(&state.pool)
    .await?;
    let pending_author_suggestions: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM author_links WHERE status = 'suggested'",
    )
    .fetch_one(&state.pool)
    .await?;
    let he_missing_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM he_media WHERE is_deleted = 0 AND is_missing = 1",
    )
    .fetch_one(&state.pool)
    .await?;

    let he_snap_row = sqlx::query(
        "SELECT overview_json, dedup_summary_json, updated_at FROM he_stats_snapshot WHERE id = 1",
    )
    .fetch_optional(&state.pool)
    .await?;
    let (he_overview, he_dedup) = if let Some(r) = he_snap_row {
        (
            serde_json::from_str::<Value>(r.get::<String, _>("overview_json").as_str())
                .unwrap_or_else(|_| json!({})),
            serde_json::from_str::<Value>(r.get::<String, _>("dedup_summary_json").as_str())
                .unwrap_or_else(|_| json!({})),
        )
    } else {
        (json!({}), json!({}))
    };

    // Map mf_author_id -> unified_author_id
    let ua_rows =
        sqlx::query("SELECT id, mf_author_id FROM unified_authors WHERE mf_author_id IS NOT NULL")
            .fetch_all(&state.pool)
            .await?;
    let mut mf_to_uid = HashMap::<i64, i64>::new();
    for r in ua_rows {
        mf_to_uid.insert(r.get("mf_author_id"), r.get("id"));
    }

    // Map mf_group_id -> best work_link + he_media
    let wl_rows = sqlx::query(
        "SELECT wl.id AS link_id, wl.mf_group_id, wl.he_media_id, wl.link_kind, wl.status, wl.confidence, wl.evidence_json,
                hm.title AS he_title, hm.media_type AS he_media_type, hm.view_status, hm.progress, hm.page_count, hm.rating, hm.favorite, hm.is_missing, hm.duplicate_status, hm.tags_json
         FROM work_links wl
         JOIN he_media hm ON hm.id = wl.he_media_id
         WHERE wl.status != 'manual_rejected' AND hm.is_deleted = 0
         ORDER BY CASE WHEN wl.status IN ('auto_verified', 'manual_confirmed') THEN 0 ELSE 1 END, wl.confidence DESC",
    )
    .fetch_all(&state.pool)
    .await?;

    let mut group_link_map = HashMap::<i64, Value>::new();
    for r in wl_rows {
        let gid: i64 = r.get("mf_group_id");
        if group_link_map.contains_key(&gid) {
            continue;
        }
        let hid: i64 = r.get("he_media_id");
        let hmtype: String = r.get("he_media_type");
        let link_kind: String = r.get("link_kind");
        let status: String = r.get("status");
        let ownership = if status == "suggested" {
            "owned_probable"
        } else {
            "owned_exact"
        };
        group_link_map.insert(
            gid,
            json!({
                "link_id": r.get::<i64, _>("link_id"),
                "ownership": ownership,
                "link_kind": link_kind,
                "status": status,
                "confidence": r.get::<f64, _>("confidence"),
                "evidence": serde_json::from_str::<Value>(r.get::<String, _>("evidence_json").as_str()).unwrap_or_else(|_| json!([])),
                "he_media_id": hid,
                "he_title": r.get::<String, _>("he_title"),
                "he_view_status": r.get::<String, _>("view_status"),
                "he_progress": r.get::<i64, _>("progress"),
                "he_page_count": r.get::<Option<i64>, _>("page_count"),
                "he_rating": r.get::<i64, _>("rating"),
                "he_favorite": r.get::<i64, _>("favorite") != 0,
                "he_is_missing": r.get::<i64, _>("is_missing") != 0,
                "he_duplicate_status": r.get::<String, _>("duplicate_status"),
                "he_tags": serde_json::from_str::<Value>(r.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
                "he_deep_link": he_media_deep_link(he_pub, hid, &hmtype),
            }),
        );
    }

    // 3. Recent Discoveries
    let disc_rows = sqlx::query(
        "SELECT id, author_id, author_name, group_id, work_id, provider, external_id, event_type, title, cover_url, state, created_at
         FROM mf_discovery_events
         ORDER BY created_at DESC, id DESC
         LIMIT 16",
    )
    .fetch_all(&state.pool)
    .await?;

    let recent_discoveries: Vec<Value> = disc_rows
        .into_iter()
        .map(|r| {
            let author_id: i64 = r.get("author_id");
            let group_id: Option<i64> = r.get("group_id");
            let cover_url: Option<String> = r.get("cover_url");
            let link_info = group_id.and_then(|gid| group_link_map.get(&gid)).cloned();
            let ownership = link_info
                .as_ref()
                .and_then(|v| v.get("ownership").and_then(|o| o.as_str()))
                .unwrap_or("missing")
                .to_string();

            json!({
                "id": r.get::<i64, _>("id"),
                "author_id": author_id,
                "unified_author_id": mf_to_uid.get(&author_id).copied(),
                "author_name": r.get::<String, _>("author_name"),
                "group_id": group_id,
                "work_id": r.get::<Option<i64>, _>("work_id"),
                "provider": r.get::<String, _>("provider"),
                "external_id": r.get::<String, _>("external_id"),
                "event_type": r.get::<String, _>("event_type"),
                "title": r.get::<String, _>("title"),
                "proxy_cover_url": mf_proxy_media_url(cover_url.as_deref()),
                "state": r.get::<String, _>("state"),
                "created_at": r.get::<String, _>("created_at"),
                "ownership": ownership,
                "match_info": link_info,
                "mf_deep_link": mf_author_deep_link(mf_pub, author_id),
            })
        })
        .collect();

    // 4. Recent Ingests
    let ingest_rows = sqlx::query(
        "SELECT id, title, media_type, cover_path, page_count, duration, rating, favorite, view_status, progress, artist, source_site, is_missing, duplicate_status, tags_json, created_at
         FROM he_media
         WHERE is_deleted = 0
         ORDER BY created_at DESC, id DESC
         LIMIT 16",
    )
    .fetch_all(&state.pool)
    .await?;

    let recent_ingests: Vec<Value> = ingest_rows
        .into_iter()
        .map(|r| {
            let id: i64 = r.get("id");
            let mtype: String = r.get("media_type");
            let cover_path: Option<String> = r.get("cover_path");
            json!({
                "id": id,
                "title": r.get::<String, _>("title"),
                "media_type": mtype,
                "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                "page_count": r.get::<Option<i64>, _>("page_count"),
                "duration": r.get::<Option<i64>, _>("duration"),
                "rating": r.get::<i64, _>("rating"),
                "favorite": r.get::<i64, _>("favorite") != 0,
                "view_status": r.get::<String, _>("view_status"),
                "progress": r.get::<i64, _>("progress"),
                "artist": r.get::<Option<String>, _>("artist"),
                "source_site": r.get::<Option<String>, _>("source_site"),
                "is_missing": r.get::<i64, _>("is_missing") != 0,
                "duplicate_status": r.get::<String, _>("duplicate_status"),
                "tags": serde_json::from_str::<Value>(r.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
                "created_at": r.get::<String, _>("created_at"),
                "deep_link": he_media_deep_link(he_pub, id, &mtype),
            })
        })
        .collect();

    // 5. Upcoming Releases
    let upcoming_rows = sqlx::query(
        "SELECT id, author_id, author_name, title, status, release_date, event_code, booth, linked_group_id, signal_count, updated_at
         FROM mf_planned_releases
         WHERE status IN ('announced', 'discovered', 'linked')
         ORDER BY CASE WHEN release_date IS NULL THEN 1 ELSE 0 END, release_date ASC, updated_at DESC
         LIMIT 12",
    )
    .fetch_all(&state.pool)
    .await?;

    let upcoming_releases: Vec<Value> = upcoming_rows
        .into_iter()
        .map(|r| {
            let author_id: i64 = r.get("author_id");
            json!({
                "id": r.get::<i64, _>("id"),
                "author_id": author_id,
                "unified_author_id": mf_to_uid.get(&author_id).copied(),
                "author_name": r.get::<String, _>("author_name"),
                "title": r.get::<String, _>("title"),
                "status": r.get::<String, _>("status"),
                "release_date": r.get::<Option<String>, _>("release_date"),
                "event_code": r.get::<Option<String>, _>("event_code"),
                "booth": r.get::<Option<String>, _>("booth"),
                "linked_group_id": r.get::<Option<i64>, _>("linked_group_id"),
                "signal_count": r.get::<i64, _>("signal_count"),
                "updated_at": r.get::<Option<String>, _>("updated_at"),
                "mf_deep_link": mf_author_deep_link(mf_pub, author_id),
            })
        })
        .collect();

    // 6. Important Feed Preview
    let feed_rows = sqlx::query(
        "SELECT id, source, kind, importance, title, summary, occurred_at, is_read, unified_author_id, mf_author_id, mf_group_id, he_media_id, upstream_id, cover_url, metadata_json
         FROM feed_items
         ORDER BY occurred_at DESC
         LIMIT 12",
    )
    .fetch_all(&state.pool)
    .await?;

    let important_feed: Vec<Value> = feed_rows
        .into_iter()
        .map(|r| {
            let source: String = r.get("source");
            let kind: String = r.get("kind");
            let cover: Option<String> = r.get("cover_url");
            let proxy_cover = if source == "he_manager" {
                he_proxy_thumb_url(cover.as_deref())
            } else {
                mf_proxy_media_url(cover.as_deref())
            };
            let upstream_id: Option<String> = r.get("upstream_id");
            let mf_author_id: Option<i64> = r.get("mf_author_id");
            let deep_link = if kind == "signal" {
                upstream_id
                    .as_deref()
                    .and_then(|s| s.parse::<i64>().ok())
                    .map(|sid| mf_signal_deep_link(mf_pub, sid))
            } else {
                mf_author_id.map(|aid| mf_author_deep_link(mf_pub, aid))
            };
            json!({
                "id": r.get::<String, _>("id"),
                "source": source,
                "kind": kind,
                "importance": r.get::<String, _>("importance"),
                "title": r.get::<String, _>("title"),
                "summary": r.get::<String, _>("summary"),
                "occurred_at": r.get::<String, _>("occurred_at"),
                "is_read": r.get::<i64, _>("is_read") != 0,
                "unified_author_id": r.get::<Option<i64>, _>("unified_author_id"),
                "mf_author_id": mf_author_id,
                "he_media_id": r.get::<Option<i64>, _>("he_media_id"),
                "proxy_cover_url": proxy_cover,
                "deep_link": deep_link,
                "metadata": serde_json::from_str::<Value>(r.get::<String, _>("metadata_json").as_str()).unwrap_or_else(|_| json!({})),
            })
        })
        .collect();

    // 7. Sync states
    let sync_rows = sqlx::query(
        "SELECT source, status, last_tier1_at, last_tier2_at, last_tier3_at, last_success_at, last_error
         FROM sync_state ORDER BY source ASC",
    )
    .fetch_all(&state.pool)
    .await?;
    let sources: Vec<Value> = sync_rows
        .into_iter()
        .map(|r| {
            json!({
                "source": r.get::<String, _>("source"),
                "status": r.get::<String, _>("status"),
                "last_tier1_at": r.get::<Option<String>, _>("last_tier1_at"),
                "last_tier2_at": r.get::<Option<String>, _>("last_tier2_at"),
                "last_tier3_at": r.get::<Option<String>, _>("last_tier3_at"),
                "last_success_at": r.get::<Option<String>, _>("last_success_at"),
                "last_error": r.get::<Option<String>, _>("last_error"),
            })
        })
        .collect();

    Ok(Json(json!({
        "continue_items": continue_items,
        "attention": {
            "unread_discoveries": unread_discoveries,
            "pending_signals": pending_signals,
            "unread_activities": unread_activities,
            "upcoming_releases": upcoming_count,
            "pending_work_suggestions": pending_work_suggestions,
            "pending_author_suggestions": pending_author_suggestions,
            "he_missing_count": he_missing_count,
            "he_dedup_pending": he_dedup.get("pending_pairs").and_then(|v| v.as_i64()).unwrap_or(0),
            "he_total_media": he_overview.get("total").and_then(|v| v.as_i64()).unwrap_or(0),
        },
        "recent_discoveries": recent_discoveries,
        "recent_ingests": recent_ingests,
        "upcoming_releases": upcoming_releases,
        "important_feed": important_feed,
        "sources": sources,
        "writes": {
            "he_manager_enabled": cfg.he_manager_writes_enabled,
            "mangafinder_enabled": cfg.mangafinder_writes_enabled,
        },
        "public_urls": {
            "he_manager": he_pub,
            "mangafinder": mf_pub,
        },
    })))
}
