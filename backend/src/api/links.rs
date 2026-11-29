use crate::{
    auth::AuthUser,
    config::load_runtime_settings,
    error::AppError,
    state::{he_media_deep_link, he_proxy_thumb_url, mf_proxy_media_url, AppState},
    sync::post_sync_pipeline,
};
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    Json,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;

#[derive(Debug, Deserialize)]
pub struct ManualAuthorLinkPayload {
    pub unified_author_id: i64,
    pub he_creator_key: String,
}

#[derive(Debug, Deserialize)]
pub struct ManualWorkLinkPayload {
    pub mf_group_id: i64,
    pub he_media_id: i64,
}

#[derive(Debug, Deserialize)]
pub struct SearchPickerQuery {
    #[serde(default)]
    pub q: String,
}

pub async fn list_suggestions(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let he_pub = &cfg.he_manager_public_url;

    let author_rows = sqlx::query(
        "SELECT al.id, al.unified_author_id, al.he_creator_key, al.match_method, al.confidence, al.evidence_json,
                ua.canonical_name, ua.avatar_url,
                hc.kind, hc.screen_name, hc.display_name, hc.media_count, hc.cover_path
         FROM author_links al
         JOIN unified_authors ua ON ua.id = al.unified_author_id
         JOIN he_creators hc ON hc.creator_key = al.he_creator_key
         WHERE al.status = 'suggested'
         ORDER BY al.confidence DESC, al.id DESC",
    )
    .fetch_all(&state.pool)
    .await?;

    let author_suggestions: Vec<Value> = author_rows
        .into_iter()
        .map(|r| {
            let mf_avatar: Option<String> = r.get("avatar_url");
            let he_cover: Option<String> = r.get("cover_path");
            json!({
                "id": r.get::<i64, _>("id"),
                "unified_author_id": r.get::<i64, _>("unified_author_id"),
                "canonical_name": r.get::<String, _>("canonical_name"),
                "mf_proxy_avatar_url": mf_proxy_media_url(mf_avatar.as_deref()),
                "he_creator_key": r.get::<String, _>("he_creator_key"),
                "he_kind": r.get::<String, _>("kind"),
                "he_display_name": r.get::<Option<String>, _>("display_name").or_else(|| r.get("screen_name")),
                "he_media_count": r.get::<i64, _>("media_count"),
                "he_proxy_cover_url": he_proxy_thumb_url(he_cover.as_deref()),
                "match_method": r.get::<String, _>("match_method"),
                "confidence": r.get::<f64, _>("confidence"),
                "evidence": serde_json::from_str::<Value>(r.get::<String, _>("evidence_json").as_str()).unwrap_or_else(|_| json!([])),
            })
        })
        .collect();

    let work_rows = sqlx::query(
        "SELECT wl.id, wl.mf_group_id, wl.he_media_id, wl.match_method, wl.confidence, wl.evidence_json,
                mg.title AS mf_title, mg.cover_url AS mf_cover,
                hm.title AS he_title, hm.media_type AS he_media_type, hm.cover_path AS he_cover, hm.page_count AS he_pages, hm.artist AS he_artist
         FROM work_links wl
         JOIN mf_work_groups mg ON mg.id = wl.mf_group_id
         JOIN he_media hm ON hm.id = wl.he_media_id
         WHERE wl.status = 'suggested' AND hm.is_deleted = 0
         ORDER BY wl.confidence DESC, wl.id DESC
         LIMIT 100",
    )
    .fetch_all(&state.pool)
    .await?;

    let work_suggestions: Vec<Value> = work_rows
        .into_iter()
        .map(|r| {
            let hid: i64 = r.get("he_media_id");
            let hmtype: String = r.get("he_media_type");
            let mf_cover: Option<String> = r.get("mf_cover");
            let he_cover: Option<String> = r.get("he_cover");
            json!({
                "id": r.get::<i64, _>("id"),
                "mf_group_id": r.get::<i64, _>("mf_group_id"),
                "mf_title": r.get::<String, _>("mf_title"),
                "mf_proxy_cover_url": mf_proxy_media_url(mf_cover.as_deref()),
                "he_media_id": hid,
                "he_title": r.get::<String, _>("he_title"),
                "he_artist": r.get::<Option<String>, _>("he_artist"),
                "he_pages": r.get::<Option<i64>, _>("he_pages"),
                "he_proxy_cover_url": he_proxy_thumb_url(he_cover.as_deref()),
                "he_deep_link": he_media_deep_link(he_pub, hid, &hmtype),
                "match_method": r.get::<String, _>("match_method"),
                "confidence": r.get::<f64, _>("confidence"),
                "evidence": serde_json::from_str::<Value>(r.get::<String, _>("evidence_json").as_str()).unwrap_or_else(|_| json!([])),
            })
        })
        .collect();

    Ok(Json(json!({
        "author_suggestions": author_suggestions,
        "work_suggestions": work_suggestions,
    })))
}

pub async fn confirm_author_link(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(link_id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "UPDATE author_links SET status = 'manual_confirmed', updated_at = ?1 WHERE id = ?2",
    )
    .bind(&now)
    .bind(link_id)
    .execute(&state.pool)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("author link not found".to_string()));
    }
    post_sync_pipeline(&state.pool).await?;
    Ok(Json(json!({ "ok": true, "status": "manual_confirmed" })))
}

pub async fn reject_author_link(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(link_id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "UPDATE author_links SET status = 'manual_rejected', updated_at = ?1 WHERE id = ?2",
    )
    .bind(&now)
    .bind(link_id)
    .execute(&state.pool)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("author link not found".to_string()));
    }
    post_sync_pipeline(&state.pool).await?;
    Ok(Json(json!({ "ok": true, "status": "manual_rejected" })))
}

pub async fn create_manual_author_link(
    _user: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<ManualAuthorLinkPayload>,
) -> Result<impl IntoResponse, AppError> {
    let now = Utc::now().to_rfc3339();
    let ev = json!([{ "type": "manual_link", "note": "linked by user in He Desk" }]).to_string();
    sqlx::query(
        "INSERT INTO author_links (unified_author_id, he_creator_key, match_method, confidence, status, evidence_json, created_at, updated_at)
         VALUES (?1, ?2, 'manual', 1.0, 'manual_confirmed', ?3, ?4, ?4)
         ON CONFLICT(unified_author_id, he_creator_key) DO UPDATE SET
            match_method = 'manual',
            confidence = 1.0,
            status = 'manual_confirmed',
            evidence_json = excluded.evidence_json,
            updated_at = excluded.updated_at",
    )
    .bind(payload.unified_author_id)
    .bind(&payload.he_creator_key)
    .bind(ev)
    .bind(&now)
    .execute(&state.pool)
    .await?;
    post_sync_pipeline(&state.pool).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn confirm_work_link(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(link_id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "UPDATE work_links SET status = 'manual_confirmed', updated_at = ?1 WHERE id = ?2",
    )
    .bind(&now)
    .bind(link_id)
    .execute(&state.pool)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("work link not found".to_string()));
    }
    post_sync_pipeline(&state.pool).await?;
    Ok(Json(json!({ "ok": true, "status": "manual_confirmed" })))
}

pub async fn reject_work_link(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(link_id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "UPDATE work_links SET status = 'manual_rejected', updated_at = ?1 WHERE id = ?2",
    )
    .bind(&now)
    .bind(link_id)
    .execute(&state.pool)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("work link not found".to_string()));
    }
    post_sync_pipeline(&state.pool).await?;
    Ok(Json(json!({ "ok": true, "status": "manual_rejected" })))
}

pub async fn create_manual_work_link(
    _user: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<ManualWorkLinkPayload>,
) -> Result<impl IntoResponse, AppError> {
    let now = Utc::now().to_rfc3339();
    let ev = json!([{ "type": "manual_link", "note": "linked by user in He Desk" }]).to_string();
    sqlx::query(
        "INSERT INTO work_links (mf_group_id, mf_work_id, canonical_source_key, he_media_id, link_kind, match_method, confidence, status, evidence_json, created_at, updated_at)
         VALUES (?1, NULL, NULL, ?2, 'manual', 'manual', 1.0, 'manual_confirmed', ?3, ?4, ?4)
         ON CONFLICT(mf_group_id, he_media_id) DO UPDATE SET
            link_kind = 'manual',
            match_method = 'manual',
            confidence = 1.0,
            status = 'manual_confirmed',
            evidence_json = excluded.evidence_json,
            updated_at = excluded.updated_at",
    )
    .bind(payload.mf_group_id)
    .bind(payload.he_media_id)
    .bind(ev)
    .bind(&now)
    .execute(&state.pool)
    .await?;
    post_sync_pipeline(&state.pool).await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn list_he_creators_picker(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(params): Query<SearchPickerQuery>,
) -> Result<impl IntoResponse, AppError> {
    let q = params.q.trim();
    let like = format!("%{q}%");
    let rows = sqlx::query(
        "SELECT creator_key, kind, screen_name, display_name, media_count
         FROM he_creators
         WHERE ?1 = '' OR creator_key LIKE ?2 OR COALESCE(display_name, '') LIKE ?2 OR COALESCE(screen_name, '') LIKE ?2
         ORDER BY media_count DESC
         LIMIT 50",
    )
    .bind(q)
    .bind(&like)
    .fetch_all(&state.pool)
    .await?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "creator_key": r.get::<String, _>("creator_key"),
                "kind": r.get::<String, _>("kind"),
                "screen_name": r.get::<Option<String>, _>("screen_name"),
                "display_name": r.get::<Option<String>, _>("display_name"),
                "media_count": r.get::<i64, _>("media_count"),
            })
        })
        .collect();
    Ok(Json(json!({ "creators": items })))
}

pub async fn search_he_media_picker(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(params): Query<SearchPickerQuery>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let he_pub = &cfg.he_manager_public_url;
    let q = params.q.trim();
    let like = format!("%{q}%");
    let rows = sqlx::query(
        "SELECT id, title, media_type, cover_path, page_count, artist
         FROM he_media
         WHERE is_deleted = 0
           AND (?1 = '' OR title LIKE ?2 OR COALESCE(artist, '') LIKE ?2)
         ORDER BY created_at DESC, id DESC
         LIMIT 30",
    )
    .bind(q)
    .bind(&like)
    .fetch_all(&state.pool)
    .await?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let id: i64 = r.get("id");
            let mtype: String = r.get("media_type");
            let cover_path: Option<String> = r.get("cover_path");
            json!({
                "id": id,
                "title": r.get::<String, _>("title"),
                "media_type": mtype,
                "artist": r.get::<Option<String>, _>("artist"),
                "page_count": r.get::<Option<i64>, _>("page_count"),
                "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                "deep_link": he_media_deep_link(he_pub, id, &mtype),
            })
        })
        .collect();
    Ok(Json(json!({ "items": items })))
}
