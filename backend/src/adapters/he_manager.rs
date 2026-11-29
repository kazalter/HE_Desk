use crate::{adapters::de_null_default, config::RuntimeSettings, error::AppError};
use axum::body::Bytes;
use chrono::{DateTime, Duration, Utc};
use reqwest::{Client, Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Mutex;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HeTagDto {
    #[serde(default, deserialize_with = "de_null_default")]
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub namespace: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub count: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HeMediaDto {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub title: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub relative_path: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub media_type: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub extension: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub file_size: i64,
    #[serde(default)]
    pub cover_path: Option<String>,
    #[serde(default)]
    pub duration: Option<i64>,
    #[serde(default)]
    pub width: Option<i64>,
    #[serde(default)]
    pub height: Option<i64>,
    #[serde(default)]
    pub page_count: Option<i64>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub rating: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub favorite: bool,
    #[serde(default, deserialize_with = "de_null_default")]
    pub view_status: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub progress: i64,
    #[serde(default)]
    pub last_opened_at: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub source_site: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub is_missing: bool,
    #[serde(default)]
    pub missing_since: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub normalized_title: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub duplicate_status: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub created_at: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub tags: Vec<HeTagDto>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HeCreatorDto {
    #[serde(default, deserialize_with = "de_null_default")]
    pub kind: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub key: String,
    #[serde(default)]
    pub screen_name: Option<String>,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub media_count: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub posts_known: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub posts_pending: i64,
    #[serde(default)]
    pub cover_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HeAutoSyncLogDto {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub source_type: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub source_id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub action: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub status: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub synced_count: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub downloaded_count: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub failed_count: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub message: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub started_at: String,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub duration_seconds: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct LoginResp {
    access_token: String,
    #[serde(default)]
    user: Value,
}

#[derive(Default)]
struct TokenCache {
    url: String,
    username: String,
    token: Option<String>,
    last_failed_at: Option<DateTime<Utc>>,
    last_error: Option<String>,
}

pub struct HeManagerAdapter {
    client: Client,
    cache: Mutex<TokenCache>,
}

impl HeManagerAdapter {
    pub fn new() -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .expect("reqwest client");
        Self {
            client,
            cache: Mutex::new(TokenCache::default()),
        }
    }

    pub fn is_configured(cfg: &RuntimeSettings) -> bool {
        !cfg.he_manager_url.is_empty()
            && !cfg.he_manager_username.is_empty()
            && !cfg.he_manager_password.is_empty()
    }

    async fn parse_json<T: for<'de> Deserialize<'de>>(
        resp: reqwest::Response,
        label: &str,
    ) -> Result<T, AppError> {
        let text = resp
            .text()
            .await
            .map_err(|e| AppError::Upstream(format!("read {label} body failed: {e}")))?;
        serde_json::from_str::<T>(&text).map_err(|e| {
            let preview: String = text.chars().take(240).collect();
            AppError::Upstream(format!("parse {label} failed: {e}; sample={preview}"))
        })
    }

    pub async fn health(&self, base_url: &str) -> Result<Value, AppError> {
        let url = format!("{}/healthz", base_url.trim_end_matches('/'));
        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| AppError::Upstream(format!("he-manager unreachable: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Upstream(format!(
                "he-manager healthz returned {}",
                resp.status()
            )));
        }
        Self::parse_json(resp, "/healthz").await
    }

    pub async fn test_connection(&self, cfg: &RuntimeSettings) -> Result<Value, AppError> {
        let health = self.health(&cfg.he_manager_url).await?;
        if !Self::is_configured(cfg) {
            return Ok(serde_json::json!({
                "ok": false,
                "health": health,
                "authenticated": false,
                "message": "healthz reachable, credentials not configured",
            }));
        }
        let login = self.login_fresh(cfg).await?;
        Ok(serde_json::json!({
            "ok": true,
            "health": health,
            "authenticated": true,
            "user": login,
        }))
    }

    async fn login_fresh(&self, cfg: &RuntimeSettings) -> Result<Value, AppError> {
        let mut guard = self.cache.lock().await;
        if let Some(failed_at) = guard.last_failed_at {
            if guard.url == cfg.he_manager_url
                && guard.username == cfg.he_manager_username
                && Utc::now() - failed_at < Duration::seconds(60)
            {
                return Err(AppError::Upstream(
                    guard
                        .last_error
                        .clone()
                        .unwrap_or_else(|| "he-manager login cooldown active".to_string()),
                ));
            }
        }
        let login_url = format!("{}/auth/login", cfg.he_manager_url);
        let res = self
            .client
            .post(&login_url)
            .json(&serde_json::json!({
                "username": cfg.he_manager_username,
                "password": cfg.he_manager_password,
            }))
            .send()
            .await
            .map_err(|e| AppError::Upstream(format!("he-manager login failed: {e}")))?;

        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            let msg = format!("he-manager login rejected ({status}): {text}");
            guard.url = cfg.he_manager_url.clone();
            guard.username = cfg.he_manager_username.clone();
            guard.token = None;
            guard.last_failed_at = Some(Utc::now());
            guard.last_error = Some(msg.clone());
            return Err(AppError::Upstream(msg));
        }

        let parsed: LoginResp = Self::parse_json(res, "/auth/login").await?;

        guard.url = cfg.he_manager_url.clone();
        guard.username = cfg.he_manager_username.clone();
        guard.token = Some(parsed.access_token);
        guard.last_failed_at = None;
        guard.last_error = None;
        Ok(parsed.user)
    }

    async fn ensure_token(
        &self,
        cfg: &RuntimeSettings,
        force_refresh: bool,
    ) -> Result<String, AppError> {
        if !Self::is_configured(cfg) {
            return Err(AppError::BadRequest(
                "HE Manager credentials are not configured".to_string(),
            ));
        }
        {
            let guard = self.cache.lock().await;
            if !force_refresh
                && guard.url == cfg.he_manager_url
                && guard.username == cfg.he_manager_username
            {
                if let Some(tok) = &guard.token {
                    return Ok(tok.clone());
                }
            }
            if let Some(failed_at) = guard.last_failed_at {
                if guard.url == cfg.he_manager_url
                    && guard.username == cfg.he_manager_username
                    && Utc::now() - failed_at < Duration::seconds(60)
                {
                    return Err(AppError::Upstream(
                        guard
                            .last_error
                            .clone()
                            .unwrap_or_else(|| "he-manager login cooldown active".to_string()),
                    ));
                }
            }
        }
        let _ = self.login_fresh(cfg).await?;
        let guard = self.cache.lock().await;
        guard
            .token
            .clone()
            .ok_or_else(|| AppError::Internal("token cache unexpectedly empty".to_string()))
    }

    async fn authed_request(
        &self,
        cfg: &RuntimeSettings,
        method: Method,
        path_and_query: &str,
        body: Option<Value>,
    ) -> Result<reqwest::Response, AppError> {
        self.authed_request_with_timeout(cfg, method, path_and_query, body, None)
            .await
    }

    async fn authed_request_with_timeout(
        &self,
        cfg: &RuntimeSettings,
        method: Method,
        path_and_query: &str,
        body: Option<Value>,
        timeout_secs: Option<u64>,
    ) -> Result<reqwest::Response, AppError> {
        let url = format!("{}{}", cfg.he_manager_url, path_and_query);
        for attempt in 0..2 {
            let token = self.ensure_token(cfg, attempt > 0).await?;
            let mut req = self.client.request(method.clone(), &url).bearer_auth(token);
            if let Some(secs) = timeout_secs {
                req = req.timeout(std::time::Duration::from_secs(secs));
            }
            if let Some(b) = &body {
                req = req.json(b);
            }
            let resp = req
                .send()
                .await
                .map_err(|e| AppError::Upstream(format!("he-manager request error: {e}")))?;

            if resp.status() == StatusCode::UNAUTHORIZED && attempt == 0 {
                let mut guard = self.cache.lock().await;
                guard.token = None;
                continue;
            }
            return Ok(resp);
        }
        Err(AppError::Upstream(
            "he-manager authentication retry exhausted".to_string(),
        ))
    }

    pub async fn list_media(
        &self,
        cfg: &RuntimeSettings,
        sort: &str,
        limit: usize,
        offset: usize,
        include_hidden_duplicates: bool,
    ) -> Result<(Vec<HeMediaDto>, Option<i64>), AppError> {
        let path = format!(
            "/media?sort={}&limit={}&offset={}&include_hidden_duplicates={}",
            urlencoding::encode(sort),
            limit.min(200),
            offset,
            include_hidden_duplicates
        );
        let resp = self.authed_request(cfg, Method::GET, &path, None).await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(AppError::Upstream(format!(
                "GET /media failed ({status}): {text}"
            )));
        }
        let total = resp
            .headers()
            .get("x-total-count")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<i64>().ok());
        let items: Vec<HeMediaDto> = Self::parse_json(resp, "/media").await?;
        Ok((items, total))
    }

    /// Read-only single item fetch using `/mobile/media/{id}` (NEVER calls mutating `GET /media/{id}`).
    pub async fn get_media_readonly(
        &self,
        cfg: &RuntimeSettings,
        media_id: i64,
    ) -> Result<HeMediaDto, AppError> {
        let path = format!("/mobile/media/{media_id}");
        let resp = self.authed_request(cfg, Method::GET, &path, None).await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(AppError::Upstream(format!(
                "GET /mobile/media/{media_id} failed ({status}): {text}"
            )));
        }
        Self::parse_json(resp, &path).await
    }

    pub async fn list_creators(&self, cfg: &RuntimeSettings) -> Result<Vec<HeCreatorDto>, AppError> {
        let resp = self
            .authed_request(cfg, Method::GET, "/creators", None)
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(AppError::Upstream(format!(
                "GET /creators failed ({status}): {text}"
            )));
        }
        Self::parse_json(resp, "/creators").await
    }

    pub async fn stats_overview(&self, cfg: &RuntimeSettings) -> Result<Value, AppError> {
        let resp = self
            .authed_request(cfg, Method::GET, "/stats/overview", None)
            .await?;
        if !resp.status().is_success() {
            return Err(AppError::Upstream(format!(
                "GET /stats/overview failed ({})",
                resp.status()
            )));
        }
        Self::parse_json(resp, "/stats/overview").await
    }

    pub async fn dedup_summary(&self, cfg: &RuntimeSettings) -> Result<Option<Value>, AppError> {
        let resp = self
            .authed_request(cfg, Method::GET, "/dedup/summary", None)
            .await?;
        if resp.status() == StatusCode::FORBIDDEN {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(AppError::Upstream(format!(
                "GET /dedup/summary failed ({})",
                resp.status()
            )));
        }
        Ok(Some(Self::parse_json(resp, "/dedup/summary").await?))
    }

    pub async fn list_dedup_candidates(
        &self,
        cfg: &RuntimeSettings,
        limit: usize,
    ) -> Result<Option<Value>, AppError> {
        let path = format!("/dedup/candidates-page?limit={}&offset=0", limit.min(100));
        let resp = self.authed_request(cfg, Method::GET, &path, None).await?;
        if resp.status() == StatusCode::FORBIDDEN {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(AppError::Upstream(format!(
                "GET {path} failed ({})",
                resp.status()
            )));
        }
        Ok(Some(Self::parse_json(resp, &path).await?))
    }

    pub async fn list_folders(&self, cfg: &RuntimeSettings) -> Result<Option<Value>, AppError> {
        let resp = self
            .authed_request(cfg, Method::GET, "/folders", None)
            .await?;
        if resp.status() == StatusCode::FORBIDDEN {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(AppError::Upstream(format!(
                "GET /folders failed ({})",
                resp.status()
            )));
        }
        Ok(Some(Self::parse_json(resp, "/folders").await?))
    }

    pub async fn auto_sync_status(&self, cfg: &RuntimeSettings) -> Result<Option<Value>, AppError> {
        let resp = self
            .authed_request(cfg, Method::GET, "/auto-sync/status", None)
            .await?;
        if resp.status() == StatusCode::FORBIDDEN {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(AppError::Upstream(format!(
                "GET /auto-sync/status failed ({})",
                resp.status()
            )));
        }
        Ok(Some(Self::parse_json(resp, "/auto-sync/status").await?))
    }

    pub async fn auto_sync_logs(
        &self,
        cfg: &RuntimeSettings,
        limit: usize,
    ) -> Result<Option<Vec<HeAutoSyncLogDto>>, AppError> {
        let path = format!("/auto-sync/logs?limit={}&offset=0", limit.min(200));
        let resp = self.authed_request(cfg, Method::GET, &path, None).await?;
        if resp.status() == StatusCode::FORBIDDEN {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(AppError::Upstream(format!(
                "GET /auto-sync/logs failed ({})",
                resp.status()
            )));
        }
        Ok(Some(Self::parse_json(resp, "/auto-sync/logs").await?))
    }

    pub async fn fetch_thumbnail(
        &self,
        cfg: &RuntimeSettings,
        cover_path: &str,
    ) -> Result<(Bytes, String), AppError> {
        let clean = cover_path.trim_start_matches('/');
        if clean.is_empty() || clean.contains("..") {
            return Err(AppError::BadRequest("invalid cover path".to_string()));
        }
        let path = format!("/thumbnails/{clean}");
        let resp = self.authed_request(cfg, Method::GET, &path, None).await?;
        if resp.status() == StatusCode::NOT_FOUND {
            return Err(AppError::NotFound("thumbnail not found".to_string()));
        }
        if !resp.status().is_success() {
            return Err(AppError::Upstream(format!(
                "thumbnail fetch failed ({})",
                resp.status()
            )));
        }
        let content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("image/jpeg")
            .to_string();
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| AppError::Upstream(format!("thumbnail read failed: {e}")))?;
        Ok((bytes, content_type))
    }

    // --- Authorized Write Operations ---

    pub async fn patch_media(
        &self,
        cfg: &RuntimeSettings,
        media_id: i64,
        payload: Value,
    ) -> Result<HeMediaDto, AppError> {
        if !cfg.he_manager_writes_enabled {
            return Err(AppError::Forbidden(
                "HE Manager write operations are disabled in Settings".to_string(),
            ));
        }
        let path = format!("/media/{media_id}");
        let resp = self
            .authed_request(cfg, Method::PATCH, &path, Some(payload))
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(AppError::Upstream(format!(
                "PATCH /media/{media_id} failed ({status}): {text}"
            )));
        }
        Self::parse_json(resp, &path).await
    }

    pub async fn add_tag(
        &self,
        cfg: &RuntimeSettings,
        media_id: i64,
        name: &str,
        namespace: &str,
    ) -> Result<Value, AppError> {
        if !cfg.he_manager_writes_enabled {
            return Err(AppError::Forbidden(
                "HE Manager write operations are disabled in Settings".to_string(),
            ));
        }
        let path = format!("/media/{media_id}/tags");
        let resp = self
            .authed_request(
                cfg,
                Method::POST,
                &path,
                Some(serde_json::json!({ "name": name, "namespace": namespace })),
            )
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(AppError::Upstream(format!(
                "POST {path} failed ({status}): {text}"
            )));
        }
        Self::parse_json(resp, &path).await
    }

    pub async fn remove_tag(
        &self,
        cfg: &RuntimeSettings,
        media_id: i64,
        tag_id: i64,
    ) -> Result<Value, AppError> {
        if !cfg.he_manager_writes_enabled {
            return Err(AppError::Forbidden(
                "HE Manager write operations are disabled in Settings".to_string(),
            ));
        }
        let path = format!("/media/{media_id}/tags/{tag_id}");
        let resp = self
            .authed_request(cfg, Method::DELETE, &path, None)
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(AppError::Upstream(format!(
                "DELETE {path} failed ({status}): {text}"
            )));
        }
        let text = resp.text().await.unwrap_or_default();
        if text.trim().is_empty() {
            return Ok(serde_json::json!({ "ok": true }));
        }
        serde_json::from_str::<Value>(&text)
            .or_else(|_| Ok(serde_json::json!({ "ok": true })))
    }

    pub async fn scan_all_folders(&self, cfg: &RuntimeSettings) -> Result<Value, AppError> {
        if !cfg.he_manager_writes_enabled {
            return Err(AppError::Forbidden(
                "HE Manager write operations are disabled in Settings".to_string(),
            ));
        }
        let resp = self
            .authed_request(cfg, Method::POST, "/folders/scan-all", Some(serde_json::json!({})))
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(AppError::Upstream(format!(
                "POST /folders/scan-all failed ({status}): {text}"
            )));
        }
        Self::parse_json(resp, "/folders/scan-all").await
    }

    pub async fn trigger_auto_sync(
        &self,
        cfg: &RuntimeSettings,
        source_type: &str,
        source_id: i64,
    ) -> Result<Value, AppError> {
        if !cfg.he_manager_writes_enabled {
            return Err(AppError::Forbidden(
                "HE Manager write operations are disabled in Settings".to_string(),
            ));
        }
        let path = format!("/auto-sync/{source_type}/{source_id}/trigger");
        let resp = self
            .authed_request(cfg, Method::POST, &path, Some(serde_json::json!({})))
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(AppError::Upstream(format!(
                "POST {path} failed ({status}): {text}"
            )));
        }
        Self::parse_json(resp, &path).await
    }

    async fn authed_json(
        &self,
        cfg: &RuntimeSettings,
        method: Method,
        path_and_query: &str,
        body: Option<Value>,
        timeout_secs: Option<u64>,
    ) -> Result<Value, AppError> {
        let resp = self
            .authed_request_with_timeout(cfg, method.clone(), path_and_query, body, timeout_secs)
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(AppError::Upstream(format!(
                "{method} {path_and_query} failed ({status}): {text}"
            )));
        }
        Self::parse_json(resp, path_and_query).await
    }

    pub async fn get_ai_recommend_status(&self, cfg: &RuntimeSettings) -> Result<Value, AppError> {
        self.authed_json(cfg, Method::GET, "/ai/recommendations/status", None, None)
            .await
    }

    pub async fn recommend_manga(
        &self,
        cfg: &RuntimeSettings,
        body: Value,
    ) -> Result<Value, AppError> {
        self.authed_json(cfg, Method::POST, "/recommend/manga", Some(body), Some(90))
            .await
    }

    pub async fn get_assistant_status(&self, cfg: &RuntimeSettings) -> Result<Value, AppError> {
        self.authed_json(cfg, Method::GET, "/assistant/status", None, None)
            .await
    }

    pub async fn list_assistant_sessions(
        &self,
        cfg: &RuntimeSettings,
        limit: usize,
    ) -> Result<Value, AppError> {
        let path = format!("/assistant/sessions?limit={}&offset=0", limit.clamp(1, 100));
        self.authed_json(cfg, Method::GET, &path, None, None).await
    }

    pub async fn create_assistant_session(
        &self,
        cfg: &RuntimeSettings,
        title: &str,
    ) -> Result<Value, AppError> {
        let safe_title = if title.trim().is_empty() {
            "新对话"
        } else {
            title.trim()
        };
        self.authed_json(
            cfg,
            Method::POST,
            "/assistant/sessions",
            Some(serde_json::json!({ "title": safe_title })),
            None,
        )
        .await
    }

    pub async fn delete_assistant_session(
        &self,
        cfg: &RuntimeSettings,
        session_id: &str,
    ) -> Result<Value, AppError> {
        let path = format!("/assistant/sessions/{}", urlencoding::encode(session_id));
        self.authed_json(cfg, Method::DELETE, &path, None, None).await
    }

    pub async fn get_assistant_messages(
        &self,
        cfg: &RuntimeSettings,
        session_id: &str,
        limit: usize,
    ) -> Result<Value, AppError> {
        let path = format!(
            "/assistant/sessions/{}/messages?limit={}&offset=0",
            urlencoding::encode(session_id),
            limit.clamp(1, 100)
        );
        self.authed_json(cfg, Method::GET, &path, None, None).await
    }

    pub async fn get_assistant_session_proposals(
        &self,
        cfg: &RuntimeSettings,
        session_id: &str,
        limit: usize,
    ) -> Result<Value, AppError> {
        let path = format!(
            "/assistant/sessions/{}/proposals?limit={}&offset=0",
            urlencoding::encode(session_id),
            limit.clamp(1, 50)
        );
        self.authed_json(cfg, Method::GET, &path, None, None).await
    }

    pub async fn submit_assistant_run(
        &self,
        cfg: &RuntimeSettings,
        session_id: &str,
        input: &str,
        client_request_id: &str,
    ) -> Result<Value, AppError> {
        let path = format!("/assistant/sessions/{}/runs", urlencoding::encode(session_id));
        self.authed_json(
            cfg,
            Method::POST,
            &path,
            Some(serde_json::json!({
                "input": input,
                "client_request_id": client_request_id,
            })),
            Some(60),
        )
        .await
    }

    pub async fn get_assistant_run(
        &self,
        cfg: &RuntimeSettings,
        run_id: &str,
    ) -> Result<Value, AppError> {
        let path = format!("/assistant/runs/{}", urlencoding::encode(run_id));
        self.authed_json(cfg, Method::GET, &path, None, None).await
    }

    pub async fn stop_assistant_run(
        &self,
        cfg: &RuntimeSettings,
        run_id: &str,
    ) -> Result<Value, AppError> {
        let path = format!("/assistant/runs/{}/stop", urlencoding::encode(run_id));
        self.authed_json(cfg, Method::POST, &path, None, None).await
    }

    pub async fn list_assistant_approvals(
        &self,
        cfg: &RuntimeSettings,
        tab: &str,
        limit: usize,
    ) -> Result<Value, AppError> {
        let safe_tab = if tab == "history" { "history" } else { "pending" };
        let path = format!(
            "/assistant/approvals?tab={safe_tab}&limit={}&offset=0",
            limit.clamp(1, 50)
        );
        self.authed_json(cfg, Method::GET, &path, None, None).await
    }

    pub async fn confirm_assistant_proposal(
        &self,
        cfg: &RuntimeSettings,
        proposal_id: &str,
        payload_hash: &str,
    ) -> Result<Value, AppError> {
        if !cfg.he_manager_writes_enabled {
            return Err(AppError::Forbidden(
                "HE Manager write operations are disabled in Settings".to_string(),
            ));
        }
        let path = format!(
            "/assistant/proposals/{}/confirm",
            urlencoding::encode(proposal_id)
        );
        self.authed_json(
            cfg,
            Method::POST,
            &path,
            Some(serde_json::json!({ "payload_hash": payload_hash })),
            Some(60),
        )
        .await
    }

    pub async fn reject_assistant_proposal(
        &self,
        cfg: &RuntimeSettings,
        proposal_id: &str,
    ) -> Result<Value, AppError> {
        if !cfg.he_manager_writes_enabled {
            return Err(AppError::Forbidden(
                "HE Manager write operations are disabled in Settings".to_string(),
            ));
        }
        let path = format!(
            "/assistant/proposals/{}/reject",
            urlencoding::encode(proposal_id)
        );
        self.authed_json(cfg, Method::POST, &path, None, None).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_dto_tolerates_null_normalized_title_and_tag_count() {
        let json = r#"[
            {
                "id": 42,
                "title": "Sample Manga",
                "relative_path": "manga/sample.cbz",
                "media_type": "manga",
                "extension": ".cbz",
                "file_size": 12345,
                "normalized_title": null,
                "created_at": "2026-11-28T10:00:00",
                "tags": [{"id": 1, "name": "tag1", "namespace": "general", "count": null}]
            }
        ]"#;
        let parsed: Vec<HeMediaDto> = serde_json::from_str(json).expect("should parse null fields");
        assert_eq!(parsed[0].normalized_title, "");
        assert_eq!(parsed[0].tags[0].count, 0);
    }
}
