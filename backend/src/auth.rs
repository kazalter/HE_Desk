use crate::error::AppError;
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use axum::http::{header, HeaderMap};
use chrono::{DateTime, Duration, Utc};
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::{Row, SqlitePool};
use std::collections::HashMap;
use tokio::sync::Mutex;

pub const SESSION_COOKIE_NAME: &str = "hedesk_session";
const SESSION_TTL_DAYS: i64 = 30;

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: i64,
    pub username: String,
    pub is_admin: bool,
}

#[derive(Default)]
pub struct LoginThrottle {
    failures: Mutex<HashMap<String, Vec<DateTime<Utc>>>>,
}

impl LoginThrottle {
    pub async fn check_allowed(&self, key: &str) -> Result<(), AppError> {
        let mut map = self.failures.lock().await;
        let cutoff = Utc::now() - Duration::minutes(10);
        let list = map.entry(key.to_string()).or_default();
        list.retain(|t| *t > cutoff);
        if list.len() >= 10 {
            return Err(AppError::TooManyRequests(
                "too many failed login attempts, please wait 10 minutes".to_string(),
            ));
        }
        Ok(())
    }

    pub async fn record_failure(&self, key: &str) {
        let mut map = self.failures.lock().await;
        let cutoff = Utc::now() - Duration::minutes(10);
        let list = map.entry(key.to_string()).or_default();
        list.retain(|t| *t > cutoff);
        list.push(Utc::now());
    }

    pub async fn clear(&self, key: &str) {
        let mut map = self.failures.lock().await;
        map.remove(key);
    }
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    if password.chars().count() < 8 {
        return Err(AppError::BadRequest(
            "password must be at least 8 characters".to_string(),
        ));
    }
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| AppError::Internal(format!("password hashing failed: {e}")))?
        .to_string();
    Ok(hash)
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn generate_session_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub async fn has_any_user(pool: &SqlitePool) -> Result<bool, AppError> {
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM app_users")
        .fetch_one(pool)
        .await?;
    Ok(count > 0)
}

pub async fn bootstrap_admin(
    pool: &SqlitePool,
    username: &str,
    password: &str,
) -> Result<AuthUser, AppError> {
    let username = username.trim();
    if username.is_empty() {
        return Err(AppError::BadRequest("username cannot be empty".to_string()));
    }
    if has_any_user(pool).await? {
        return Err(AppError::Conflict("admin account already initialized".to_string()));
    }
    let hash = hash_password(password)?;
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "INSERT INTO app_users (username, password_hash, is_admin, created_at) VALUES (?1, ?2, 1, ?3)",
    )
    .bind(username)
    .bind(hash)
    .bind(now)
    .execute(pool)
    .await?;

    Ok(AuthUser {
        user_id: res.last_insert_rowid(),
        username: username.to_string(),
        is_admin: true,
    })
}

pub async fn create_session(pool: &SqlitePool, user_id: i64) -> Result<(String, String), AppError> {
    let token = generate_session_token();
    let token_hash = sha256_hex(&token);
    let now = Utc::now();
    let expires_at = (now + Duration::days(SESSION_TTL_DAYS)).to_rfc3339();
    let created_at = now.to_rfc3339();

    // Prune expired sessions opportunistically
    sqlx::query("DELETE FROM app_sessions WHERE expires_at <= ?1")
        .bind(&created_at)
        .execute(pool)
        .await?;

    sqlx::query(
        "INSERT INTO app_sessions (user_id, token_hash, expires_at, created_at) VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(&expires_at)
    .bind(&created_at)
    .execute(pool)
    .await?;

    Ok((token, expires_at))
}

pub async fn authenticate_credentials(
    pool: &SqlitePool,
    username: &str,
    password: &str,
) -> Result<Option<AuthUser>, AppError> {
    let row = sqlx::query(
        "SELECT id, username, password_hash, is_admin FROM app_users WHERE username = ?1",
    )
    .bind(username.trim())
    .fetch_optional(pool)
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };
    let hash: String = row.get("password_hash");
    if !verify_password(password, &hash) {
        return Ok(None);
    }

    Ok(Some(AuthUser {
        user_id: row.get("id"),
        username: row.get("username"),
        is_admin: row.get::<i64, _>("is_admin") != 0,
    }))
}

pub fn extract_token_from_headers(headers: &HeaderMap) -> Option<String> {
    if let Some(auth_val) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(token) = auth_val.strip_prefix("Bearer ").or_else(|| auth_val.strip_prefix("bearer ")) {
            let trimmed = token.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie_hdr.split(';') {
            let trimmed = part.trim();
            if let Some(val) = trimmed.strip_prefix(&format!("{SESSION_COOKIE_NAME}=")) {
                let v = val.trim();
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
        }
    }
    None
}

pub async fn resolve_session(pool: &SqlitePool, token: &str) -> Result<Option<AuthUser>, AppError> {
    let token_hash = sha256_hex(token);
    let now = Utc::now().to_rfc3339();
    let row = sqlx::query(
        "SELECT u.id, u.username, u.is_admin
         FROM app_sessions s
         JOIN app_users u ON u.id = s.user_id
         WHERE s.token_hash = ?1 AND s.expires_at > ?2",
    )
    .bind(token_hash)
    .bind(now)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| AuthUser {
        user_id: r.get("id"),
        username: r.get("username"),
        is_admin: r.get::<i64, _>("is_admin") != 0,
    }))
}

pub async fn revoke_session(pool: &SqlitePool, token: &str) -> Result<(), AppError> {
    let token_hash = sha256_hex(token);
    sqlx::query("DELETE FROM app_sessions WHERE token_hash = ?1")
        .bind(token_hash)
        .execute(pool)
        .await?;
    Ok(())
}

pub fn build_session_cookie(token: &str, secure: bool, clear: bool) -> String {
    let max_age = if clear { 0 } else { SESSION_TTL_DAYS * 86400 };
    let val = if clear { "" } else { token };
    let mut parts = vec![
        format!("{SESSION_COOKIE_NAME}={val}"),
        "Path=/".to_string(),
        "HttpOnly".to_string(),
        "SameSite=Lax".to_string(),
        format!("Max-Age={max_age}"),
    ];
    if secure {
        parts.push("Secure".to_string());
    }
    parts.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_and_verify() {
        let hash = hash_password("supersecret123").expect("hash");
        assert!(verify_password("supersecret123", &hash));
        assert!(!verify_password("wrongpassword", &hash));
    }

    #[test]
    fn reject_short_password() {
        assert!(hash_password("short").is_err());
    }

    #[test]
    fn token_hashing_deterministic_and_unique() {
        let t1 = generate_session_token();
        let t2 = generate_session_token();
        assert_ne!(t1, t2);
        assert_eq!(t1.len(), 64);
        assert_eq!(sha256_hex(&t1), sha256_hex(&t1));
    }
}
