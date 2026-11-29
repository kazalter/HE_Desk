use crate::{
    adapters::{he_manager::HeManagerAdapter, mangafinder::MangaFinderAdapter},
    auth::{extract_token_from_headers, resolve_session, AuthUser, LoginThrottle},
    config::AppConfig,
    error::AppError,
    sync::SyncCoordinator,
};
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use serde::Serialize;
use sqlx::SqlitePool;
use std::{collections::HashMap, sync::Arc};
use tokio::sync::Mutex;

#[derive(Debug, Clone, Serialize)]
pub struct StackJob {
    pub id: String,
    pub stack_name: String,
    pub action: String,
    pub status: String,
    pub output: String,
    pub exit_code: Option<i32>,
    pub started_at: String,
    pub finished_at: Option<String>,
}

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub config: AppConfig,
    pub he: Arc<HeManagerAdapter>,
    pub mf: Arc<MangaFinderAdapter>,
    pub sync: Arc<SyncCoordinator>,
    pub throttle: Arc<LoginThrottle>,
    pub stack_jobs: Arc<Mutex<HashMap<String, StackJob>>>,
    pub cpu_sample: Arc<Mutex<Option<(u64, u64)>>>,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = extract_token_from_headers(&parts.headers)
            .ok_or_else(|| AppError::Unauthorized("authentication required".to_string()))?;
        let user = resolve_session(&state.pool, &token)
            .await?
            .ok_or_else(|| AppError::Unauthorized("invalid or expired session".to_string()))?;
        Ok(user)
    }
}

pub fn he_media_deep_link(public_url: &str, media_id: i64, media_type: &str) -> String {
    let base = public_url.trim_end_matches('/');
    let mtype = match media_type {
        "video" | "manga" | "image" | "audio" => media_type,
        _ => "manga",
    };
    format!("{base}/#/type/{mtype}?media={media_id}")
}

pub fn he_creator_deep_link(public_url: &str, creator_key: &str) -> String {
    let base = public_url.trim_end_matches('/');
    if let Some(sn) = creator_key.strip_prefix("x:") {
        format!("{base}/#/creators/{}", urlencoding::encode(sn))
    } else if let Some(artist) = creator_key.strip_prefix("a:") {
        format!("{base}/#/type/manga?search={}", urlencoding::encode(artist))
    } else {
        format!("{base}/#/creators")
    }
}

pub fn mf_author_deep_link(public_url: &str, author_id: i64) -> String {
    let base = public_url.trim_end_matches('/');
    format!("{base}/?view=works&author={author_id}")
}

pub fn mf_signal_deep_link(public_url: &str, signal_id: i64) -> String {
    let base = public_url.trim_end_matches('/');
    format!("{base}/?radar={signal_id}")
}

pub fn he_proxy_thumb_url(cover_path: Option<&str>) -> Option<String> {
    cover_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|p| format!("/api/v1/proxy/he-manager/thumb/{}", p.trim_start_matches('/')))
}

pub fn mf_proxy_media_url(api_path: Option<&str>) -> Option<String> {
    api_path
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.starts_with("/api/"))
        .map(|p| format!("/api/v1/proxy/mangafinder/media?path={}", urlencoding::encode(p)))
}
