use crate::{
    adapters::mangafinder::MangaFinderAdapter,
    auth::{sha256_hex, AuthUser},
    config::load_runtime_settings,
    error::AppError,
    state::AppState,
};
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::Response,
};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Deserialize)]
pub struct MfMediaProxyQuery {
    pub path: String,
}

async fn read_disk_cache(
    cache_dir: &PathBuf,
    key: &str,
) -> Option<(Vec<u8>, String)> {
    let data_path = cache_dir.join(format!("{key}.bin"));
    let ct_path = cache_dir.join(format!("{key}.ct"));
    let bytes = tokio::fs::read(&data_path).await.ok()?;
    let ct = tokio::fs::read_to_string(&ct_path)
        .await
        .unwrap_or_else(|_| "image/jpeg".to_string());
    Some((bytes, ct))
}

async fn write_disk_cache(cache_dir: &PathBuf, key: &str, bytes: &[u8], ct: &str) {
    if tokio::fs::create_dir_all(cache_dir).await.is_ok() {
        let _ = tokio::fs::write(cache_dir.join(format!("{key}.bin")), bytes).await;
        let _ = tokio::fs::write(cache_dir.join(format!("{key}.ct")), ct).await;
    }
}

fn image_response(bytes: Vec<u8>, content_type: &str) -> Result<Response, AppError> {
    let mut resp = Response::new(Body::from(bytes));
    *resp.status_mut() = StatusCode::OK;
    if let Ok(hv) = HeaderValue::from_str(content_type) {
        resp.headers_mut().insert(header::CONTENT_TYPE, hv);
    }
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, max-age=86400"),
    );
    Ok(resp)
}

pub async fn proxy_he_thumb(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(cover_path): Path<String>,
) -> Result<Response, AppError> {
    let clean = cover_path.trim_start_matches('/');
    if clean.is_empty() || clean.contains("..") {
        return Err(AppError::BadRequest("invalid cover path".to_string()));
    }
    let cache_dir = state.config.cache_dir().join("he");
    let key = sha256_hex(clean);
    if let Some((bytes, ct)) = read_disk_cache(&cache_dir, &key).await {
        return image_response(bytes, &ct);
    }

    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let (bytes, ct) = state.he.fetch_thumbnail(&cfg, clean).await?;
    write_disk_cache(&cache_dir, &key, &bytes, &ct).await;
    image_response(bytes.to_vec(), &ct)
}

pub async fn proxy_mf_media(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(params): Query<MfMediaProxyQuery>,
) -> Result<Response, AppError> {
    let path_only = params.path.split('?').next().unwrap_or("");
    if !MangaFinderAdapter::is_allowed_media_path(path_only) {
        return Err(AppError::BadRequest(
            "disallowed mangafinder media path".to_string(),
        ));
    }

    let cache_dir = state.config.cache_dir().join("mf");
    let key = sha256_hex(&params.path);
    if let Some((bytes, ct)) = read_disk_cache(&cache_dir, &key).await {
        return image_response(bytes, &ct);
    }

    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let (bytes, ct) = state
        .mf
        .fetch_media(&cfg.mangafinder_url, &params.path)
        .await?;
    write_disk_cache(&cache_dir, &key, &bytes, &ct).await;
    image_response(bytes.to_vec(), &ct)
}
