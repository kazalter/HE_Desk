use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use std::{collections::HashMap, path::PathBuf};

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub bind: String,
    pub data_dir: PathBuf,
    pub static_dir: PathBuf,
    pub stacks_dir: PathBuf,
    pub cookie_secure: bool,
    pub admin_username: String,
    pub admin_password: Option<String>,
    pub default_he_manager_url: String,
    pub default_he_manager_public_url: String,
    pub default_he_manager_username: String,
    pub default_he_manager_password: String,
    pub default_mangafinder_url: String,
    pub default_mangafinder_public_url: String,
    pub default_mangafinder_admin_password: String,
    pub default_webhook_secret: String,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let data_dir = PathBuf::from(env_or("HEDESK_DATA_DIR", "./data"));
        let static_dir = PathBuf::from(env_or("HEDESK_STATIC_DIR", "../frontend/dist"));
        let stacks_dir = PathBuf::from(env_or("HEDESK_STACKS_DIR", "/opt/stacks"));
        let cookie_secure = matches!(
            std::env::var("HEDESK_COOKIE_SECURE").ok().as_deref(),
            Some("1") | Some("true") | Some("TRUE")
        );
        let admin_password = std::env::var("HEDESK_ADMIN_PASSWORD")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        Self {
            bind: env_or("HEDESK_BIND", "0.0.0.0:8020"),
            data_dir,
            static_dir,
            stacks_dir,
            cookie_secure,
            admin_username: env_or("HEDESK_ADMIN_USERNAME", "admin"),
            admin_password,
            default_he_manager_url: trim_slash(&env_or(
                "HEDESK_HE_MANAGER_URL",
                "http://127.0.0.1:8010",
            )),
            default_he_manager_public_url: trim_slash(&env_or(
                "HEDESK_HE_MANAGER_PUBLIC_URL",
                "http://192.168.0.101:8011",
            )),
            default_he_manager_username: env_or("HEDESK_HE_MANAGER_USERNAME", ""),
            default_he_manager_password: env_or("HEDESK_HE_MANAGER_PASSWORD", ""),
            default_mangafinder_url: trim_slash(&env_or(
                "HEDESK_MANGAFINDER_URL",
                "http://127.0.0.1:8000",
            )),
            default_mangafinder_public_url: trim_slash(&env_or(
                "HEDESK_MANGAFINDER_PUBLIC_URL",
                "http://192.168.0.101:8000",
            )),
            default_mangafinder_admin_password: env_or("HEDESK_MANGAFINDER_ADMIN_PASSWORD", ""),
            default_webhook_secret: env_or("HEDESK_WEBHOOK_SECRET", ""),
        }
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("hedesk.db")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.data_dir.join("cache")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeSettings {
    pub he_manager_url: String,
    pub he_manager_public_url: String,
    pub he_manager_username: String,
    pub he_manager_password: String,
    pub he_manager_writes_enabled: bool,
    pub mangafinder_url: String,
    pub mangafinder_public_url: String,
    pub mangafinder_admin_password: String,
    pub mangafinder_writes_enabled: bool,
    pub docker_writes_enabled: bool,
    pub webhook_secret: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicSettingsView {
    pub he_manager_url: String,
    pub he_manager_public_url: String,
    pub he_manager_username: String,
    pub he_manager_password_set: bool,
    pub he_manager_writes_enabled: bool,
    pub mangafinder_url: String,
    pub mangafinder_public_url: String,
    pub mangafinder_admin_password_set: bool,
    pub mangafinder_writes_enabled: bool,
    pub docker_writes_enabled: bool,
    pub stacks_dir: String,
    pub webhook_secret_set: bool,
}

impl RuntimeSettings {
    pub fn to_public(&self, app_cfg: &AppConfig) -> PublicSettingsView {
        PublicSettingsView {
            he_manager_url: self.he_manager_url.clone(),
            he_manager_public_url: self.he_manager_public_url.clone(),
            he_manager_username: self.he_manager_username.clone(),
            he_manager_password_set: !self.he_manager_password.is_empty(),
            he_manager_writes_enabled: self.he_manager_writes_enabled,
            mangafinder_url: self.mangafinder_url.clone(),
            mangafinder_public_url: self.mangafinder_public_url.clone(),
            mangafinder_admin_password_set: !self.mangafinder_admin_password.is_empty(),
            mangafinder_writes_enabled: self.mangafinder_writes_enabled,
            docker_writes_enabled: self.docker_writes_enabled,
            stacks_dir: app_cfg.stacks_dir.to_string_lossy().to_string(),
            webhook_secret_set: !self.webhook_secret.is_empty(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateSettingsPayload {
    pub he_manager_url: Option<String>,
    pub he_manager_public_url: Option<String>,
    pub he_manager_username: Option<String>,
    pub he_manager_password: Option<String>,
    pub clear_he_manager_password: Option<bool>,
    pub he_manager_writes_enabled: Option<bool>,
    pub mangafinder_url: Option<String>,
    pub mangafinder_public_url: Option<String>,
    pub mangafinder_admin_password: Option<String>,
    pub clear_mangafinder_admin_password: Option<bool>,
    pub mangafinder_writes_enabled: Option<bool>,
    pub docker_writes_enabled: Option<bool>,
    pub webhook_secret: Option<String>,
    pub clear_webhook_secret: Option<bool>,
}

pub async fn load_runtime_settings(
    pool: &SqlitePool,
    cfg: &AppConfig,
) -> Result<RuntimeSettings, sqlx::Error> {
    let rows = sqlx::query("SELECT key, value FROM integration_settings")
        .fetch_all(pool)
        .await?;
    let mut map = HashMap::<String, String>::new();
    for r in rows {
        let k: String = r.get("key");
        let v: String = r.get("value");
        map.insert(k, v);
    }

    let get_str = |key: &str, default: &str| -> String {
        map.get(key)
            .cloned()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default.to_string())
    };
    let get_secret = |key: &str, default: &str| -> String {
        match map.get(key) {
            Some(v) => v.clone(),
            None => default.to_string(),
        }
    };
    let get_bool = |key: &str, default: bool| -> bool {
        match map.get(key).map(|s| s.as_str()) {
            Some("true") | Some("1") => true,
            Some("false") | Some("0") => false,
            _ => default,
        }
    };

    Ok(RuntimeSettings {
        he_manager_url: trim_slash(&get_str("he_manager_url", &cfg.default_he_manager_url)),
        he_manager_public_url: trim_slash(&get_str(
            "he_manager_public_url",
            &cfg.default_he_manager_public_url,
        )),
        he_manager_username: get_secret("he_manager_username", &cfg.default_he_manager_username),
        he_manager_password: get_secret("he_manager_password", &cfg.default_he_manager_password),
        he_manager_writes_enabled: get_bool("he_manager_writes_enabled", false),
        mangafinder_url: trim_slash(&get_str("mangafinder_url", &cfg.default_mangafinder_url)),
        mangafinder_public_url: trim_slash(&get_str(
            "mangafinder_public_url",
            &cfg.default_mangafinder_public_url,
        )),
        mangafinder_admin_password: get_secret(
            "mangafinder_admin_password",
            &cfg.default_mangafinder_admin_password,
        ),
        mangafinder_writes_enabled: get_bool("mangafinder_writes_enabled", false),
        docker_writes_enabled: get_bool("docker_writes_enabled", false),
        webhook_secret: get_secret("webhook_secret", &cfg.default_webhook_secret),
    })
}

pub async fn save_runtime_settings(
    pool: &SqlitePool,
    cfg: &AppConfig,
    payload: UpdateSettingsPayload,
) -> Result<RuntimeSettings, sqlx::Error> {
    let mut current = load_runtime_settings(pool, cfg).await?;

    if let Some(v) = payload.he_manager_url {
        current.he_manager_url = trim_slash(v.trim());
    }
    if let Some(v) = payload.he_manager_public_url {
        current.he_manager_public_url = trim_slash(v.trim());
    }
    if let Some(v) = payload.he_manager_username {
        current.he_manager_username = v.trim().to_string();
    }
    if payload.clear_he_manager_password.unwrap_or(false) {
        current.he_manager_password.clear();
    } else if let Some(v) = payload.he_manager_password {
        if !v.is_empty() {
            current.he_manager_password = v;
        }
    }
    if let Some(v) = payload.he_manager_writes_enabled {
        current.he_manager_writes_enabled = v;
    }

    if let Some(v) = payload.mangafinder_url {
        current.mangafinder_url = trim_slash(v.trim());
    }
    if let Some(v) = payload.mangafinder_public_url {
        current.mangafinder_public_url = trim_slash(v.trim());
    }
    if payload.clear_mangafinder_admin_password.unwrap_or(false) {
        current.mangafinder_admin_password.clear();
    } else if let Some(v) = payload.mangafinder_admin_password {
        if !v.is_empty() {
            current.mangafinder_admin_password = v;
        }
    }
    if let Some(v) = payload.mangafinder_writes_enabled {
        current.mangafinder_writes_enabled = v;
    }
    if let Some(v) = payload.docker_writes_enabled {
        current.docker_writes_enabled = v;
    }

    if payload.clear_webhook_secret.unwrap_or(false) {
        current.webhook_secret.clear();
    } else if let Some(v) = payload.webhook_secret {
        if !v.is_empty() {
            current.webhook_secret = v;
        }
    }

    let now = Utc::now().to_rfc3339();
    let pairs = [
        ("he_manager_url", current.he_manager_url.as_str()),
        ("he_manager_public_url", current.he_manager_public_url.as_str()),
        ("he_manager_username", current.he_manager_username.as_str()),
        ("he_manager_password", current.he_manager_password.as_str()),
        (
            "he_manager_writes_enabled",
            if current.he_manager_writes_enabled { "true" } else { "false" },
        ),
        ("mangafinder_url", current.mangafinder_url.as_str()),
        ("mangafinder_public_url", current.mangafinder_public_url.as_str()),
        (
            "mangafinder_admin_password",
            current.mangafinder_admin_password.as_str(),
        ),
        (
            "mangafinder_writes_enabled",
            if current.mangafinder_writes_enabled { "true" } else { "false" },
        ),
        (
            "docker_writes_enabled",
            if current.docker_writes_enabled { "true" } else { "false" },
        ),
        ("webhook_secret", current.webhook_secret.as_str()),
    ];

    for (k, v) in pairs {
        sqlx::query(
            "INSERT INTO integration_settings (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        )
        .bind(k)
        .bind(v)
        .bind(&now)
        .execute(pool)
        .await?;
    }

    Ok(current)
}

fn env_or(name: &str, fallback: &str) -> String {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn trim_slash(s: &str) -> String {
    s.trim().trim_end_matches('/').to_string()
}
