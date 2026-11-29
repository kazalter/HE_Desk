use crate::{
    auth::AuthUser,
    config::load_runtime_settings,
    error::AppError,
    state::{
        he_media_deep_link, he_proxy_thumb_url, mf_author_deep_link, mf_proxy_media_url,
        mf_signal_deep_link, AppState,
    },
};
use axum::{
    extract::{Query, State},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default = "default_scope")]
    pub scope: String,
    #[serde(default = "default_all")]
    pub ownership: String,
    #[serde(default = "default_all")]
    pub media_type: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_scope() -> String {
    "all".to_string()
}
fn default_all() -> String {
    "all".to_string()
}
fn default_limit() -> usize {
    40
}

fn build_fts_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|t| t.replace('"', ""))
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\"*"))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" AND "))
    }
}

pub async fn search(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(params): Query<SearchQuery>,
) -> Result<impl IntoResponse, AppError> {
    let q = params.q.trim();
    if q.is_empty() {
        return Ok(Json(json!({
            "query": "",
            "authors": [],
            "works": [],
            "planned": [],
            "signals": [],
        })));
    }
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let he_pub = &cfg.he_manager_public_url;
    let mf_pub = &cfg.mangafinder_public_url;
    let limit = params.limit.clamp(1, 100);
    let like_pat = format!("%{q}%");

    let mut matched_author_ids = Vec::<i64>::new();
    let mut matched_group_ids = Vec::<i64>::new();
    let mut matched_he_ids = Vec::<i64>::new();
    let mut matched_planned_ids = Vec::<i64>::new();
    let mut matched_signal_ids = Vec::<i64>::new();

    if let Some(fts_q) = build_fts_query(q) {
        if let Ok(rows) = sqlx::query(
            "SELECT entity_type, entity_id FROM search_fts WHERE search_fts MATCH ?1 ORDER BY bm25(search_fts) LIMIT 180",
        )
        .bind(&fts_q)
        .fetch_all(&state.pool)
        .await
        {
            for r in rows {
                let etype: String = r.get("entity_type");
                let eid: String = r.get("entity_id");
                if let Ok(id) = eid.parse::<i64>() {
                    match etype.as_str() {
                        "author" => matched_author_ids.push(id),
                        "mf_group" => matched_group_ids.push(id),
                        "he_media" => matched_he_ids.push(id),
                        "planned" => matched_planned_ids.push(id),
                        "signal" => matched_signal_ids.push(id),
                        _ => {}
                    }
                }
            }
        }
    }

    // Supplement with SQL LIKE so short CJK substrings always match cleanly
    if matched_author_ids.len() < 15 {
        let rows = sqlx::query(
            "SELECT id FROM unified_authors
             WHERE canonical_name LIKE ?1 OR aliases_json LIKE ?1 OR circle_names_json LIKE ?1 OR COALESCE(x_handle, '') LIKE ?1
             LIMIT 20",
        )
        .bind(&like_pat)
        .fetch_all(&state.pool)
        .await?;
        for r in rows {
            let id: i64 = r.get("id");
            if !matched_author_ids.contains(&id) {
                matched_author_ids.push(id);
            }
        }
    }

    if matched_group_ids.len() < limit {
        let rows = sqlx::query(
            "SELECT id FROM mf_work_groups WHERE title LIKE ?1 OR tags_json LIKE ?1 ORDER BY latest_source_at DESC LIMIT ?2",
        )
        .bind(&like_pat)
        .bind(limit as i64)
        .fetch_all(&state.pool)
        .await?;
        for r in rows {
            let id: i64 = r.get("id");
            if !matched_group_ids.contains(&id) {
                matched_group_ids.push(id);
            }
        }
    }

    if matched_he_ids.len() < limit {
        let rows = sqlx::query(
            "SELECT id FROM he_media WHERE is_deleted = 0 AND (title LIKE ?1 OR COALESCE(artist, '') LIKE ?1 OR tags_json LIKE ?1) ORDER BY created_at DESC LIMIT ?2",
        )
        .bind(&like_pat)
        .bind(limit as i64)
        .fetch_all(&state.pool)
        .await?;
        for r in rows {
            let id: i64 = r.get("id");
            if !matched_he_ids.contains(&id) {
                matched_he_ids.push(id);
            }
        }
    }

    if matched_planned_ids.len() < 20 {
        let rows = sqlx::query(
            "SELECT id FROM mf_planned_releases WHERE title LIKE ?1 OR author_name LIKE ?1 OR COALESCE(event_code, '') LIKE ?1 LIMIT 20",
        )
        .bind(&like_pat)
        .fetch_all(&state.pool)
        .await?;
        for r in rows {
            let id: i64 = r.get("id");
            if !matched_planned_ids.contains(&id) {
                matched_planned_ids.push(id);
            }
        }
    }

    if matched_signal_ids.len() < 20 {
        let rows = sqlx::query(
            "SELECT id FROM mf_social_signals WHERE title LIKE ?1 OR author_name LIKE ?1 OR COALESCE(event_code, '') LIKE ?1 LIMIT 20",
        )
        .bind(&like_pat)
        .fetch_all(&state.pool)
        .await?;
        for r in rows {
            let id: i64 = r.get("id");
            if !matched_signal_ids.contains(&id) {
                matched_signal_ids.push(id);
            }
        }
    }

    // Build Authors response
    let mut authors = Vec::new();
    if params.scope == "all" || params.scope == "authors" {
        for aid in matched_author_ids.into_iter().take(20) {
            if let Some(r) = sqlx::query(
                "SELECT id, canonical_name, mf_author_id, avatar_url, x_handle, aliases_json, circle_names_json
                 FROM unified_authors WHERE id = ?1",
            )
            .bind(aid)
            .fetch_optional(&state.pool)
            .await?
            {
                let mf_id: Option<i64> = r.get("mf_author_id");
                let avatar: Option<String> = r.get("avatar_url");
                let linked_count: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM author_links WHERE unified_author_id = ?1 AND status IN ('auto_verified', 'manual_confirmed')",
                )
                .bind(aid)
                .fetch_one(&state.pool)
                .await?;
                authors.push(json!({
                    "id": aid,
                    "canonical_name": r.get::<String, _>("canonical_name"),
                    "mf_author_id": mf_id,
                    "proxy_avatar_url": mf_proxy_media_url(avatar.as_deref()),
                    "x_handle": r.get::<Option<String>, _>("x_handle"),
                    "aliases": serde_json::from_str::<Value>(r.get::<String, _>("aliases_json").as_str()).unwrap_or_else(|_| json!([])),
                    "circle_names": serde_json::from_str::<Value>(r.get::<String, _>("circle_names_json").as_str()).unwrap_or_else(|_| json!([])),
                    "linked_he_count": linked_count,
                    "mf_deep_link": mf_id.map(|id| mf_author_deep_link(mf_pub, id)),
                }));
            }
        }
    }

    // Build Collapsed Works response (mf_groups + linked he_media, plus unmatched he_media)
    let mut works = Vec::new();
    let mut consumed_he_ids = HashSet::<i64>::new();
    if params.scope == "all" || params.scope == "works" {
        // Load author name lookup
        let mf_author_rows = sqlx::query("SELECT id, name FROM mf_authors")
            .fetch_all(&state.pool)
            .await?;
        let mut mf_author_names = HashMap::<i64, String>::new();
        for r in mf_author_rows {
            mf_author_names.insert(r.get("id"), r.get("name"));
        }

        for gid in matched_group_ids.into_iter().take(limit) {
            let Some(gr) = sqlx::query(
                "SELECT id, title, cover_url, status, year, language, tags_json, providers_json, author_ids_json, edition_count, latest_source_at
                 FROM mf_work_groups WHERE id = ?1",
            )
            .bind(gid)
            .fetch_optional(&state.pool)
            .await?
            else {
                continue;
            };

            let link_row = sqlx::query(
                "SELECT wl.id AS link_id, wl.he_media_id, wl.link_kind, wl.status, wl.confidence, wl.evidence_json,
                        hm.title AS he_title, hm.media_type, hm.cover_path, hm.view_status, hm.progress, hm.page_count, hm.rating, hm.favorite, hm.is_missing, hm.duplicate_status, hm.tags_json
                 FROM work_links wl
                 JOIN he_media hm ON hm.id = wl.he_media_id
                 WHERE wl.mf_group_id = ?1 AND wl.status != 'manual_rejected' AND hm.is_deleted = 0
                 ORDER BY CASE WHEN wl.status IN ('auto_verified', 'manual_confirmed') THEN 0 ELSE 1 END, wl.confidence DESC
                 LIMIT 1",
            )
            .bind(gid)
            .fetch_optional(&state.pool)
            .await?;

            let (ownership, he_info) = if let Some(lr) = link_row {
                let hid: i64 = lr.get("he_media_id");
                let hmtype: String = lr.get("media_type");
                let lst: String = lr.get("status");
                consumed_he_ids.insert(hid);
                let own = if lst == "suggested" {
                    "owned_probable"
                } else {
                    "owned_exact"
                };
                let cover_path: Option<String> = lr.get("cover_path");
                (
                    own,
                    Some(json!({
                        "link_id": lr.get::<i64, _>("link_id"),
                        "link_status": lst,
                        "confidence": lr.get::<f64, _>("confidence"),
                        "evidence": serde_json::from_str::<Value>(lr.get::<String, _>("evidence_json").as_str()).unwrap_or_else(|_| json!([])),
                        "id": hid,
                        "title": lr.get::<String, _>("he_title"),
                        "media_type": hmtype,
                        "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                        "view_status": lr.get::<String, _>("view_status"),
                        "progress": lr.get::<i64, _>("progress"),
                        "page_count": lr.get::<Option<i64>, _>("page_count"),
                        "rating": lr.get::<i64, _>("rating"),
                        "favorite": lr.get::<i64, _>("favorite") != 0,
                        "is_missing": lr.get::<i64, _>("is_missing") != 0,
                        "duplicate_status": lr.get::<String, _>("duplicate_status"),
                        "tags": serde_json::from_str::<Value>(lr.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
                        "deep_link": he_media_deep_link(he_pub, hid, &hmtype),
                    })),
                )
            } else {
                ("missing", None)
            };

            if params.ownership == "owned" && ownership != "owned_exact" {
                continue;
            }
            if params.ownership == "probable" && ownership != "owned_probable" {
                continue;
            }
            if params.ownership == "missing" && ownership != "missing" {
                continue;
            }
            if params.media_type != "all" && params.media_type != "manga" {
                continue;
            }

            let aids: Vec<i64> =
                serde_json::from_str(gr.get::<String, _>("author_ids_json").as_str())
                    .unwrap_or_default();
            let author_names: Vec<String> = aids
                .iter()
                .filter_map(|id| mf_author_names.get(id).cloned())
                .collect();
            let first_author_id = aids.first().copied();
            let cover_url: Option<String> = gr.get("cover_url");

            works.push(json!({
                "kind": "unified_work",
                "mf_group_id": gid,
                "title": gr.get::<String, _>("title"),
                "author_names": author_names,
                "mf_author_id": first_author_id,
                "ownership": ownership,
                "media_type": "manga",
                "proxy_cover_url": mf_proxy_media_url(cover_url.as_deref())
                    .or_else(|| he_info.as_ref().and_then(|v| v.get("proxy_cover_url").and_then(|c| c.as_str()).map(|s| s.to_string()))),
                "providers": serde_json::from_str::<Value>(gr.get::<String, _>("providers_json").as_str()).unwrap_or_else(|_| json!([])),
                "tags": serde_json::from_str::<Value>(gr.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
                "edition_count": gr.get::<i64, _>("edition_count"),
                "latest_source_at": gr.get::<Option<String>, _>("latest_source_at"),
                "mf_deep_link": first_author_id.map(|aid| mf_author_deep_link(mf_pub, aid)),
                "he_media": he_info,
            }));
        }

        // Also include unmatched HE Manager media items
        if params.ownership == "all" || params.ownership == "owned" {
            for hid in matched_he_ids.into_iter().take(limit) {
                if consumed_he_ids.contains(&hid) {
                    continue;
                }
                // Check if this he_media is already linked to a group that was already pushed
                let linked_gid: Option<i64> = sqlx::query_scalar(
                    "SELECT mf_group_id FROM work_links WHERE he_media_id = ?1 AND status != 'manual_rejected' LIMIT 1",
                )
                .bind(hid)
                .fetch_optional(&state.pool)
                .await?;
                if let Some(gid) = linked_gid {
                    if works.iter().any(|w| w.get("mf_group_id").and_then(|v| v.as_i64()) == Some(gid)) {
                        continue;
                    }
                }

                let Some(hr) = sqlx::query(
                    "SELECT id, title, media_type, cover_path, duration, page_count, rating, favorite, view_status, progress, artist, source_site, is_missing, duplicate_status, tags_json, created_at
                     FROM he_media WHERE id = ?1 AND is_deleted = 0",
                )
                .bind(hid)
                .fetch_optional(&state.pool)
                .await?
                else {
                    continue;
                };
                let mtype: String = hr.get("media_type");
                if params.media_type != "all" && params.media_type != mtype {
                    continue;
                }
                let cover_path: Option<String> = hr.get("cover_path");
                let artist: Option<String> = hr.get("artist");
                works.push(json!({
                    "kind": "he_only",
                    "mf_group_id": null,
                    "title": hr.get::<String, _>("title"),
                    "author_names": artist.clone().into_iter().collect::<Vec<_>>(),
                    "mf_author_id": null,
                    "ownership": "owned_exact",
                    "media_type": mtype,
                    "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                    "providers": hr.get::<Option<String>, _>("source_site").into_iter().collect::<Vec<_>>(),
                    "tags": serde_json::from_str::<Value>(hr.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
                    "edition_count": 1,
                    "latest_source_at": hr.get::<String, _>("created_at"),
                    "mf_deep_link": null,
                    "he_media": {
                        "id": hid,
                        "title": hr.get::<String, _>("title"),
                        "media_type": mtype,
                        "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                        "duration": hr.get::<Option<i64>, _>("duration"),
                        "page_count": hr.get::<Option<i64>, _>("page_count"),
                        "rating": hr.get::<i64, _>("rating"),
                        "favorite": hr.get::<i64, _>("favorite") != 0,
                        "view_status": hr.get::<String, _>("view_status"),
                        "progress": hr.get::<i64, _>("progress"),
                        "is_missing": hr.get::<i64, _>("is_missing") != 0,
                        "duplicate_status": hr.get::<String, _>("duplicate_status"),
                        "tags": serde_json::from_str::<Value>(hr.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
                        "deep_link": he_media_deep_link(he_pub, hid, &mtype),
                    },
                }));
            }
        }
    }

    // Build Planned Releases
    let mut planned = Vec::new();
    if params.scope == "all" || params.scope == "planned" {
        for pid in matched_planned_ids.into_iter().take(20) {
            if let Some(r) = sqlx::query(
                "SELECT id, author_id, author_name, title, status, release_date, event_code, booth
                 FROM mf_planned_releases WHERE id = ?1",
            )
            .bind(pid)
            .fetch_optional(&state.pool)
            .await?
            {
                let author_id: i64 = r.get("author_id");
                planned.push(json!({
                    "id": pid,
                    "author_id": author_id,
                    "author_name": r.get::<String, _>("author_name"),
                    "title": r.get::<String, _>("title"),
                    "status": r.get::<String, _>("status"),
                    "release_date": r.get::<Option<String>, _>("release_date"),
                    "event_code": r.get::<Option<String>, _>("event_code"),
                    "booth": r.get::<Option<String>, _>("booth"),
                    "mf_deep_link": mf_author_deep_link(mf_pub, author_id),
                }));
            }
        }
    }

    // Build Signals
    let mut signals = Vec::new();
    if params.scope == "all" || params.scope == "signals" {
        for sid in matched_signal_ids.into_iter().take(20) {
            if let Some(r) = sqlx::query(
                "SELECT id, author_id, author_name, kind, title, event_code, release_date, status, confidence
                 FROM mf_social_signals WHERE id = ?1",
            )
            .bind(sid)
            .fetch_optional(&state.pool)
            .await?
            {
                signals.push(json!({
                    "id": sid,
                    "author_id": r.get::<i64, _>("author_id"),
                    "author_name": r.get::<String, _>("author_name"),
                    "kind": r.get::<String, _>("kind"),
                    "title": r.get::<String, _>("title"),
                    "event_code": r.get::<Option<String>, _>("event_code"),
                    "release_date": r.get::<Option<String>, _>("release_date"),
                    "status": r.get::<String, _>("status"),
                    "confidence": r.get::<f64, _>("confidence"),
                    "mf_deep_link": mf_signal_deep_link(mf_pub, sid),
                }));
            }
        }
    }

    Ok(Json(json!({
        "query": q,
        "authors": authors,
        "works": works,
        "planned": planned,
        "signals": signals,
    })))
}
