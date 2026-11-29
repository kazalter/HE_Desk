use crate::{adapters::de_null_default, config::RuntimeSettings, error::AppError};
use axum::body::Bytes;
use chrono::{DateTime, Duration, Utc};
use reqwest::{header, Client, Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Mutex;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfAuthorRef {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfAuthorDto {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub name: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub aliases: Vec<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub circle_names: Vec<String>,
    #[serde(default)]
    pub provider_query_names: Value,
    #[serde(default)]
    pub identity_note: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub x_handle: Option<String>,
    #[serde(default)]
    pub x_display_name: Option<String>,
    #[serde(default)]
    pub x_last_synced_at: Option<String>,
    #[serde(default)]
    pub x_sync_error: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub last_checked_at: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub work_count: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfWorkGroupDto {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub tags: Vec<String>,
    #[serde(default)]
    pub first_source_at: Option<String>,
    #[serde(default)]
    pub latest_source_at: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub edition_count: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub providers: Vec<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub authors: Vec<MfAuthorRef>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfBackupCatalog {
    #[serde(default, deserialize_with = "de_null_default")]
    pub authors: Vec<Value>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub work_groups: Vec<MfBackupWorkGroup>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub works: Vec<MfBackupWork>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub series: Vec<MfBackupSeries>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub planned_releases: Vec<Value>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub catalog_events: Vec<Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfBackupWorkGroup {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub tags: Vec<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub member_work_ids: Vec<i64>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfBackupWorkSource {
    #[serde(default, deserialize_with = "de_null_default")]
    pub provider: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub external_id: String,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub source_updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfBackupWork {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub title: String,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub year: Option<i64>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub tags: Vec<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub author_ids: Vec<i64>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub sources: Vec<MfBackupWorkSource>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfBackupSeries {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub title: String,
    #[serde(default)]
    pub members: Value,
    #[serde(default, deserialize_with = "de_null_default")]
    pub missing_volumes: Vec<Value>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfDiscoveryEventDto {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub author_id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub author_name: String,
    #[serde(default)]
    pub group_id: Option<i64>,
    #[serde(default)]
    pub work_id: Option<i64>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub provider: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub external_id: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub event_type: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub title: String,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub state: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub created_at: String,
    #[serde(default)]
    pub read_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfCatalogOperationDto {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub kind: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfPlannedReleaseDto {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub author_id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub author_name: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub title: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub status: String,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub event_code: Option<String>,
    #[serde(default)]
    pub booth: Option<String>,
    #[serde(default)]
    pub linked_group_id: Option<i64>,
    #[serde(default)]
    pub suggested_group_id: Option<i64>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub signal_count: i64,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfReleaseSignalDto {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub author_id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub author_name: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub kind: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub title: String,
    #[serde(default)]
    pub event_code: Option<String>,
    #[serde(default)]
    pub booth: Option<String>,
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub store_urls: Vec<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub confidence: f64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub status: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub is_read: bool,
    #[serde(default, deserialize_with = "de_null_default")]
    pub evidence: Vec<Value>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub counter_evidence: Vec<Value>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub missing_information: Vec<Value>,
    #[serde(default)]
    pub planned_release_id: Option<i64>,
    #[serde(default)]
    pub linked_group_id: Option<i64>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub created_at: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub updated_at: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub posts: Vec<Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfSocialActivityDto {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub author_id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub author_name: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub category: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub headline: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub summary: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub importance: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub confidence: f64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub is_read: bool,
    #[serde(default, deserialize_with = "de_null_default")]
    pub started_at: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub ended_at: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub posts: Vec<Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfAuthorDigestDto {
    pub id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub author_id: i64,
    #[serde(default, deserialize_with = "de_null_default")]
    pub author_name: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub period_type: String,
    #[serde(default)]
    pub period_start: Option<String>,
    #[serde(default)]
    pub period_end: Option<String>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub summary: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub highlights: Vec<Value>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub uncertainties: Vec<Value>,
    #[serde(default, deserialize_with = "de_null_default")]
    pub evidence_posts: Vec<Value>,
    #[serde(default)]
    pub generated_by: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MfChapterDto {
    #[serde(default, deserialize_with = "de_null_default")]
    pub external_id: String,
    #[serde(default, deserialize_with = "de_null_default")]
    pub title: String,
}

#[derive(Default)]
struct AdminSessionCache {
    url: String,
    admin_cookie: Option<String>,
    csrf_cookie: Option<String>,
    last_failed_at: Option<DateTime<Utc>>,
    last_error: Option<String>,
}

pub struct MangaFinderAdapter {
    client: Client,
    session: Mutex<AdminSessionCache>,
}

impl MangaFinderAdapter {
    pub fn new() -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("reqwest client");
        Self {
            client,
            session: Mutex::new(AdminSessionCache::default()),
        }
    }

    pub async fn health(&self, base_url: &str) -> Result<Value, AppError> {
        let url = format!("{}/api/health", base_url.trim_end_matches('/'));
        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| AppError::Upstream(format!("mangafinder unreachable: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Upstream(format!(
                "mangafinder health returned {}",
                resp.status()
            )));
        }
        let text = resp
            .text()
            .await
            .map_err(|e| AppError::Upstream(format!("mangafinder health read failed: {e}")))?;
        serde_json::from_str::<Value>(&text)
            .map_err(|e| AppError::Upstream(format!("mangafinder health parse failed: {e}")))
    }

    pub async fn test_connection(&self, cfg: &RuntimeSettings) -> Result<Value, AppError> {
        let health = self.health(&cfg.mangafinder_url).await?;
        let mut admin_ok = false;
        let mut admin_note = "admin password not set (read-only mode)".to_string();
        if !cfg.mangafinder_admin_password.is_empty() {
            match self
                .login_admin(&cfg.mangafinder_url, &cfg.mangafinder_admin_password)
                .await
            {
                Ok(_) => {
                    admin_ok = true;
                    admin_note = "admin cookie + CSRF session verified".to_string();
                }
                Err(e) => {
                    return Ok(serde_json::json!({
                        "ok": false,
                        "health": health,
                        "admin_authenticated": false,
                        "message": e.to_string(),
                    }));
                }
            }
        }
        Ok(serde_json::json!({
            "ok": true,
            "health": health,
            "admin_authenticated": admin_ok,
            "message": admin_note,
        }))
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(
        &self,
        base_url: &str,
        path: &str,
    ) -> Result<T, AppError> {
        let url = format!("{}{}", base_url.trim_end_matches('/'), path);
        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| AppError::Upstream(format!("mangafinder GET {path} error: {e}")))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(AppError::Upstream(format!(
                "mangafinder GET {path} failed ({status}): {body}"
            )));
        }
        let text = resp
            .text()
            .await
            .map_err(|e| AppError::Upstream(format!("mangafinder read {path} failed: {e}")))?;
        serde_json::from_str::<T>(&text).map_err(|e| {
            let preview: String = text.chars().take(240).collect();
            AppError::Upstream(format!(
                "mangafinder parse {path} failed: {e}; sample={preview}"
            ))
        })
    }

    pub async fn list_authors(&self, base_url: &str) -> Result<Vec<MfAuthorDto>, AppError> {
        self.get_json(base_url, "/api/authors").await
    }

    pub async fn list_work_groups(&self, base_url: &str) -> Result<Vec<MfWorkGroupDto>, AppError> {
        self.get_json(base_url, "/api/work-groups").await
    }

    #[allow(dead_code)]
    pub async fn get_work_group(&self, base_url: &str, group_id: i64) -> Result<Value, AppError> {
        self.get_json(base_url, &format!("/api/work-groups/{group_id}"))
            .await
    }

    pub async fn backup_catalog(&self, base_url: &str) -> Result<MfBackupCatalog, AppError> {
        self.get_json(base_url, "/api/backup/catalog.json").await
    }

    pub async fn discovery_inbox(
        &self,
        base_url: &str,
        state: &str,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<MfDiscoveryEventDto>, AppError> {
        let path = format!(
            "/api/discovery-inbox?state={}&limit={}&offset={}",
            urlencoding::encode(state),
            limit.min(500),
            offset
        );
        self.get_json(base_url, &path).await
    }

    pub async fn catalog_operations(
        &self,
        base_url: &str,
        limit: usize,
    ) -> Result<Vec<MfCatalogOperationDto>, AppError> {
        let path = format!("/api/catalog-operations?limit={}", limit.min(100));
        self.get_json(base_url, &path).await
    }

    pub async fn social_status(&self, base_url: &str) -> Result<Value, AppError> {
        self.get_json(base_url, "/api/social/status").await
    }

    pub async fn social_radar(
        &self,
        base_url: &str,
        limit: usize,
    ) -> Result<Vec<MfReleaseSignalDto>, AppError> {
        let path = format!("/api/social/radar?limit={}", limit.min(200));
        self.get_json(base_url, &path).await
    }

    pub async fn social_activity(
        &self,
        base_url: &str,
        limit: usize,
    ) -> Result<Vec<MfSocialActivityDto>, AppError> {
        let path = format!("/api/social/activity?limit={}", limit.min(300));
        self.get_json(base_url, &path).await
    }

    pub async fn planned_releases(
        &self,
        base_url: &str,
        include_closed: bool,
        limit: usize,
    ) -> Result<Vec<MfPlannedReleaseDto>, AppError> {
        let path = format!(
            "/api/social/planned-releases?include_closed={}&limit={}",
            include_closed,
            limit.min(300)
        );
        self.get_json(base_url, &path).await
    }

    pub async fn author_digest(
        &self,
        base_url: &str,
        author_id: i64,
    ) -> Result<Option<MfAuthorDigestDto>, AppError> {
        self.get_json(base_url, &format!("/api/authors/{author_id}/social-digest"))
            .await
    }

    pub async fn dashboard(&self, base_url: &str, days: usize) -> Result<Value, AppError> {
        self.get_json(base_url, &format!("/api/dashboard?days={days}"))
            .await
    }

    pub async fn list_jobs(&self, base_url: &str, limit: usize) -> Result<Vec<Value>, AppError> {
        self.get_json(base_url, &format!("/api/jobs?limit={}", limit.min(100)))
            .await
    }

    pub async fn failed_downloads(&self, base_url: &str, limit: usize) -> Result<Value, AppError> {
        self.get_json(
            base_url,
            &format!("/api/jobs/failed-downloads?limit={}", limit.min(100)),
        )
        .await
    }

    pub async fn downloads_storage(&self, base_url: &str) -> Result<Value, AppError> {
        self.get_json(base_url, "/api/downloads/storage").await
    }

    pub async fn list_work_chapters(
        &self,
        base_url: &str,
        work_id: i64,
        provider: &str,
    ) -> Result<Vec<MfChapterDto>, AppError> {
        let path = format!(
            "/api/works/{work_id}/chapters?provider={}",
            urlencoding::encode(provider)
        );
        self.get_json(base_url, &path).await
    }

    pub fn is_allowed_media_path(path: &str) -> bool {
        if path.contains("..") || !path.starts_with("/api/") {
            return false;
        }
        path.starts_with("/api/works/")
            || path.starts_with("/api/authors/")
            || path.starts_with("/api/social/accounts/")
            || path.starts_with("/api/social/posts/")
    }

    pub async fn fetch_media(
        &self,
        base_url: &str,
        api_path_and_query: &str,
    ) -> Result<(Bytes, String), AppError> {
        let path_only = api_path_and_query.split('?').next().unwrap_or("");
        if !Self::is_allowed_media_path(path_only) {
            return Err(AppError::BadRequest(
                "disallowed mangafinder media path".to_string(),
            ));
        }
        let url = format!("{}{}", base_url.trim_end_matches('/'), api_path_and_query);
        let resp = self
            .client
            .get(&url)
            .send()
            .await
            .map_err(|e| AppError::Upstream(format!("mangafinder media fetch error: {e}")))?;
        if resp.status() == StatusCode::NOT_FOUND {
            return Err(AppError::NotFound("media not found".to_string()));
        }
        if !resp.status().is_success() {
            return Err(AppError::Upstream(format!(
                "mangafinder media returned {}",
                resp.status()
            )));
        }
        let content_type = resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("image/webp")
            .to_string();
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| AppError::Upstream(format!("mangafinder media read failed: {e}")))?;
        Ok((bytes, content_type))
    }

    // --- Admin Cookie + CSRF Write Support ---

    async fn login_admin(&self, base_url: &str, password: &str) -> Result<(String, String), AppError> {
        let mut guard = self.session.lock().await;
        if let Some(failed_at) = guard.last_failed_at {
            if guard.url == base_url && Utc::now() - failed_at < Duration::seconds(30) {
                return Err(AppError::Upstream(
                    guard
                        .last_error
                        .clone()
                        .unwrap_or_else(|| "mangafinder admin login cooldown".to_string()),
                ));
            }
        }

        let login_url = format!("{}/api/system-config/auth/login", base_url.trim_end_matches('/'));
        let resp = self
            .client
            .post(&login_url)
            .json(&serde_json::json!({ "password": password }))
            .send()
            .await
            .map_err(|e| AppError::Upstream(format!("mangafinder login error: {e}")))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            let msg = format!("mangafinder admin login rejected ({status}): {text}");
            guard.url = base_url.to_string();
            guard.admin_cookie = None;
            guard.csrf_cookie = None;
            guard.last_failed_at = Some(Utc::now());
            guard.last_error = Some(msg.clone());
            return Err(AppError::Upstream(msg));
        }

        let mut admin_cookie = None;
        let mut csrf_cookie = None;
        for val in resp.headers().get_all(header::SET_COOKIE) {
            if let Ok(s) = val.to_str() {
                let kv = s.split(';').next().unwrap_or("").trim();
                if let Some(v) = kv.strip_prefix("mangafinder_admin=") {
                    admin_cookie = Some(v.to_string());
                } else if let Some(v) = kv.strip_prefix("mangafinder_csrf=") {
                    csrf_cookie = Some(v.to_string());
                }
            }
        }

        let (Some(a), Some(c)) = (admin_cookie, csrf_cookie) else {
            return Err(AppError::Upstream(
                "mangafinder login did not return expected session/csrf cookies".to_string(),
            ));
        };

        guard.url = base_url.to_string();
        guard.admin_cookie = Some(a.clone());
        guard.csrf_cookie = Some(c.clone());
        guard.last_failed_at = None;
        guard.last_error = None;
        Ok((a, c))
    }

    async fn ensure_admin_session(
        &self,
        cfg: &RuntimeSettings,
        force_refresh: bool,
    ) -> Result<(String, String), AppError> {
        if cfg.mangafinder_admin_password.is_empty() {
            return Err(AppError::BadRequest(
                "MangaFinder admin password is not configured".to_string(),
            ));
        }
        {
            let guard = self.session.lock().await;
            if !force_refresh && guard.url == cfg.mangafinder_url {
                if let (Some(a), Some(c)) = (&guard.admin_cookie, &guard.csrf_cookie) {
                    return Ok((a.clone(), c.clone()));
                }
            }
        }
        self.login_admin(&cfg.mangafinder_url, &cfg.mangafinder_admin_password)
            .await
    }

    async fn admin_write_request(
        &self,
        cfg: &RuntimeSettings,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, AppError> {
        self.admin_request(cfg, method, path, body, true, None).await
    }

    async fn admin_request(
        &self,
        cfg: &RuntimeSettings,
        method: Method,
        path: &str,
        body: Option<Value>,
        require_writes: bool,
        timeout_secs: Option<u64>,
    ) -> Result<Value, AppError> {
        if require_writes && !cfg.mangafinder_writes_enabled {
            return Err(AppError::Forbidden(
                "MangaFinder write operations are disabled in Settings".to_string(),
            ));
        }
        let url = format!("{}{}", cfg.mangafinder_url, path);
        for attempt in 0..2 {
            let (admin_c, csrf_c) = self.ensure_admin_session(cfg, attempt > 0).await?;
            let cookie_hdr = format!("mangafinder_admin={admin_c}; mangafinder_csrf={csrf_c}");
            let mut req = self
                .client
                .request(method.clone(), &url)
                .header(header::COOKIE, cookie_hdr)
                .header("X-CSRF-Token", csrf_c);
            if let Some(secs) = timeout_secs {
                req = req.timeout(std::time::Duration::from_secs(secs));
            }
            if let Some(b) = &body {
                req = req.json(b);
            }
            let resp = req
                .send()
                .await
                .map_err(|e| AppError::Upstream(format!("mangafinder request error: {e}")))?;

            if (resp.status() == StatusCode::UNAUTHORIZED || resp.status() == StatusCode::FORBIDDEN)
                && attempt == 0
            {
                let mut guard = self.session.lock().await;
                guard.admin_cookie = None;
                guard.csrf_cookie = None;
                continue;
            }
            if !resp.status().is_success() {
                let status = resp.status();
                let text = resp.text().await.unwrap_or_default();
                return Err(AppError::Upstream(format!(
                    "mangafinder {method} {path} failed ({status}): {text}"
                )));
            }
            if resp.status() == StatusCode::NO_CONTENT {
                return Ok(serde_json::json!({ "ok": true }));
            }
            let text = resp.text().await.unwrap_or_default();
            if text.trim().is_empty() {
                return Ok(serde_json::json!({ "ok": true }));
            }
            return serde_json::from_str::<Value>(&text)
                .map_err(|e| AppError::Upstream(format!("parse mangafinder response failed: {e}")));
        }
        Err(AppError::Upstream(
            "mangafinder admin auth retry exhausted".to_string(),
        ))
    }

    pub async fn patch_discovery_state(
        &self,
        cfg: &RuntimeSettings,
        event_id: i64,
        state: &str,
    ) -> Result<Value, AppError> {
        self.admin_write_request(
            cfg,
            Method::PATCH,
            &format!("/api/discovery-inbox/{event_id}"),
            Some(serde_json::json!({ "state": state })),
        )
        .await
    }

    pub async fn bulk_discovery_state(
        &self,
        cfg: &RuntimeSettings,
        state: &str,
        author_id: Option<i64>,
        ids: Option<Vec<i64>>,
    ) -> Result<Value, AppError> {
        self.admin_write_request(
            cfg,
            Method::POST,
            "/api/discovery-inbox/bulk",
            Some(serde_json::json!({
                "state": state,
                "author_id": author_id,
                "ids": ids,
            })),
        )
        .await
    }

    pub async fn refresh_author(
        &self,
        cfg: &RuntimeSettings,
        author_id: i64,
    ) -> Result<Value, AppError> {
        self.admin_write_request(
            cfg,
            Method::POST,
            &format!("/api/authors/{author_id}/refresh"),
            None,
        )
        .await
    }

    pub async fn patch_author(
        &self,
        cfg: &RuntimeSettings,
        author_id: i64,
        body: Value,
    ) -> Result<Value, AppError> {
        self.admin_write_request(
            cfg,
            Method::PATCH,
            &format!("/api/authors/{author_id}"),
            Some(body),
        )
        .await
    }

    pub async fn review_signal(
        &self,
        cfg: &RuntimeSettings,
        signal_id: i64,
        decision: &str,
    ) -> Result<Value, AppError> {
        self.admin_write_request(
            cfg,
            Method::POST,
            &format!("/api/social/signals/{signal_id}/review"),
            Some(serde_json::json!({ "decision": decision })),
        )
        .await
    }

    pub async fn mark_signal_read(
        &self,
        cfg: &RuntimeSettings,
        signal_id: i64,
    ) -> Result<Value, AppError> {
        self.admin_write_request(
            cfg,
            Method::POST,
            &format!("/api/social/signals/{signal_id}/read"),
            None,
        )
        .await
    }

    pub async fn mark_activity_read(
        &self,
        cfg: &RuntimeSettings,
        activity_id: i64,
    ) -> Result<Value, AppError> {
        self.admin_write_request(
            cfg,
            Method::POST,
            &format!("/api/social/activity/{activity_id}/read"),
            None,
        )
        .await
    }

    pub async fn start_work_download(
        &self,
        cfg: &RuntimeSettings,
        work_id: i64,
        provider: &str,
        chapter_id: &str,
        confirm_library_risk: bool,
    ) -> Result<Value, AppError> {
        self.admin_write_request(
            cfg,
            Method::POST,
            &format!("/api/works/{work_id}/downloads"),
            Some(serde_json::json!({
                "provider": provider,
                "chapter_id": chapter_id,
                "confirm_library_risk": confirm_library_risk,
            })),
        )
        .await
    }

    pub async fn get_agent_reviews_status(&self, cfg: &RuntimeSettings) -> Result<Value, AppError> {
        self.get_json(&cfg.mangafinder_url, "/api/agent-reviews/status")
            .await
    }

    pub async fn assistant_chat(
        &self,
        cfg: &RuntimeSettings,
        messages: Value,
    ) -> Result<Value, AppError> {
        self.admin_request(
            cfg,
            Method::POST,
            "/api/assistant/chat",
            Some(serde_json::json!({ "messages": messages })),
            false,
            Some(90),
        )
        .await
    }

    pub async fn confirm_assistant_proposal(
        &self,
        cfg: &RuntimeSettings,
        proposal_id: &str,
    ) -> Result<Value, AppError> {
        self.admin_write_request(
            cfg,
            Method::POST,
            &format!("/api/assistant/proposals/{}/confirm", urlencoding::encode(proposal_id)),
            None,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_signal_dto_tolerates_null_title() {
        let json = r#"[
            {
                "id": 9,
                "author_id": 1,
                "author_name": "mignon",
                "kind": "event_participation",
                "title": null,
                "event_code": "C108",
                "booth": null,
                "release_date": null,
                "store_urls": [],
                "confidence": 0.91,
                "status": "pending",
                "is_read": false,
                "evidence": [],
                "counter_evidence": [],
                "missing_information": [],
                "planned_release_id": null,
                "linked_group_id": null,
                "created_at": "2026-11-28T01:00:00Z",
                "updated_at": "2026-11-28T01:00:00Z",
                "posts": []
            }
        ]"#;
        let parsed: Vec<MfReleaseSignalDto> =
            serde_json::from_str(json).expect("should parse null title");
        assert_eq!(parsed[0].title, "");
        assert_eq!(parsed[0].event_code.as_deref(), Some("C108"));
    }
}
