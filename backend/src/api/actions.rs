use crate::{
    auth::AuthUser,
    config::load_runtime_settings,
    error::AppError,
    state::AppState,
    sync::{post_sync_pipeline, upsert_he_media},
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
pub struct DiscoveryStatePayload {
    pub state: String,
}

#[derive(Debug, Deserialize)]
pub struct SignalReviewPayload {
    pub decision: String,
}

#[derive(Debug, Deserialize)]
pub struct AuditQuery {
    #[serde(default = "default_audit_limit")]
    pub limit: usize,
}
fn default_audit_limit() -> usize {
    100
}

#[derive(Debug, Deserialize)]
pub struct AddTagPayload {
    pub name: String,
    #[serde(default = "default_namespace")]
    pub namespace: String,
}
fn default_namespace() -> String {
    "general".to_string()
}

#[derive(Debug, Deserialize)]
pub struct WorkDownloadPayload {
    pub provider: String,
    pub chapter_id: Option<String>,
    #[serde(default)]
    pub confirm_library_risk: bool,
}

#[derive(Debug, Deserialize)]
pub struct BulkDiscoveryPayload {
    pub state: String,
    pub author_id: Option<i64>,
    pub ids: Option<Vec<i64>>,
}

pub(crate) async fn record_audit(
    state: &AppState,
    actor: &str,
    target_source: &str,
    action: &str,
    target_id: &str,
    payload: &Value,
    status: &str,
    error_message: Option<&str>,
) {
    let now = Utc::now().to_rfc3339();
    let _ = sqlx::query(
        "INSERT INTO audit_logs (actor_username, target_source, action, target_id, payload_json, status, error_message, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )
    .bind(actor)
    .bind(target_source)
    .bind(action)
    .bind(target_id)
    .bind(payload.to_string())
    .bind(status)
    .bind(error_message)
    .bind(now)
    .execute(&state.pool)
    .await;
}

pub async fn patch_he_media(
    user: AuthUser,
    State(state): State<AppState>,
    Path(media_id): Path<i64>,
    Json(payload): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let target = media_id.to_string();
    match state.he.patch_media(&cfg, media_id, payload.clone()).await {
        Ok(updated) => {
            let now = Utc::now().to_rfc3339();
            upsert_he_media(&state.pool, &updated, &now).await?;
            record_audit(&state, &user.username, "he_manager", "patch_media", &target, &payload, "ok", None).await;
            Ok(Json(json!({ "ok": true, "media": updated })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "he_manager", "patch_media", &target, &payload, st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}

pub async fn patch_mf_discovery(
    user: AuthUser,
    State(state): State<AppState>,
    Path(event_id): Path<i64>,
    Json(payload): Json<DiscoveryStatePayload>,
) -> Result<impl IntoResponse, AppError> {
    if !matches!(
        payload.state.as_str(),
        "unread" | "read" | "interested" | "ignored"
    ) {
        return Err(AppError::BadRequest("invalid discovery state".to_string()));
    }
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let target = event_id.to_string();
    let payload_val = json!({ "state": payload.state });
    match state
        .mf
        .patch_discovery_state(&cfg, event_id, &payload.state)
        .await
    {
        Ok(_) => {
            let now = Utc::now().to_rfc3339();
            let read_at = if payload.state == "unread" { None } else { Some(now) };
            sqlx::query("UPDATE mf_discovery_events SET state = ?1, read_at = ?2 WHERE id = ?3")
                .bind(&payload.state)
                .bind(read_at)
                .bind(event_id)
                .execute(&state.pool)
                .await?;
            post_sync_pipeline(&state.pool).await?;
            record_audit(&state, &user.username, "mangafinder", "patch_discovery_state", &target, &payload_val, "ok", None).await;
            Ok(Json(json!({ "ok": true })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "mangafinder", "patch_discovery_state", &target, &payload_val, st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}

pub async fn refresh_mf_author(
    user: AuthUser,
    State(state): State<AppState>,
    Path(author_id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let target = author_id.to_string();
    match state.mf.refresh_author(&cfg, author_id).await {
        Ok(job) => {
            record_audit(&state, &user.username, "mangafinder", "refresh_author", &target, &json!({}), "ok", None).await;
            Ok(Json(json!({ "ok": true, "job": job })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "mangafinder", "refresh_author", &target, &json!({}), st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}

pub async fn review_mf_signal(
    user: AuthUser,
    State(state): State<AppState>,
    Path(signal_id): Path<i64>,
    Json(payload): Json<SignalReviewPayload>,
) -> Result<impl IntoResponse, AppError> {
    if !matches!(payload.decision.as_str(), "confirm" | "reject") {
        return Err(AppError::BadRequest("invalid review decision".to_string()));
    }
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let target = signal_id.to_string();
    let payload_val = json!({ "decision": payload.decision });
    match state
        .mf
        .review_signal(&cfg, signal_id, &payload.decision)
        .await
    {
        Ok(resp) => {
            let new_status = if payload.decision == "confirm" {
                "confirmed"
            } else {
                "rejected"
            };
            sqlx::query("UPDATE mf_social_signals SET status = ?1, is_read = 1 WHERE id = ?2")
                .bind(new_status)
                .bind(signal_id)
                .execute(&state.pool)
                .await?;
            post_sync_pipeline(&state.pool).await?;
            record_audit(&state, &user.username, "mangafinder", "review_signal", &target, &payload_val, "ok", None).await;
            Ok(Json(json!({ "ok": true, "signal": resp })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "mangafinder", "review_signal", &target, &payload_val, st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}

pub async fn mark_mf_signal_read(
    user: AuthUser,
    State(state): State<AppState>,
    Path(signal_id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let target = signal_id.to_string();
    match state.mf.mark_signal_read(&cfg, signal_id).await {
        Ok(_) => {
            sqlx::query("UPDATE mf_social_signals SET is_read = 1 WHERE id = ?1")
                .bind(signal_id)
                .execute(&state.pool)
                .await?;
            sqlx::query("UPDATE feed_items SET is_read = 1 WHERE id = ?1")
                .bind(format!("mf_sig:{signal_id}"))
                .execute(&state.pool)
                .await?;
            record_audit(&state, &user.username, "mangafinder", "mark_signal_read", &target, &json!({}), "ok", None).await;
            Ok(Json(json!({ "ok": true })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "mangafinder", "mark_signal_read", &target, &json!({}), st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}

pub async fn mark_mf_activity_read(
    user: AuthUser,
    State(state): State<AppState>,
    Path(activity_id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let target = activity_id.to_string();
    match state.mf.mark_activity_read(&cfg, activity_id).await {
        Ok(_) => {
            sqlx::query("UPDATE mf_social_activities SET is_read = 1 WHERE id = ?1")
                .bind(activity_id)
                .execute(&state.pool)
                .await?;
            sqlx::query("UPDATE feed_items SET is_read = 1 WHERE id = ?1")
                .bind(format!("mf_act:{activity_id}"))
                .execute(&state.pool)
                .await?;
            record_audit(&state, &user.username, "mangafinder", "mark_activity_read", &target, &json!({}), "ok", None).await;
            Ok(Json(json!({ "ok": true })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "mangafinder", "mark_activity_read", &target, &json!({}), st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}

pub async fn list_audit_logs(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(params): Query<AuditQuery>,
) -> Result<impl IntoResponse, AppError> {
    let rows = sqlx::query(
        "SELECT id, actor_username, target_source, action, target_id, payload_json, status, error_message, created_at
         FROM audit_logs
         ORDER BY id DESC
         LIMIT ?1",
    )
    .bind(params.limit.clamp(1, 200) as i64)
    .fetch_all(&state.pool)
    .await?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<i64, _>("id"),
                "actor_username": r.get::<String, _>("actor_username"),
                "target_source": r.get::<String, _>("target_source"),
                "action": r.get::<String, _>("action"),
                "target_id": r.get::<String, _>("target_id"),
                "payload": serde_json::from_str::<Value>(r.get::<String, _>("payload_json").as_str()).unwrap_or_else(|_| json!({})),
                "status": r.get::<String, _>("status"),
                "error_message": r.get::<Option<String>, _>("error_message"),
                "created_at": r.get::<String, _>("created_at"),
            })
        })
        .collect();
    Ok(Json(json!({ "logs": items })))
}

pub async fn add_he_media_tag(
    user: AuthUser,
    State(state): State<AppState>,
    Path(media_id): Path<i64>,
    Json(payload): Json<AddTagPayload>,
) -> Result<impl IntoResponse, AppError> {
    let name = payload.name.trim();
    if name.is_empty() {
        return Err(AppError::BadRequest("tag name cannot be empty".to_string()));
    }
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let target = media_id.to_string();
    let payload_val = json!({ "name": name, "namespace": payload.namespace });
    match state
        .he
        .add_tag(&cfg, media_id, name, &payload.namespace)
        .await
    {
        Ok(res) => {
            if let Ok(updated) = state.he.get_media_readonly(&cfg, media_id).await {
                let now = Utc::now().to_rfc3339();
                let _ = upsert_he_media(&state.pool, &updated, &now).await;
            }
            record_audit(&state, &user.username, "he_manager", "add_tag", &target, &payload_val, "ok", None).await;
            Ok(Json(json!({ "ok": true, "result": res })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "he_manager", "add_tag", &target, &payload_val, st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}

pub async fn remove_he_media_tag(
    user: AuthUser,
    State(state): State<AppState>,
    Path((media_id, tag_id)): Path<(i64, i64)>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let target = format!("{media_id}:{tag_id}");
    match state.he.remove_tag(&cfg, media_id, tag_id).await {
        Ok(res) => {
            if let Ok(updated) = state.he.get_media_readonly(&cfg, media_id).await {
                let now = Utc::now().to_rfc3339();
                let _ = upsert_he_media(&state.pool, &updated, &now).await;
            }
            record_audit(&state, &user.username, "he_manager", "remove_tag", &target, &json!({}), "ok", None).await;
            Ok(Json(json!({ "ok": true, "result": res })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "he_manager", "remove_tag", &target, &json!({}), st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}

pub async fn scan_he_folders(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    match state.he.scan_all_folders(&cfg).await {
        Ok(res) => {
            record_audit(&state, &user.username, "he_manager", "scan_all_folders", "all", &json!({}), "ok", None).await;
            Ok(Json(json!({ "ok": true, "result": res })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "he_manager", "scan_all_folders", "all", &json!({}), st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}

pub async fn trigger_he_auto_sync(
    user: AuthUser,
    State(state): State<AppState>,
    Path((source_type, source_id)): Path<(String, i64)>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let target = format!("{source_type}:{source_id}");
    match state
        .he
        .trigger_auto_sync(&cfg, &source_type, source_id)
        .await
    {
        Ok(res) => {
            record_audit(&state, &user.username, "he_manager", "trigger_auto_sync", &target, &json!({}), "ok", None).await;
            Ok(Json(json!({ "ok": true, "result": res })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "he_manager", "trigger_auto_sync", &target, &json!({}), st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}

pub async fn start_mf_work_download(
    user: AuthUser,
    State(state): State<AppState>,
    Path(work_id): Path<i64>,
    Json(payload): Json<WorkDownloadPayload>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let target = work_id.to_string();
    let chapter_id = match payload.chapter_id.filter(|s| !s.trim().is_empty()) {
        Some(cid) => cid,
        None => {
            let chapters = state
                .mf
                .list_work_chapters(&cfg.mangafinder_url, work_id, &payload.provider)
                .await?;
            chapters
                .into_iter()
                .next()
                .map(|c| c.external_id)
                .ok_or_else(|| AppError::BadRequest("no downloadable chapter found".to_string()))?
        }
    };
    let payload_val = json!({
        "provider": payload.provider,
        "chapter_id": chapter_id,
        "confirm_library_risk": payload.confirm_library_risk,
    });
    match state
        .mf
        .start_work_download(
            &cfg,
            work_id,
            &payload.provider,
            &chapter_id,
            payload.confirm_library_risk,
        )
        .await
    {
        Ok(job) => {
            record_audit(&state, &user.username, "mangafinder", "start_work_download", &target, &payload_val, "ok", None).await;
            Ok(Json(json!({ "ok": true, "job": job })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "mangafinder", "start_work_download", &target, &payload_val, st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}

pub async fn bulk_mf_discovery(
    user: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<BulkDiscoveryPayload>,
) -> Result<impl IntoResponse, AppError> {
    if !matches!(payload.state.as_str(), "read" | "ignored") {
        return Err(AppError::BadRequest(
            "bulk state must be read or ignored".to_string(),
        ));
    }
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let payload_val = json!({
        "state": payload.state,
        "author_id": payload.author_id,
        "ids": payload.ids,
    });
    match state
        .mf
        .bulk_discovery_state(&cfg, &payload.state, payload.author_id, payload.ids.clone())
        .await
    {
        Ok(res) => {
            let now = Utc::now().to_rfc3339();
            if let Some(aid) = payload.author_id {
                let _ = sqlx::query(
                    "UPDATE mf_discovery_events SET state = ?1, read_at = ?2 WHERE author_id = ?3 AND state = 'unread'",
                )
                .bind(&payload.state)
                .bind(&now)
                .bind(aid)
                .execute(&state.pool)
                .await;
            } else if payload.ids.is_none() {
                let _ = sqlx::query(
                    "UPDATE mf_discovery_events SET state = ?1, read_at = ?2 WHERE state = 'unread'",
                )
                .bind(&payload.state)
                .bind(&now)
                .execute(&state.pool)
                .await;
            }
            let _ = post_sync_pipeline(&state.pool).await;
            record_audit(&state, &user.username, "mangafinder", "bulk_discovery_state", "bulk", &payload_val, "ok", None).await;
            Ok(Json(json!({ "ok": true, "result": res })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "mangafinder", "bulk_discovery_state", "bulk", &payload_val, st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}

pub async fn patch_mf_author(
    user: AuthUser,
    State(state): State<AppState>,
    Path(author_id): Path<i64>,
    Json(payload): Json<Value>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let target = author_id.to_string();
    match state.mf.patch_author(&cfg, author_id, payload.clone()).await {
        Ok(updated) => {
            if let Some(aliases) = updated.get("aliases") {
                let _ = sqlx::query("UPDATE mf_authors SET aliases_json = ?1 WHERE id = ?2")
                    .bind(aliases.to_string())
                    .bind(author_id)
                    .execute(&state.pool)
                    .await;
            }
            if let Some(circles) = updated.get("circle_names") {
                let _ = sqlx::query("UPDATE mf_authors SET circle_names_json = ?1 WHERE id = ?2")
                    .bind(circles.to_string())
                    .bind(author_id)
                    .execute(&state.pool)
                    .await;
            }
            if let Some(note) = updated.get("identity_note").and_then(|v| v.as_str()) {
                let _ = sqlx::query("UPDATE mf_authors SET identity_note = ?1 WHERE id = ?2")
                    .bind(note)
                    .bind(author_id)
                    .execute(&state.pool)
                    .await;
            }
            let _ = post_sync_pipeline(&state.pool).await;
            record_audit(&state, &user.username, "mangafinder", "patch_author", &target, &payload, "ok", None).await;
            Ok(Json(json!({ "ok": true, "author": updated })))
        }
        Err(err) => {
            let st = if matches!(err, AppError::Forbidden(_)) { "rejected" } else { "error" };
            record_audit(&state, &user.username, "mangafinder", "patch_author", &target, &payload, st, Some(&err.to_string())).await;
            Err(err)
        }
    }
}
