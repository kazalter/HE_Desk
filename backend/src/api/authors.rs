use crate::{
    auth::AuthUser,
    config::load_runtime_settings,
    error::AppError,
    state::{
        he_creator_deep_link, he_media_deep_link, he_proxy_thumb_url, mf_author_deep_link,
        mf_proxy_media_url, mf_signal_deep_link, AppState,
    },
};
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Deserialize)]
pub struct AuthorsQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default = "default_filter")]
    pub filter: String,
    #[serde(default = "default_sort")]
    pub sort: String,
}

fn default_filter() -> String {
    "all".to_string()
}
fn default_sort() -> String {
    "works".to_string()
}

pub async fn list_authors(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(params): Query<AuthorsQuery>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let mf_pub = &cfg.mangafinder_public_url;
    let q_lower = params.q.trim().to_ascii_lowercase();

    let author_rows = sqlx::query(
        "SELECT ua.id, ua.canonical_name, ua.mf_author_id, ua.avatar_url, ua.x_handle, ua.aliases_json, ua.circle_names_json,
                ma.x_last_synced_at, ma.last_checked_at
         FROM unified_authors ua
         LEFT JOIN mf_authors ma ON ma.id = ua.mf_author_id
         ORDER BY ua.canonical_name ASC",
    )
    .fetch_all(&state.pool)
    .await?;

    // Active work links per group
    let wl_rows = sqlx::query(
        "SELECT wl.mf_group_id, wl.status, hm.is_missing
         FROM work_links wl
         JOIN he_media hm ON hm.id = wl.he_media_id
         WHERE wl.status != 'manual_rejected' AND hm.is_deleted = 0
         ORDER BY CASE WHEN wl.status IN ('auto_verified', 'manual_confirmed') THEN 0 ELSE 1 END",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut group_ownership = HashMap::<i64, (&'static str, bool)>::new();
    for r in wl_rows {
        let gid: i64 = r.get("mf_group_id");
        if group_ownership.contains_key(&gid) {
            continue;
        }
        let st: String = r.get("status");
        let missing: bool = r.get::<i64, _>("is_missing") != 0;
        let own = if st == "suggested" { "probable" } else { "exact" };
        group_ownership.insert(gid, (own, missing));
    }

    // Group stats per mf_author_id
    let group_rows = sqlx::query("SELECT id, author_ids_json FROM mf_work_groups")
        .fetch_all(&state.pool)
        .await?;
    let mut mf_stats = HashMap::<i64, (usize, usize, usize, usize)>::new(); // (total, exact, probable, missing)
    for r in group_rows {
        let gid: i64 = r.get("id");
        let aids: Vec<i64> =
            serde_json::from_str(r.get::<String, _>("author_ids_json").as_str())
                .unwrap_or_default();
        for aid in aids {
            let entry = mf_stats.entry(aid).or_insert((0, 0, 0, 0));
            entry.0 += 1;
            match group_ownership.get(&gid) {
                Some(("exact", _)) => entry.1 += 1,
                Some(("probable", _)) => entry.2 += 1,
                _ => entry.3 += 1,
            }
        }
    }

    // Planned release counts per mf_author_id
    let pr_rows = sqlx::query(
        "SELECT author_id, COUNT(*) AS cnt FROM mf_planned_releases WHERE status IN ('announced', 'discovered', 'linked') GROUP BY author_id",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut planned_counts = HashMap::<i64, i64>::new();
    for r in pr_rows {
        planned_counts.insert(r.get("author_id"), r.get("cnt"));
    }

    // Author links + he_creator media counts
    let link_rows = sqlx::query(
        "SELECT al.unified_author_id, al.he_creator_key, al.status, hc.media_count, hc.cover_path
         FROM author_links al
         JOIN he_creators hc ON hc.creator_key = al.he_creator_key",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut active_he_counts = HashMap::<i64, (usize, i64, Option<String>)>::new();
    let mut suggested_link_counts = HashMap::<i64, usize>::new();
    for r in link_rows {
        let uid: i64 = r.get("unified_author_id");
        let st: String = r.get("status");
        let mcnt: i64 = r.get("media_count");
        let cover: Option<String> = r.get("cover_path");
        if st == "auto_verified" || st == "manual_confirmed" {
            let entry = active_he_counts.entry(uid).or_insert((0, 0, None));
            entry.0 += 1;
            entry.1 += mcnt;
            if entry.2.is_none() {
                entry.2 = cover;
            }
        } else if st == "suggested" {
            *suggested_link_counts.entry(uid).or_insert(0) += 1;
        }
    }

    let mut out = Vec::new();
    for r in author_rows {
        let uid: i64 = r.get("id");
        let name: String = r.get("canonical_name");
        let mf_id: Option<i64> = r.get("mf_author_id");
        let avatar_url: Option<String> = r.get("avatar_url");
        let x_handle: Option<String> = r.get("x_handle");
        let aliases_str: String = r.get("aliases_json");
        let circles_str: String = r.get("circle_names_json");

        if !q_lower.is_empty() {
            let hay = format!(
                "{} {} {} {}",
                name,
                x_handle.as_deref().unwrap_or(""),
                aliases_str,
                circles_str
            )
            .to_ascii_lowercase();
            if !hay.contains(&q_lower) {
                continue;
            }
        }

        let (mf_total, owned_exact, owned_probable, missing) =
            mf_id.and_then(|id| mf_stats.get(&id).copied()).unwrap_or((0, 0, 0, 0));
        let (linked_he_creators, he_media_count, he_cover) =
            active_he_counts.get(&uid).cloned().unwrap_or((0, 0, None));
        let suggested_links = suggested_link_counts.get(&uid).copied().unwrap_or(0);
        let upcoming = mf_id.and_then(|id| planned_counts.get(&id).copied()).unwrap_or(0);

        let is_linked = mf_id.is_some() && linked_he_creators > 0;
        match params.filter.as_str() {
            "linked" if !is_linked => continue,
            "mf_only" if mf_id.is_none() => continue,
            "he_only" if mf_id.is_some() => continue,
            "has_missing" if missing == 0 => continue,
            _ => {}
        }

        let completeness = if mf_total > 0 {
            (owned_exact as f64) / (mf_total as f64)
        } else if he_media_count > 0 {
            1.0
        } else {
            0.0
        };

        let proxy_avatar = mf_proxy_media_url(avatar_url.as_deref())
            .or_else(|| he_proxy_thumb_url(he_cover.as_deref()));

        out.push(json!({
            "id": uid,
            "canonical_name": name,
            "mf_author_id": mf_id,
            "proxy_avatar_url": proxy_avatar,
            "x_handle": x_handle,
            "aliases": serde_json::from_str::<Value>(&aliases_str).unwrap_or_else(|_| json!([])),
            "circle_names": serde_json::from_str::<Value>(&circles_str).unwrap_or_else(|_| json!([])),
            "mf_total_works": mf_total,
            "owned_exact": owned_exact,
            "owned_probable": owned_probable,
            "missing": missing,
            "upcoming_count": upcoming,
            "he_media_count": he_media_count,
            "linked_he_creators": linked_he_creators,
            "suggested_links": suggested_links,
            "completeness": completeness,
            "mf_deep_link": mf_id.map(|id| mf_author_deep_link(mf_pub, id)),
            "x_last_synced_at": r.get::<Option<String>, _>("x_last_synced_at"),
            "last_checked_at": r.get::<Option<String>, _>("last_checked_at"),
        }));
    }

    match params.sort.as_str() {
        "completeness" => out.sort_by(|a, b| {
            let ca = a.get("completeness").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let cb = b.get("completeness").and_then(|v| v.as_f64()).unwrap_or(0.0);
            cb.partial_cmp(&ca).unwrap_or(std::cmp::Ordering::Equal)
        }),
        "name" => out.sort_by(|a, b| {
            let na = a.get("canonical_name").and_then(|v| v.as_str()).unwrap_or("");
            let nb = b.get("canonical_name").and_then(|v| v.as_str()).unwrap_or("");
            na.cmp(nb)
        }),
        _ => out.sort_by(|a, b| {
            let ta = a.get("mf_total_works").and_then(|v| v.as_i64()).unwrap_or(0)
                + a.get("he_media_count").and_then(|v| v.as_i64()).unwrap_or(0);
            let tb = b.get("mf_total_works").and_then(|v| v.as_i64()).unwrap_or(0)
                + b.get("he_media_count").and_then(|v| v.as_i64()).unwrap_or(0);
            tb.cmp(&ta)
        }),
    }

    Ok(Json(json!({ "authors": out })))
}

pub async fn get_author_detail(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(uid): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let he_pub = &cfg.he_manager_public_url;
    let mf_pub = &cfg.mangafinder_public_url;

    let ua_row = sqlx::query(
        "SELECT ua.id, ua.canonical_name, ua.mf_author_id, ua.avatar_url, ua.x_handle, ua.aliases_json, ua.circle_names_json,
                ma.identity_note, ma.x_display_name, ma.x_last_synced_at, ma.x_sync_error, ma.last_checked_at
         FROM unified_authors ua
         LEFT JOIN mf_authors ma ON ma.id = ua.mf_author_id
         WHERE ua.id = ?1",
    )
    .bind(uid)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("author not found".to_string()))?;

    let mf_author_id: Option<i64> = ua_row.get("mf_author_id");
    let avatar_url: Option<String> = ua_row.get("avatar_url");

    // Author links + creator info
    let link_rows = sqlx::query(
        "SELECT al.id, al.he_creator_key, al.match_method, al.confidence, al.status, al.evidence_json,
                hc.kind, hc.screen_name, hc.display_name, hc.media_count, hc.posts_known, hc.posts_pending, hc.cover_path
         FROM author_links al
         JOIN he_creators hc ON hc.creator_key = al.he_creator_key
         WHERE al.unified_author_id = ?1
         ORDER BY CASE al.status WHEN 'manual_confirmed' THEN 0 WHEN 'auto_verified' THEN 1 WHEN 'suggested' THEN 2 ELSE 3 END",
    )
    .bind(uid)
    .fetch_all(&state.pool)
    .await?;

    let mut links = Vec::new();
    let mut active_artists = HashSet::<String>::new();
    let mut active_x_handles = HashSet::<String>::new();
    let mut first_he_cover: Option<String> = None;

    for r in link_rows {
        let hkey: String = r.get("he_creator_key");
        let st: String = r.get("status");
        let cover_path: Option<String> = r.get("cover_path");
        if st == "auto_verified" || st == "manual_confirmed" {
            if let Some(a) = hkey.strip_prefix("a:") {
                active_artists.insert(a.to_string());
            } else if let Some(x) = hkey.strip_prefix("x:") {
                active_x_handles.insert(x.to_string());
            }
            if first_he_cover.is_none() {
                first_he_cover = cover_path.clone();
            }
        }
        links.push(json!({
            "id": r.get::<i64, _>("id"),
            "he_creator_key": hkey,
            "kind": r.get::<String, _>("kind"),
            "screen_name": r.get::<Option<String>, _>("screen_name"),
            "display_name": r.get::<Option<String>, _>("display_name"),
            "media_count": r.get::<i64, _>("media_count"),
            "posts_known": r.get::<i64, _>("posts_known"),
            "posts_pending": r.get::<i64, _>("posts_pending"),
            "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
            "match_method": r.get::<String, _>("match_method"),
            "confidence": r.get::<f64, _>("confidence"),
            "status": st,
            "evidence": serde_json::from_str::<Value>(r.get::<String, _>("evidence_json").as_str()).unwrap_or_else(|_| json!([])),
            "he_deep_link": he_creator_deep_link(he_pub, &hkey),
        }));
    }

    // MangaFinder work groups for this author
    let mut mf_works = Vec::new();
    let mut paired_he_media_ids = HashSet::<i64>::new();
    let mut owned_exact = 0usize;
    let mut owned_probable = 0usize;
    let mut missing = 0usize;

    if let Some(mfid) = mf_author_id {
        // Preload sources per group
        let src_rows = sqlx::query(
            "SELECT group_id, work_id, provider, external_id, source_url, canonical_source_key
             FROM mf_work_sources WHERE group_id IS NOT NULL",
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
                "canonical_source_key": sr.get::<Option<String>, _>("canonical_source_key"),
            }));
        }

        let group_rows = sqlx::query(
            "SELECT id, title, description, cover_url, status, year, language, tags_json, providers_json, author_ids_json, edition_count, first_source_at, latest_source_at
             FROM mf_work_groups
             ORDER BY latest_source_at DESC, id DESC",
        )
        .fetch_all(&state.pool)
        .await?;

        for gr in group_rows {
            let aids: Vec<i64> =
                serde_json::from_str(gr.get::<String, _>("author_ids_json").as_str())
                    .unwrap_or_default();
            if !aids.contains(&mfid) {
                continue;
            }
            let gid: i64 = gr.get("id");
            let link_row = sqlx::query(
                "SELECT wl.id AS link_id, wl.he_media_id, wl.link_kind, wl.match_method, wl.confidence, wl.status, wl.evidence_json,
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
                let cover_path: Option<String> = lr.get("cover_path");
                paired_he_media_ids.insert(hid);
                let own = if lst == "suggested" {
                    owned_probable += 1;
                    "owned_probable"
                } else {
                    owned_exact += 1;
                    "owned_exact"
                };
                (
                    own,
                    Some(json!({
                        "link_id": lr.get::<i64, _>("link_id"),
                        "link_status": lst,
                        "match_method": lr.get::<String, _>("match_method"),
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
                missing += 1;
                ("missing", None)
            };

            let cover_url: Option<String> = gr.get("cover_url");
            mf_works.push(json!({
                "mf_group_id": gid,
                "title": gr.get::<String, _>("title"),
                "description": gr.get::<Option<String>, _>("description"),
                "proxy_cover_url": mf_proxy_media_url(cover_url.as_deref())
                    .or_else(|| he_info.as_ref().and_then(|v| v.get("proxy_cover_url").and_then(|c| c.as_str()).map(|s| s.to_string()))),
                "status": gr.get::<Option<String>, _>("status"),
                "year": gr.get::<Option<i64>, _>("year"),
                "language": gr.get::<Option<String>, _>("language"),
                "tags": serde_json::from_str::<Value>(gr.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
                "providers": serde_json::from_str::<Value>(gr.get::<String, _>("providers_json").as_str()).unwrap_or_else(|_| json!([])),
                "sources": group_sources.get(&gid).cloned().unwrap_or_default(),
                "edition_count": gr.get::<i64, _>("edition_count"),
                "first_source_at": gr.get::<Option<String>, _>("first_source_at"),
                "latest_source_at": gr.get::<Option<String>, _>("latest_source_at"),
                "ownership": ownership,
                "he_media": he_info,
                "mf_deep_link": mf_author_deep_link(mf_pub, mfid),
            }));
        }
    }

    // HE Manager works belonging to linked artists or X handles (that aren't paired in mf_works)
    let mut he_other_media = Vec::new();
    if !active_artists.is_empty() || !active_x_handles.is_empty() {
        let he_rows = sqlx::query(
            "SELECT id, title, media_type, cover_path, duration, page_count, rating, favorite, view_status, progress, artist, source_site, source_url, is_missing, duplicate_status, tags_json, created_at
             FROM he_media
             WHERE is_deleted = 0
             ORDER BY created_at DESC",
        )
        .fetch_all(&state.pool)
        .await?;

        for r in he_rows {
            let hid: i64 = r.get("id");
            if paired_he_media_ids.contains(&hid) {
                continue;
            }
            let artist: Option<String> = r.get("artist");
            let source_url: Option<String> = r.get("source_url");
            let matches_artist = artist
                .as_deref()
                .map(|a| active_artists.contains(a))
                .unwrap_or(false);
            let matches_x = source_url
                .as_deref()
                .map(|u| {
                    let ul = u.to_ascii_lowercase();
                    active_x_handles
                        .iter()
                        .any(|sn| ul.contains(&format!("/{}", sn.to_ascii_lowercase())))
                })
                .unwrap_or(false);
            if !matches_artist && !matches_x {
                continue;
            }
            let mtype: String = r.get("media_type");
            let cover_path: Option<String> = r.get("cover_path");
            he_other_media.push(json!({
                "id": hid,
                "title": r.get::<String, _>("title"),
                "media_type": mtype,
                "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                "duration": r.get::<Option<i64>, _>("duration"),
                "page_count": r.get::<Option<i64>, _>("page_count"),
                "rating": r.get::<i64, _>("rating"),
                "favorite": r.get::<i64, _>("favorite") != 0,
                "view_status": r.get::<String, _>("view_status"),
                "progress": r.get::<i64, _>("progress"),
                "artist": artist,
                "source_site": r.get::<Option<String>, _>("source_site"),
                "is_missing": r.get::<i64, _>("is_missing") != 0,
                "duplicate_status": r.get::<String, _>("duplicate_status"),
                "tags": serde_json::from_str::<Value>(r.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
                "created_at": r.get::<String, _>("created_at"),
                "deep_link": he_media_deep_link(he_pub, hid, &mtype),
            }));
        }
    }

    // Planned releases, digest, signals, activities for mf_author_id
    let (planned, digest, signals, activities) = if let Some(mfid) = mf_author_id {
        let pr_rows = sqlx::query(
            "SELECT id, title, status, release_date, event_code, booth, linked_group_id, signal_count, updated_at
             FROM mf_planned_releases WHERE author_id = ?1 ORDER BY updated_at DESC",
        )
        .bind(mfid)
        .fetch_all(&state.pool)
        .await?;
        let planned: Vec<Value> = pr_rows
            .into_iter()
            .map(|r| {
                json!({
                    "id": r.get::<i64, _>("id"),
                    "title": r.get::<String, _>("title"),
                    "status": r.get::<String, _>("status"),
                    "release_date": r.get::<Option<String>, _>("release_date"),
                    "event_code": r.get::<Option<String>, _>("event_code"),
                    "booth": r.get::<Option<String>, _>("booth"),
                    "linked_group_id": r.get::<Option<i64>, _>("linked_group_id"),
                    "signal_count": r.get::<i64, _>("signal_count"),
                    "updated_at": r.get::<Option<String>, _>("updated_at"),
                })
            })
            .collect();

        let digest_row = sqlx::query(
            "SELECT summary, period_type, period_start, period_end, highlights_json, uncertainties_json, model, updated_at
             FROM mf_author_digests WHERE author_id = ?1",
        )
        .bind(mfid)
        .fetch_optional(&state.pool)
        .await?;
        let digest = digest_row.map(|r| {
            json!({
                "summary": r.get::<String, _>("summary"),
                "period_type": r.get::<String, _>("period_type"),
                "period_start": r.get::<Option<String>, _>("period_start"),
                "period_end": r.get::<Option<String>, _>("period_end"),
                "highlights": serde_json::from_str::<Value>(r.get::<String, _>("highlights_json").as_str()).unwrap_or_else(|_| json!([])),
                "uncertainties": serde_json::from_str::<Value>(r.get::<String, _>("uncertainties_json").as_str()).unwrap_or_else(|_| json!([])),
                "model": r.get::<Option<String>, _>("model"),
                "updated_at": r.get::<Option<String>, _>("updated_at"),
            })
        });

        let sig_rows = sqlx::query(
            "SELECT id, kind, title, event_code, booth, release_date, store_urls_json, confidence, status, is_read, evidence_json, updated_at
             FROM mf_social_signals WHERE author_id = ?1 ORDER BY updated_at DESC LIMIT 30",
        )
        .bind(mfid)
        .fetch_all(&state.pool)
        .await?;
        let signals: Vec<Value> = sig_rows
            .into_iter()
            .map(|r| {
                let sid: i64 = r.get("id");
                json!({
                    "id": sid,
                    "kind": r.get::<String, _>("kind"),
                    "title": r.get::<String, _>("title"),
                    "event_code": r.get::<Option<String>, _>("event_code"),
                    "booth": r.get::<Option<String>, _>("booth"),
                    "release_date": r.get::<Option<String>, _>("release_date"),
                    "store_urls": serde_json::from_str::<Value>(r.get::<String, _>("store_urls_json").as_str()).unwrap_or_else(|_| json!([])),
                    "confidence": r.get::<f64, _>("confidence"),
                    "status": r.get::<String, _>("status"),
                    "is_read": r.get::<i64, _>("is_read") != 0,
                    "evidence": serde_json::from_str::<Value>(r.get::<String, _>("evidence_json").as_str()).unwrap_or_else(|_| json!([])),
                    "updated_at": r.get::<String, _>("updated_at"),
                    "mf_deep_link": mf_signal_deep_link(mf_pub, sid),
                })
            })
            .collect();

        let act_rows = sqlx::query(
            "SELECT id, category, headline, summary, importance, is_read, ended_at
             FROM mf_social_activities WHERE author_id = ?1 ORDER BY ended_at DESC LIMIT 40",
        )
        .bind(mfid)
        .fetch_all(&state.pool)
        .await?;
        let activities: Vec<Value> = act_rows
            .into_iter()
            .map(|r| {
                json!({
                    "id": r.get::<i64, _>("id"),
                    "category": r.get::<String, _>("category"),
                    "headline": r.get::<String, _>("headline"),
                    "summary": r.get::<String, _>("summary"),
                    "importance": r.get::<String, _>("importance"),
                    "is_read": r.get::<i64, _>("is_read") != 0,
                    "ended_at": r.get::<String, _>("ended_at"),
                })
            })
            .collect();

        (planned, digest, signals, activities)
    } else {
        (Vec::new(), None, Vec::new(), Vec::new())
    };

    let total_mf = mf_works.len();
    let ratio = if total_mf > 0 {
        (owned_exact as f64) / (total_mf as f64)
    } else {
        1.0
    };
    let proxy_avatar = mf_proxy_media_url(avatar_url.as_deref())
        .or_else(|| he_proxy_thumb_url(first_he_cover.as_deref()));

    Ok(Json(json!({
        "author": {
            "id": uid,
            "canonical_name": ua_row.get::<String, _>("canonical_name"),
            "mf_author_id": mf_author_id,
            "proxy_avatar_url": proxy_avatar,
            "x_handle": ua_row.get::<Option<String>, _>("x_handle"),
            "x_display_name": ua_row.get::<Option<String>, _>("x_display_name"),
            "x_last_synced_at": ua_row.get::<Option<String>, _>("x_last_synced_at"),
            "x_sync_error": ua_row.get::<Option<String>, _>("x_sync_error"),
            "last_checked_at": ua_row.get::<Option<String>, _>("last_checked_at"),
            "identity_note": ua_row.get::<Option<String>, _>("identity_note"),
            "aliases": serde_json::from_str::<Value>(ua_row.get::<String, _>("aliases_json").as_str()).unwrap_or_else(|_| json!([])),
            "circle_names": serde_json::from_str::<Value>(ua_row.get::<String, _>("circle_names_json").as_str()).unwrap_or_else(|_| json!([])),
            "mf_deep_link": mf_author_id.map(|id| mf_author_deep_link(mf_pub, id)),
        },
        "completeness": {
            "total_mf_groups": total_mf,
            "owned_exact": owned_exact,
            "owned_probable": owned_probable,
            "missing": missing,
            "he_other_count": he_other_media.len(),
            "ratio": ratio,
        },
        "links": links,
        "works": mf_works,
        "he_other_media": he_other_media,
        "planned_releases": planned,
        "social_digest": digest,
        "social_signals": signals,
        "social_activities": activities,
    })))
}
