use crate::{
    api::stacks::list_docker_containers,
    auth::AuthUser,
    error::AppError,
    state::AppState,
};
use axum::{
    extract::{Path, State},
    response::IntoResponse,
    Json,
};
use chrono::Utc;
use futures_util::future::join_all;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::{collections::HashMap, time::{Duration, Instant}};
use tokio::process::Command;

#[derive(Debug, Deserialize)]
pub struct ServicePayload {
    pub name: String,
    #[serde(default = "default_service_group")]
    pub group_name: String,
    pub url: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    pub ping_url: Option<String>,
    pub linked_stack: Option<String>,
    pub linked_container: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default = "default_sort_order")]
    pub sort_order: i64,
}

#[derive(Debug, Deserialize)]
pub struct BookmarkPayload {
    pub name: String,
    #[serde(default = "default_bm_group")]
    pub group_name: String,
    #[serde(default)]
    pub abbr: String,
    pub url: String,
    #[serde(default = "default_sort_order")]
    pub sort_order: i64,
}

fn default_service_group() -> String {
    "常用服务".to_string()
}
fn default_bm_group() -> String {
    "常用书签".to_string()
}
fn default_sort_order() -> i64 {
    100
}

fn read_proc_cpu_sample() -> Option<(u64, u64)> {
    let raw = std::fs::read_to_string("/proc/stat").ok()?;
    let line = raw.lines().next()?;
    if !line.starts_with("cpu ") {
        return None;
    }
    let vals: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    if vals.len() < 4 {
        return None;
    }
    let idle = vals[3].saturating_add(*vals.get(4).unwrap_or(&0));
    let total: u64 = vals.iter().sum();
    Some((total, idle))
}

pub fn parse_meminfo(raw: &str) -> (u64, u64) {
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
        }
    }
    (total_kb.saturating_mul(1024), avail_kb.saturating_mul(1024))
}

pub fn parse_df_bytes(stdout: &str) -> Option<(u64, u64, u64)> {
    let line = stdout.lines().nth(1)?;
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() < 4 {
        return None;
    }
    let total = cols[1].parse::<u64>().ok()?;
    let used = cols[2].parse::<u64>().ok()?;
    let avail = cols[3].parse::<u64>().ok()?;
    Some((total, used, avail))
}

async fn read_disk_usage(path: &std::path::Path) -> (u64, u64, u64) {
    let target = if path.exists() {
        path.to_path_buf()
    } else {
        std::path::PathBuf::from("/")
    };
    let out = Command::new("df")
        .arg("-B1")
        .arg(&target)
        .output()
        .await;
    if let Ok(o) = out {
        if o.status.success() {
            let text = String::from_utf8_lossy(&o.stdout);
            if let Some(parsed) = parse_df_bytes(&text) {
                return parsed;
            }
        }
    }
    (0, 0, 0)
}

pub async fn get_system_metrics(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    // CPU percentage from /proc/stat delta
    let mut prev = {
        let g = state.cpu_sample.lock().await;
        *g
    };
    if prev.is_none() {
        if let Some(first) = read_proc_cpu_sample() {
            prev = Some(first);
            tokio::time::sleep(Duration::from_millis(120)).await;
        }
    }
    let cpu_percent = if let (Some((pt, pi)), Some((ct, ci))) = (prev, read_proc_cpu_sample()) {
        {
            let mut g = state.cpu_sample.lock().await;
            *g = Some((ct, ci));
        }
        let dt = ct.saturating_sub(pt);
        let di = ci.saturating_sub(pi);
        if dt > 0 {
            (((dt.saturating_sub(di)) as f64 / dt as f64) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        }
    } else {
        0.0
    };

    let mem_raw = tokio::fs::read_to_string("/proc/meminfo")
        .await
        .unwrap_or_default();
    let (mem_total, mem_avail) = parse_meminfo(&mem_raw);
    let mem_used = mem_total.saturating_sub(mem_avail);
    let mem_percent = if mem_total > 0 {
        (mem_used as f64 / mem_total as f64) * 100.0
    } else {
        0.0
    };

    let (disk_total, disk_used, disk_avail) = read_disk_usage(&state.config.stacks_dir).await;
    let disk_percent = if disk_total > 0 {
        (disk_used as f64 / disk_total as f64) * 100.0
    } else {
        0.0
    };

    let uptime_seconds: u64 = tokio::fs::read_to_string("/proc/uptime")
        .await
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .map(|v| v as u64)
        .unwrap_or(0);

    let loadavg: String = tokio::fs::read_to_string("/proc/loadavg")
        .await
        .ok()
        .map(|s| s.split_whitespace().take(3).collect::<Vec<_>>().join(" "))
        .unwrap_or_default();

    let (docker_available, containers) = match list_docker_containers().await {
        Ok(list) => (true, list),
        Err(_) => (false, Vec::new()),
    };

    let mut running = 0usize;
    let mut healthy = 0usize;
    let mut unhealthy = 0usize;
    let mut stopped = 0usize;
    let mut alerts = Vec::new();

    for c in &containers {
        let is_running = c.state.eq_ignore_ascii_case("running");
        let is_unhealthy = c.status.to_ascii_lowercase().contains("unhealthy");
        let is_healthy = c.status.to_ascii_lowercase().contains("(healthy)");
        if is_running {
            running += 1;
            if is_unhealthy {
                unhealthy += 1;
                alerts.push(json!({
                    "id": c.id,
                    "name": c.name,
                    "stack": c.project,
                    "state": c.state,
                    "status": c.status,
                    "severity": "error",
                }));
            } else if is_healthy {
                healthy += 1;
            }
        } else {
            stopped += 1;
            alerts.push(json!({
                "id": c.id,
                "name": c.name,
                "stack": c.project,
                "state": c.state,
                "status": c.status,
                "severity": "warn",
            }));
        }
    }

    Ok(Json(json!({
        "cpu_percent": (cpu_percent * 10.0).round() / 10.0,
        "memory": {
            "total_bytes": mem_total,
            "used_bytes": mem_used,
            "available_bytes": mem_avail,
            "percent": (mem_percent * 10.0).round() / 10.0,
        },
        "disk": {
            "total_bytes": disk_total,
            "used_bytes": disk_used,
            "available_bytes": disk_avail,
            "percent": (disk_percent * 10.0).round() / 10.0,
        },
        "uptime_seconds": uptime_seconds,
        "loadavg": loadavg,
        "docker": {
            "available": docker_available,
            "total": containers.len(),
            "running": running,
            "healthy": healthy,
            "unhealthy": unhealthy,
            "stopped": stopped,
            "alerts": alerts,
        }
    })))
}

pub async fn list_services(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let svc_rows = sqlx::query(
        "SELECT id, name, group_name, url, description, icon, ping_url, linked_stack, linked_container, pinned, sort_order, created_at, updated_at
         FROM nav_services
         ORDER BY pinned DESC, sort_order ASC, id ASC",
    )
    .fetch_all(&state.pool)
    .await?;

    let bm_rows = sqlx::query(
        "SELECT id, name, group_name, abbr, url, sort_order, created_at
         FROM nav_bookmarks
         ORDER BY sort_order ASC, id ASC",
    )
    .fetch_all(&state.pool)
    .await?;

    let containers = list_docker_containers().await.unwrap_or_default();
    let mut by_name = HashMap::new();
    let mut by_project: HashMap<String, Vec<_>> = HashMap::new();
    for c in &containers {
        by_name.insert(c.name.clone(), c);
        if let Some(proj) = &c.project {
            by_project.entry(proj.clone()).or_default().push(c);
        }
    }

    let services: Vec<Value> = svc_rows
        .into_iter()
        .map(|r| {
            let linked_container: Option<String> = r.get("linked_container");
            let linked_stack: Option<String> = r.get("linked_stack");

            let matched = linked_container
                .as_deref()
                .and_then(|n| by_name.get(n).copied())
                .or_else(|| {
                    linked_stack.as_deref().and_then(|p| {
                        by_project.get(p).and_then(|list| {
                            list.iter()
                                .find(|c| c.state.eq_ignore_ascii_case("running"))
                                .or_else(|| list.first())
                                .copied()
                        })
                    })
                });

            let (live_status, container_id, container_status_text) = match matched {
                Some(c) => {
                    let st = if !c.state.eq_ignore_ascii_case("running") {
                        "stopped"
                    } else if c.status.to_ascii_lowercase().contains("unhealthy") {
                        "unhealthy"
                    } else {
                        "running"
                    };
                    (st, Some(c.id.clone()), Some(c.status.clone()))
                }
                None => ("unknown", None, None),
            };

            json!({
                "id": r.get::<i64, _>("id"),
                "name": r.get::<String, _>("name"),
                "group_name": r.get::<String, _>("group_name"),
                "url": r.get::<String, _>("url"),
                "description": r.get::<String, _>("description"),
                "icon": r.get::<String, _>("icon"),
                "ping_url": r.get::<Option<String>, _>("ping_url"),
                "linked_stack": linked_stack,
                "linked_container": linked_container,
                "pinned": r.get::<i64, _>("pinned") != 0,
                "sort_order": r.get::<i64, _>("sort_order"),
                "live_status": live_status,
                "container_id": container_id,
                "container_status_text": container_status_text,
            })
        })
        .collect();

    let bookmarks: Vec<Value> = bm_rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<i64, _>("id"),
                "name": r.get::<String, _>("name"),
                "group_name": r.get::<String, _>("group_name"),
                "abbr": r.get::<String, _>("abbr"),
                "url": r.get::<String, _>("url"),
                "sort_order": r.get::<i64, _>("sort_order"),
            })
        })
        .collect();

    Ok(Json(json!({
        "services": services,
        "bookmarks": bookmarks,
    })))
}

fn clean_opt(s: Option<String>) -> Option<String> {
    s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

pub async fn create_service(
    _user: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<ServicePayload>,
) -> Result<impl IntoResponse, AppError> {
    let name = payload.name.trim();
    let url = payload.url.trim();
    if name.is_empty() || url.is_empty() {
        return Err(AppError::BadRequest(
            "service name and url are required".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "INSERT INTO nav_services (name, group_name, url, description, icon, ping_url, linked_stack, linked_container, pinned, sort_order, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)",
    )
    .bind(name)
    .bind(payload.group_name.trim())
    .bind(url)
    .bind(payload.description.trim())
    .bind(payload.icon.trim())
    .bind(clean_opt(payload.ping_url))
    .bind(clean_opt(payload.linked_stack))
    .bind(clean_opt(payload.linked_container))
    .bind(if payload.pinned { 1i64 } else { 0i64 })
    .bind(payload.sort_order)
    .bind(&now)
    .execute(&state.pool)
    .await?;

    Ok(Json(json!({ "id": res.last_insert_rowid(), "ok": true })))
}

pub async fn update_service(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<ServicePayload>,
) -> Result<impl IntoResponse, AppError> {
    let name = payload.name.trim();
    let url = payload.url.trim();
    if name.is_empty() || url.is_empty() {
        return Err(AppError::BadRequest(
            "service name and url are required".to_string(),
        ));
    }
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "UPDATE nav_services
         SET name = ?1, group_name = ?2, url = ?3, description = ?4, icon = ?5,
             ping_url = ?6, linked_stack = ?7, linked_container = ?8,
             pinned = ?9, sort_order = ?10, updated_at = ?11
         WHERE id = ?12",
    )
    .bind(name)
    .bind(payload.group_name.trim())
    .bind(url)
    .bind(payload.description.trim())
    .bind(payload.icon.trim())
    .bind(clean_opt(payload.ping_url))
    .bind(clean_opt(payload.linked_stack))
    .bind(clean_opt(payload.linked_container))
    .bind(if payload.pinned { 1i64 } else { 0i64 })
    .bind(payload.sort_order)
    .bind(&now)
    .bind(id)
    .execute(&state.pool)
    .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("service {id} not found")));
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn delete_service(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let res = sqlx::query("DELETE FROM nav_services WHERE id = ?1")
        .bind(id)
        .execute(&state.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("service {id} not found")));
    }
    Ok(Json(json!({ "ok": true })))
}

pub async fn probe_services(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let rows = sqlx::query("SELECT id, url, ping_url FROM nav_services")
        .fetch_all(&state.pool)
        .await?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| AppError::Internal(format!("build probe client failed: {e}")))?;

    let futures = rows.into_iter().map(|r| {
        let id: i64 = r.get("id");
        let ping_url: Option<String> = r.get("ping_url");
        let url: String = r.get("url");
        let target = ping_url
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(url);
        let c = client.clone();
        async move {
            let start = Instant::now();
            match c.get(&target).send().await {
                Ok(resp) => {
                    let ms = start.elapsed().as_millis() as u64;
                    let code = resp.status().as_u16();
                    let ok = code < 500;
                    (id, json!({ "ok": ok, "status": code, "latency_ms": ms }))
                }
                Err(e) => {
                    let ms = start.elapsed().as_millis() as u64;
                    (
                        id,
                        json!({ "ok": false, "status": null, "latency_ms": ms, "error": e.to_string() }),
                    )
                }
            }
        }
    });

    let results_vec = join_all(futures).await;
    let mut map = serde_json::Map::new();
    for (id, val) in results_vec {
        map.insert(id.to_string(), val);
    }

    Ok(Json(json!({ "results": Value::Object(map) })))
}

pub async fn create_bookmark(
    _user: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<BookmarkPayload>,
) -> Result<impl IntoResponse, AppError> {
    let name = payload.name.trim();
    let url = payload.url.trim();
    if name.is_empty() || url.is_empty() {
        return Err(AppError::BadRequest(
            "bookmark name and url are required".to_string(),
        ));
    }
    let abbr = if payload.abbr.trim().is_empty() {
        name.chars().take(2).collect::<String>().to_uppercase()
    } else {
        payload.abbr.trim().to_string()
    };
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        "INSERT INTO nav_bookmarks (name, group_name, abbr, url, sort_order, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )
    .bind(name)
    .bind(payload.group_name.trim())
    .bind(abbr)
    .bind(url)
    .bind(payload.sort_order)
    .bind(&now)
    .execute(&state.pool)
    .await?;

    Ok(Json(json!({ "id": res.last_insert_rowid(), "ok": true })))
}

pub async fn delete_bookmark(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<impl IntoResponse, AppError> {
    let res = sqlx::query("DELETE FROM nav_bookmarks WHERE id = ?1")
        .bind(id)
        .execute(&state.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("bookmark {id} not found")));
    }
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_meminfo_extracts_total_and_available_bytes() {
        let sample = "MemTotal:       16384000 kB\nMemFree:         2000000 kB\nMemAvailable:    8192000 kB\n";
        let (total, avail) = parse_meminfo(sample);
        assert_eq!(total, 16384000 * 1024);
        assert_eq!(avail, 8192000 * 1024);
    }

    #[test]
    fn parse_df_bytes_handles_standard_output() {
        let sample = "Filesystem     1B-blocks        Used   Available Use% Mounted on\n/dev/sda1    10000000000  4000000000  6000000000  40% /\n";
        let parsed = parse_df_bytes(sample).expect("should parse df output");
        assert_eq!(parsed, (10000000000, 4000000000, 6000000000));
    }
}
