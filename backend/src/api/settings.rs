use crate::{
    auth::AuthUser,
    config::{load_runtime_settings, save_runtime_settings, UpdateSettingsPayload},
    error::AppError,
    state::AppState,
};
use axum::{
    body::Bytes,
    extract::{Path, Query, State},
    http::HeaderMap,
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse,
    },
    Json,
};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::Sha256;
use sqlx::Row;
use std::{convert::Infallible, time::Duration};
use tokio_stream::{wrappers::BroadcastStream, StreamExt};

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Deserialize)]
pub struct TriggerSyncPayload {
    #[serde(default = "default_tier")]
    pub tier: String,
}

fn default_tier() -> String {
    "tier1".to_string()
}

#[derive(Debug, Deserialize)]
pub struct TriggerSyncQuery {
    #[serde(default)]
    pub wait: bool,
}

pub async fn get_settings(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    Ok(Json(cfg.to_public(&state.config)))
}

pub async fn update_settings(
    _user: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<UpdateSettingsPayload>,
) -> Result<impl IntoResponse, AppError> {
    let updated = save_runtime_settings(&state.pool, &state.config, payload).await?;
    Ok(Json(updated.to_public(&state.config)))
}

pub async fn test_source(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(source): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    match source.as_str() {
        "he_manager" => {
            let res = state.he.test_connection(&cfg).await?;
            Ok(Json(res))
        }
        "mangafinder" => {
            let res = state.mf.test_connection(&cfg).await?;
            Ok(Json(res))
        }
        "docker" => {
            let res = crate::api::stacks::test_docker_connection().await?;
            Ok(Json(res))
        }
        _ => Err(AppError::BadRequest(format!("unknown source: {source}"))),
    }
}

pub async fn get_sync_status(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let rows = sqlx::query(
        "SELECT source, status, last_tier1_at, last_tier2_at, last_tier3_at, last_success_at, last_error, he_max_media_id, mf_last_event_id, mf_last_op_id
         FROM sync_state ORDER BY source ASC",
    )
    .fetch_all(&state.pool)
    .await?;

    let sources: Vec<Value> = rows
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
                "he_max_media_id": r.get::<i64, _>("he_max_media_id"),
                "mf_last_event_id": r.get::<i64, _>("mf_last_event_id"),
                "mf_last_op_id": r.get::<i64, _>("mf_last_op_id"),
            })
        })
        .collect();

    let he_counts: (i64, i64) = (
        sqlx::query_scalar("SELECT COUNT(*) FROM he_media WHERE is_deleted = 0")
            .fetch_one(&state.pool)
            .await?,
        sqlx::query_scalar("SELECT COUNT(*) FROM he_creators")
            .fetch_one(&state.pool)
            .await?,
    );
    let mf_counts: (i64, i64, i64) = (
        sqlx::query_scalar("SELECT COUNT(*) FROM mf_authors")
            .fetch_one(&state.pool)
            .await?,
        sqlx::query_scalar("SELECT COUNT(*) FROM mf_work_groups")
            .fetch_one(&state.pool)
            .await?,
        sqlx::query_scalar("SELECT COUNT(*) FROM mf_works")
            .fetch_one(&state.pool)
            .await?,
    );

    Ok(Json(json!({
        "sources": sources,
        "counts": {
            "he_media": he_counts.0,
            "he_creators": he_counts.1,
            "mf_authors": mf_counts.0,
            "mf_work_groups": mf_counts.1,
            "mf_works": mf_counts.2,
        },
        "writes": {
            "he_manager_enabled": cfg.he_manager_writes_enabled,
            "mangafinder_enabled": cfg.mangafinder_writes_enabled,
            "docker_enabled": cfg.docker_writes_enabled,
        },
    })))
}

pub async fn trigger_sync(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(query): Query<TriggerSyncQuery>,
    Json(payload): Json<TriggerSyncPayload>,
) -> Result<impl IntoResponse, AppError> {
    let tier = payload.tier.clone();
    if !matches!(tier.as_str(), "tier1" | "tier2" | "tier3" | "all") {
        return Err(AppError::BadRequest(format!("invalid sync tier: {tier}")));
    }

    if query.wait {
        state
            .sync
            .trigger_tier(&tier)
            .await
            .map_err(AppError::BadRequest)?;
        Ok(Json(json!({ "ok": true, "tier": tier, "waited": true })))
    } else {
        let coord = state.sync.clone();
        let t = tier.clone();
        tokio::spawn(async move {
            let _ = coord.trigger_tier(&t).await;
        });
        Ok(Json(json!({ "ok": true, "tier": tier, "started": true })))
    }
}

pub async fn mangafinder_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    if cfg.webhook_secret.is_empty() {
        return Err(AppError::Forbidden(
            "webhook secret is not configured".to_string(),
        ));
    }

    let sig_hdr = headers
        .get("x-mangafinder-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::Unauthorized("missing X-MangaFinder-Signature".to_string()))?;

    let hex_sig = sig_hdr
        .strip_prefix("sha256=")
        .unwrap_or(sig_hdr)
        .trim()
        .to_string();
    let sig_bytes = hex::decode(&hex_sig)
        .map_err(|_| AppError::Unauthorized("invalid signature hex".to_string()))?;

    // Support raw body HMAC or "{timestamp}.{body}" HMAC
    let mut verified = false;
    if let Ok(mut mac) = HmacSha256::new_from_slice(cfg.webhook_secret.as_bytes()) {
        mac.update(&body);
        if mac.verify_slice(&sig_bytes).is_ok() {
            verified = true;
        }
    }
    if !verified {
        if let Some(ts) = headers
            .get("x-mangafinder-timestamp")
            .and_then(|v| v.to_str().ok())
        {
            if let Ok(mut mac) = HmacSha256::new_from_slice(cfg.webhook_secret.as_bytes()) {
                mac.update(ts.as_bytes());
                mac.update(b".");
                mac.update(&body);
                if mac.verify_slice(&sig_bytes).is_ok() {
                    verified = true;
                }
            }
        }
    }

    if !verified {
        return Err(AppError::Unauthorized("invalid webhook signature".to_string()));
    }

    let coord = state.sync.clone();
    tokio::spawn(async move {
        coord.run_tier1().await;
    });

    Ok(Json(json!({ "ok": true })))
}

pub async fn events_stream(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let rx = state.sync.events_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|res| match res {
        Ok(ev) => {
            let data = serde_json::to_string(&ev).unwrap_or_else(|_| "{}".to_string());
            Some(Ok(Event::default().event(ev.event_type).data(data)))
        }
        Err(_) => None,
    });

    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(20))
            .text("ping"),
    )
}
