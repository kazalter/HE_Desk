use crate::{
    auth::AuthUser,
    config::load_runtime_settings,
    error::AppError,
    state::{he_media_deep_link, he_proxy_thumb_url, mf_author_deep_link, mf_proxy_media_url, AppState},
};
use axum::{
    extract::{Query, State},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::HashMap;

#[derive(Debug, Deserialize)]
pub struct CompletenessWorksQuery {
    #[serde(default = "default_status")]
    pub status: String,
    pub author_id: Option<i64>,
    #[serde(default)]
    pub q: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default)]
    pub offset: usize,
}

fn default_status() -> String {
    "missing".to_string()
}
fn default_limit() -> usize {
    60
}

pub async fn get_overview(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let mf_pub = &cfg.mangafinder_public_url;

    // Load active work links per group
    let wl_rows = sqlx::query(
        "SELECT wl.mf_group_id, wl.status
         FROM work_links wl
         JOIN he_media hm ON hm.id = wl.he_media_id
         WHERE wl.status != 'manual_rejected' AND hm.is_deleted = 0
         ORDER BY CASE WHEN wl.status IN ('auto_verified', 'manual_confirmed') THEN 0 ELSE 1 END",
    )
    .fetch_all(&state.pool)
    .await?;

    let mut group_ownership = HashMap::<i64, &'static str>::new();
    for r in wl_rows {
        let gid: i64 = r.get("mf_group_id");
        if group_ownership.contains_key(&gid) {
            continue;
        }
        let st: String = r.get("status");
        group_ownership.insert(gid, if st == "suggested" { "probable" } else { "exact" });
    }

    let group_rows = sqlx::query("SELECT id, author_ids_json FROM mf_work_groups")
        .fetch_all(&state.pool)
        .await?;

    let total_mf_groups = group_rows.len();
    let mut global_exact = 0usize;
    let mut global_probable = 0usize;
    let mut global_missing = 0usize;
    let mut mf_stats = HashMap::<i64, (usize, usize, usize, usize)>::new();

    for r in group_rows {
        let gid: i64 = r.get("id");
        let own = group_ownership.get(&gid).copied();
        match own {
            Some("exact") => global_exact += 1,
            Some("probable") => global_probable += 1,
            _ => global_missing += 1,
        }
        let aids: Vec<i64> =
            serde_json::from_str(r.get::<String, _>("author_ids_json").as_str())
                .unwrap_or_default();
        for aid in aids {
            let entry = mf_stats.entry(aid).or_insert((0, 0, 0, 0));
            entry.0 += 1;
            match own {
                Some("exact") => entry.1 += 1,
                Some("probable") => entry.2 += 1,
                _ => entry.3 += 1,
            }
        }
    }

    let planned_rows = sqlx::query(
        "SELECT author_id, COUNT(*) AS cnt FROM mf_planned_releases WHERE status IN ('announced', 'discovered', 'linked') GROUP BY author_id",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut planned_counts = HashMap::<i64, i64>::new();
    for r in planned_rows {
        planned_counts.insert(r.get("author_id"), r.get("cnt"));
    }

    let author_rows = sqlx::query(
        "SELECT ua.id AS unified_author_id, ma.id AS mf_author_id, ma.name, ma.avatar_url, ma.x_handle
         FROM mf_authors ma
         LEFT JOIN unified_authors ua ON ua.mf_author_id = ma.id
         ORDER BY ma.name ASC",
    )
    .fetch_all(&state.pool)
    .await?;

    let mut authors = Vec::new();
    for r in author_rows {
        let mfid: i64 = r.get("mf_author_id");
        let (total, exact, probable, missing) = mf_stats.get(&mfid).copied().unwrap_or((0, 0, 0, 0));
        let ratio = if total > 0 {
            (exact as f64) / (total as f64)
        } else {
            1.0
        };
        let avatar: Option<String> = r.get("avatar_url");
        authors.push(json!({
            "unified_author_id": r.get::<Option<i64>, _>("unified_author_id"),
            "mf_author_id": mfid,
            "name": r.get::<String, _>("name"),
            "proxy_avatar_url": mf_proxy_media_url(avatar.as_deref()),
            "x_handle": r.get::<Option<String>, _>("x_handle"),
            "total": total,
            "owned_exact": exact,
            "owned_probable": probable,
            "missing": missing,
            "upcoming_count": planned_counts.get(&mfid).copied().unwrap_or(0),
            "ratio": ratio,
            "mf_deep_link": mf_author_deep_link(mf_pub, mfid),
        }));
    }
    authors.sort_by(|a, b| {
        let ma = a.get("missing").and_then(|v| v.as_i64()).unwrap_or(0);
        let mb = b.get("missing").and_then(|v| v.as_i64()).unwrap_or(0);
        mb.cmp(&ma)
    });

    let he_missing_files: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM he_media WHERE is_deleted = 0 AND is_missing = 1",
    )
    .fetch_one(&state.pool)
    .await?;
    let he_suspected_duplicates: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM he_media WHERE is_deleted = 0 AND duplicate_status IN ('strong_duplicate', 'suspected_duplicate', 'weak_suspected', 'dedup_pending')",
    )
    .fetch_one(&state.pool)
    .await?;
    let pending_suggestions: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM work_links WHERE status = 'suggested') + (SELECT COUNT(*) FROM author_links WHERE status = 'suggested')",
    )
    .fetch_one(&state.pool)
    .await?;

    let series_rows = sqlx::query(
        "SELECT id, title, members_json, missing_volumes_json, updated_at FROM mf_series ORDER BY title ASC",
    )
    .fetch_all(&state.pool)
    .await?;
    let series: Vec<Value> = series_rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<i64, _>("id"),
                "title": r.get::<String, _>("title"),
                "members": serde_json::from_str::<Value>(r.get::<String, _>("members_json").as_str()).unwrap_or_else(|_| json!([])),
                "missing_volumes": serde_json::from_str::<Value>(r.get::<String, _>("missing_volumes_json").as_str()).unwrap_or_else(|_| json!([])),
                "updated_at": r.get::<Option<String>, _>("updated_at"),
            })
        })
        .collect();

    let ratio = if total_mf_groups > 0 {
        (global_exact as f64) / (total_mf_groups as f64)
    } else {
        1.0
    };

    Ok(Json(json!({
        "summary": {
            "tracked_authors": authors.len(),
            "total_mf_groups": total_mf_groups,
            "owned_exact": global_exact,
            "owned_probable": global_probable,
            "missing": global_missing,
            "ratio": ratio,
            "he_missing_files": he_missing_files,
            "he_suspected_duplicates": he_suspected_duplicates,
            "pending_suggestions": pending_suggestions,
        },
        "authors": authors,
        "series": series,
    })))
}

pub async fn get_works(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(params): Query<CompletenessWorksQuery>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let he_pub = &cfg.he_manager_public_url;
    let mf_pub = &cfg.mangafinder_public_url;
    let limit = params.limit.clamp(1, 200);
    let offset = params.offset;
    let q_lower = params.q.trim().to_ascii_lowercase();

    if params.status == "disk_missing" || params.status == "duplicate" {
        let cond = if params.status == "disk_missing" {
            "is_deleted = 0 AND is_missing = 1"
        } else {
            "is_deleted = 0 AND duplicate_status IN ('strong_duplicate', 'suspected_duplicate', 'weak_suspected', 'dedup_pending')"
        };
        let sql = format!(
            "SELECT id, title, media_type, cover_path, page_count, rating, favorite, view_status, progress, artist, source_site, is_missing, duplicate_status, tags_json, created_at
             FROM he_media WHERE {cond} ORDER BY created_at DESC"
        );
        let rows = sqlx::query(&sql).fetch_all(&state.pool).await?;
        let mut all_items = Vec::new();
        for r in rows {
            let title: String = r.get("title");
            let artist: Option<String> = r.get("artist");
            if !q_lower.is_empty() {
                let hay = format!("{} {}", title, artist.as_deref().unwrap_or("")).to_ascii_lowercase();
                if !hay.contains(&q_lower) {
                    continue;
                }
            }
            let id: i64 = r.get("id");
            let mtype: String = r.get("media_type");
            let cover_path: Option<String> = r.get("cover_path");
            all_items.push(json!({
                "kind": "he_health",
                "mf_group_id": null,
                "title": title,
                "author_names": artist.clone().into_iter().collect::<Vec<_>>(),
                "ownership": "owned_exact",
                "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                "providers": r.get::<Option<String>, _>("source_site").into_iter().collect::<Vec<_>>(),
                "he_media": {
                    "id": id,
                    "title": title,
                    "media_type": mtype,
                    "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                    "page_count": r.get::<Option<i64>, _>("page_count"),
                    "rating": r.get::<i64, _>("rating"),
                    "favorite": r.get::<i64, _>("favorite") != 0,
                    "view_status": r.get::<String, _>("view_status"),
                    "progress": r.get::<i64, _>("progress"),
                    "is_missing": r.get::<i64, _>("is_missing") != 0,
                    "duplicate_status": r.get::<String, _>("duplicate_status"),
                    "tags": serde_json::from_str::<Value>(r.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
                    "deep_link": he_media_deep_link(he_pub, id, &mtype),
                }
            }));
        }
        let total = all_items.len();
        let page: Vec<Value> = all_items.into_iter().skip(offset).take(limit).collect();
        return Ok(Json(json!({ "items": page, "total": total })));
    }

    // MangaFinder catalog completeness filter: missing | probable | owned
    let mf_author_rows = sqlx::query("SELECT id, name FROM mf_authors")
        .fetch_all(&state.pool)
        .await?;
    let mut mf_author_names = HashMap::<i64, String>::new();
    for r in mf_author_rows {
        mf_author_names.insert(r.get("id"), r.get("name"));
    }

    let src_rows = sqlx::query(
        "SELECT group_id, work_id, provider, external_id, source_url FROM mf_work_sources WHERE group_id IS NOT NULL",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut group_sources = HashMap::<i64, Vec<Value>>::new();
    for sr in src_rows {
        let gid: i64 = sr.get("group_id");
        group_sources.entry(gid).or_default().push(json!({
            "work_id": sr.get::<i64, _>("work_id"),
            "provider": sr.get::<String, _>("provider"),
            "external_id": sr.get::<String, _>("external_id"),
            "source_url": sr.get::<Option<String>, _>("source_url"),
        }));
    }

    let wl_rows = sqlx::query(
        "SELECT wl.id AS link_id, wl.mf_group_id, wl.he_media_id, wl.link_kind, wl.status, wl.confidence, wl.evidence_json,
                hm.title AS he_title, hm.media_type, hm.cover_path, hm.view_status, hm.progress, hm.page_count, hm.rating, hm.favorite, hm.is_missing, hm.duplicate_status, hm.tags_json
         FROM work_links wl
         JOIN he_media hm ON hm.id = wl.he_media_id
         WHERE wl.status != 'manual_rejected' AND hm.is_deleted = 0
         ORDER BY CASE WHEN wl.status IN ('auto_verified', 'manual_confirmed') THEN 0 ELSE 1 END, wl.confidence DESC",
    )
    .fetch_all(&state.pool)
    .await?;

    let mut group_link_map = HashMap::<i64, (&'static str, Value)>::new();
    for r in wl_rows {
        let gid: i64 = r.get("mf_group_id");
        if group_link_map.contains_key(&gid) {
            continue;
        }
        let hid: i64 = r.get("he_media_id");
        let hmtype: String = r.get("media_type");
        let lst: String = r.get("status");
        let own = if lst == "suggested" {
            "owned_probable"
        } else {
            "owned_exact"
        };
        let cover_path: Option<String> = r.get("cover_path");
        group_link_map.insert(
            gid,
            (
                own,
                json!({
                    "link_id": r.get::<i64, _>("link_id"),
                    "link_status": lst,
                    "confidence": r.get::<f64, _>("confidence"),
                    "evidence": serde_json::from_str::<Value>(r.get::<String, _>("evidence_json").as_str()).unwrap_or_else(|_| json!([])),
                    "id": hid,
                    "title": r.get::<String, _>("he_title"),
                    "media_type": hmtype,
                    "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                    "view_status": r.get::<String, _>("view_status"),
                    "progress": r.get::<i64, _>("progress"),
                    "page_count": r.get::<Option<i64>, _>("page_count"),
                    "rating": r.get::<i64, _>("rating"),
                    "favorite": r.get::<i64, _>("favorite") != 0,
                    "is_missing": r.get::<i64, _>("is_missing") != 0,
                    "duplicate_status": r.get::<String, _>("duplicate_status"),
                    "tags": serde_json::from_str::<Value>(r.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
                    "deep_link": he_media_deep_link(he_pub, hid, &hmtype),
                }),
            ),
        );
    }

    let group_rows = sqlx::query(
        "SELECT id, title, cover_url, providers_json, author_ids_json, edition_count, latest_source_at
         FROM mf_work_groups
         ORDER BY latest_source_at DESC, id DESC",
    )
    .fetch_all(&state.pool)
    .await?;

    let mut matched = Vec::new();
    for gr in group_rows {
        let gid: i64 = gr.get("id");
        let aids: Vec<i64> =
            serde_json::from_str(gr.get::<String, _>("author_ids_json").as_str())
                .unwrap_or_default();
        if let Some(filter_aid) = params.author_id {
            if !aids.contains(&filter_aid) {
                continue;
            }
        }
        let (ownership, he_info) = match group_link_map.get(&gid) {
            Some((own, info)) => (*own, Some(info.clone())),
            None => ("missing", None),
        };
        match params.status.as_str() {
            "missing" if ownership != "missing" => continue,
            "probable" if ownership != "owned_probable" => continue,
            "owned" if ownership != "owned_exact" => continue,
            _ => {}
        }

        let title: String = gr.get("title");
        let author_names: Vec<String> = aids
            .iter()
            .filter_map(|id| mf_author_names.get(id).cloned())
            .collect();
        if !q_lower.is_empty() {
            let hay = format!("{} {}", title, author_names.join(" ")).to_ascii_lowercase();
            if !hay.contains(&q_lower) {
                continue;
            }
        }

        let cover_url: Option<String> = gr.get("cover_url");
        let first_author_id = aids.first().copied();
        let sources = group_sources.get(&gid).cloned().unwrap_or_default();
        let first_work_id = sources
            .first()
            .and_then(|s| s.get("work_id").and_then(|v| v.as_i64()));
        let first_provider = sources
            .first()
            .and_then(|s| s.get("provider").and_then(|v| v.as_str()))
            .map(|s| s.to_string());

        matched.push(json!({
            "kind": "completeness_work",
            "mf_group_id": gid,
            "title": title,
            "author_names": author_names,
            "mf_author_id": first_author_id,
            "ownership": ownership,
            "proxy_cover_url": mf_proxy_media_url(cover_url.as_deref()),
            "providers": serde_json::from_str::<Value>(gr.get::<String, _>("providers_json").as_str()).unwrap_or_else(|_| json!([])),
            "edition_count": gr.get::<i64, _>("edition_count"),
            "latest_source_at": gr.get::<Option<String>, _>("latest_source_at"),
            "mf_deep_link": first_author_id.map(|aid| mf_author_deep_link(mf_pub, aid)),
            "first_work_id": first_work_id,
            "first_provider": first_provider,
            "sources": sources,
            "he_media": he_info,
        }));
    }

    let total = matched.len();
    let page: Vec<Value> = matched.into_iter().skip(offset).take(limit).collect();
    Ok(Json(json!({ "items": page, "total": total })))
}
