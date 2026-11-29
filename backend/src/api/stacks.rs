use crate::{
    api::{actions::record_audit, ai::generate_uuid_v4},
    auth::AuthUser,
    config::load_runtime_settings,
    error::AppError,
    state::{AppState, StackJob},
};
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::Row;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
};

const COMPOSE_CANDIDATES: [&str; 4] = [
    "compose.yaml",
    "compose.yml",
    "docker-compose.yml",
    "docker-compose.yaml",
];

#[derive(Debug, Clone, Serialize)]
pub struct DockerContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub ports: String,
    pub project: Option<String>,
    pub service: Option<String>,
    pub created_at: String,
}

pub fn validate_stack_name(name: &str) -> Result<(), AppError> {
    if name.is_empty() || name.len() > 64 || name == "." || name == ".." {
        return Err(AppError::BadRequest(
            "stack name must be 1..64 valid characters".to_string(),
        ));
    }
    let bytes = name.as_bytes();
    if !(bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return Err(AppError::BadRequest(
            "stack name must start with a lowercase letter or digit".to_string(),
        ));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
    {
        return Err(AppError::BadRequest(
            "stack name may only contain lowercase letters, digits, '.', '_', or '-'".to_string(),
        ));
    }
    Ok(())
}

pub fn find_compose_file(dir: &std::path::Path) -> Option<String> {
    for candidate in COMPOSE_CANDIDATES {
        if dir.join(candidate).is_file() {
            return Some(candidate.to_string());
        }
    }
    None
}

fn parse_labels(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in raw.split(',') {
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

pub async fn list_docker_containers() -> Result<Vec<DockerContainerInfo>, AppError> {
    let fut = Command::new("docker")
        .args(["ps", "-a", "--no-trunc", "--format", "{{json .}}"])
        .output();
    let out = tokio::time::timeout(Duration::from_secs(6), fut)
        .await
        .map_err(|_| AppError::Upstream("docker ps timed out".to_string()))?
        .map_err(|e| AppError::Upstream(format!("docker ps failed: {e}")))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(AppError::Upstream(format!("docker ps error: {err}")));
    }

    let text = String::from_utf8_lossy(&out.stdout);
    let mut list = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let labels_raw = v.get("Labels").and_then(|x| x.as_str()).unwrap_or("");
        let labels = parse_labels(labels_raw);
        let raw_id = v.get("ID").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let short_id = raw_id.chars().take(12).collect::<String>();
        let name = v
            .get("Names")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        list.push(DockerContainerInfo {
            id: short_id,
            name,
            image: v.get("Image").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            state: v.get("State").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            status: v.get("Status").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            ports: v.get("Ports").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            project: labels.get("com.docker.compose.project").cloned(),
            service: labels.get("com.docker.compose.service").cloned(),
            created_at: v
                .get("CreatedAt")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
        });
    }
    Ok(list)
}

fn normalize_project_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn match_stack_containers<'a>(
    stack_name: &str,
    containers: &'a [DockerContainerInfo],
) -> Vec<&'a DockerContainerInfo> {
    let norm = normalize_project_key(stack_name);
    containers
        .iter()
        .filter(|c| {
            c.project
                .as_deref()
                .map(|p| p == stack_name || normalize_project_key(p) == norm)
                .unwrap_or(false)
        })
        .collect()
}

fn compute_stack_status(containers: &[&DockerContainerInfo]) -> &'static str {
    if containers.is_empty() {
        return "empty";
    }
    let running = containers
        .iter()
        .filter(|c| c.state.eq_ignore_ascii_case("running"))
        .count();
    if running == containers.len() {
        "active"
    } else if running > 0 {
        "partial"
    } else {
        "inactive"
    }
}

async fn ensure_docker_writes(state: &AppState) -> Result<(), AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    if !cfg.docker_writes_enabled {
        return Err(AppError::Forbidden(
            "Docker & Compose write operations are disabled in Settings".to_string(),
        ));
    }
    Ok(())
}

async fn record_revision(
    state: &AppState,
    stack_name: &str,
    compose_filename: &str,
    compose_content: &str,
    env_content: &str,
    actor: &str,
    note: &str,
) -> Result<(), AppError> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO stack_revisions (stack_name, compose_filename, compose_content, env_content, actor_username, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )
    .bind(stack_name)
    .bind(compose_filename)
    .bind(compose_content)
    .bind(env_content)
    .bind(actor)
    .bind(note)
    .bind(now)
    .execute(&state.pool)
    .await?;
    Ok(())
}

async fn spawn_compose_job(
    state: &AppState,
    stack_name: String,
    action: String,
    stack_dir: PathBuf,
    compose_file: String,
    args: Vec<String>,
) -> String {
    let job_id = generate_uuid_v4();
    let job = StackJob {
        id: job_id.clone(),
        stack_name: stack_name.clone(),
        action: action.clone(),
        status: "running".to_string(),
        output: format!("$ docker compose -f {compose_file} {}\n", args.join(" ")),
        exit_code: None,
        started_at: Utc::now().to_rfc3339(),
        finished_at: None,
    };

    {
        let mut guard = state.stack_jobs.lock().await;
        if guard.len() >= 40 {
            if let Some(oldest_key) = guard
                .iter()
                .filter(|(_, j)| j.status != "running")
                .min_by(|a, b| a.1.started_at.cmp(&b.1.started_at))
                .map(|(k, _)| k.clone())
            {
                guard.remove(&oldest_key);
            }
        }
        guard.insert(job_id.clone(), job);
    }

    let app_state = state.clone();
    let jid = job_id.clone();
    tokio::spawn(async move {
        let compose_path = stack_dir.join(&compose_file);
        let child_res = Command::new("docker")
            .arg("compose")
            .arg("-f")
            .arg(&compose_path)
            .arg("--project-directory")
            .arg(&stack_dir)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        match child_res {
            Err(e) => {
                let mut guard = app_state.stack_jobs.lock().await;
                if let Some(j) = guard.get_mut(&jid) {
                    j.output.push_str(&format!("\nFailed to spawn docker compose: {e}\n"));
                    j.status = "error".to_string();
                    j.exit_code = Some(-1);
                    j.finished_at = Some(Utc::now().to_rfc3339());
                }
            }
            Ok(mut child) => {
                let stdout = child.stdout.take();
                let stderr = child.stderr.take();
                let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(256);

                if let Some(out) = stdout {
                    let tx_out = tx.clone();
                    tokio::spawn(async move {
                        let mut lines = BufReader::new(out).lines();
                        while let Ok(Some(line)) = lines.next_line().await {
                            let _ = tx_out.send(format!("{line}\n")).await;
                        }
                    });
                }
                if let Some(err) = stderr {
                    let tx_err = tx.clone();
                    tokio::spawn(async move {
                        let mut lines = BufReader::new(err).lines();
                        while let Ok(Some(line)) = lines.next_line().await {
                            let _ = tx_err.send(format!("{line}\n")).await;
                        }
                    });
                }
                drop(tx);

                let state_stream = app_state.clone();
                let jid_stream = jid.clone();
                let pump = tokio::spawn(async move {
                    while let Some(chunk) = rx.recv().await {
                        let mut guard = state_stream.stack_jobs.lock().await;
                        if let Some(j) = guard.get_mut(&jid_stream) {
                            j.output.push_str(&chunk);
                            if j.output.len() > 65_536 {
                                let excess = j.output.len() - 60_000;
                                if let Some(cut) = j.output[excess..].find('\n') {
                                    j.output.drain(..excess + cut + 1);
                                }
                            }
                        }
                    }
                });

                let exit_status = child.wait().await;
                let _ = pump.await;

                let mut guard = app_state.stack_jobs.lock().await;
                if let Some(j) = guard.get_mut(&jid) {
                    match exit_status {
                        Ok(st) => {
                            j.exit_code = st.code();
                            j.status = if st.success() { "ok" } else { "error" }.to_string();
                        }
                        Err(e) => {
                            j.output.push_str(&format!("\nWait error: {e}\n"));
                            j.exit_code = Some(-1);
                            j.status = "error".to_string();
                        }
                    }
                    j.finished_at = Some(Utc::now().to_rfc3339());
                }
            }
        }
    });

    job_id
}

pub async fn list_stacks(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let stacks_root = &state.config.stacks_dir;
    let containers = list_docker_containers().await.unwrap_or_default();

    let mut stacks = Vec::new();
    let mut managed_ids = HashSet::new();

    if stacks_root.is_dir() {
        let mut entries = tokio::fs::read_dir(stacks_root)
            .await
            .map_err(|e| AppError::Internal(format!("read stacks dir failed: {e}")))?;

        while let Ok(Some(entry)) = entries.next_entry().await {
            let Ok(ft) = entry.file_type().await else {
                continue;
            };
            if !ft.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if validate_stack_name(&name).is_err() {
                continue;
            }
            let dir_path = entry.path();
            let compose_filename = find_compose_file(&dir_path);
            let has_env = dir_path.join(".env").is_file();
            let matched = match_stack_containers(&name, &containers);
            for c in &matched {
                managed_ids.insert(c.id.clone());
            }
            let status = compute_stack_status(&matched);
            let running_count = matched
                .iter()
                .filter(|c| c.state.eq_ignore_ascii_case("running"))
                .count();

            stacks.push(json!({
                "name": name,
                "compose_filename": compose_filename,
                "has_env": has_env,
                "status": status,
                "running_count": running_count,
                "total_count": matched.len(),
                "is_self": name == "he-desk",
                "containers": matched,
            }));
        }
    }

    stacks.sort_by(|a, b| {
        let an = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let bn = b.get("name").and_then(|v| v.as_str()).unwrap_or("");
        an.cmp(bn)
    });

    let unmanaged_containers: Vec<&DockerContainerInfo> = containers
        .iter()
        .filter(|c| !managed_ids.contains(&c.id))
        .collect();

    Ok(Json(json!({
        "stacks_dir": stacks_root.to_string_lossy(),
        "docker_writes_enabled": cfg.docker_writes_enabled,
        "stacks": stacks,
        "unmanaged_containers": unmanaged_containers,
    })))
}

#[derive(Debug, Deserialize)]
pub struct CreateStackPayload {
    pub name: String,
    #[serde(default = "default_compose_filename")]
    pub compose_filename: String,
    pub compose_content: String,
    #[serde(default)]
    pub env_content: String,
    #[serde(default)]
    pub deploy: bool,
}
fn default_compose_filename() -> String {
    "compose.yaml".to_string()
}

pub async fn create_stack(
    user: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<CreateStackPayload>,
) -> Result<impl IntoResponse, AppError> {
    ensure_docker_writes(&state).await?;
    let name = payload.name.trim();
    validate_stack_name(name)?;
    let fname = payload.compose_filename.trim();
    if !COMPOSE_CANDIDATES.contains(&fname) {
        return Err(AppError::BadRequest(
            "compose_filename must be compose.yaml, compose.yml, docker-compose.yml, or docker-compose.yaml".to_string(),
        ));
    }
    if payload.compose_content.trim().is_empty() {
        return Err(AppError::BadRequest(
            "compose_content must not be empty".to_string(),
        ));
    }

    let dir = state.config.stacks_dir.join(name);
    if dir.exists() {
        return Err(AppError::BadRequest(format!(
            "stack directory '{name}' already exists"
        )));
    }
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| AppError::Internal(format!("create stack dir failed: {e}")))?;

    tokio::fs::write(dir.join(fname), &payload.compose_content)
        .await
        .map_err(|e| AppError::Internal(format!("write {fname} failed: {e}")))?;
    if !payload.env_content.trim().is_empty() {
        tokio::fs::write(dir.join(".env"), &payload.env_content)
            .await
            .map_err(|e| AppError::Internal(format!("write .env failed: {e}")))?;
    }

    record_revision(
        &state,
        name,
        fname,
        &payload.compose_content,
        &payload.env_content,
        &user.username,
        "Initial stack creation",
    )
    .await?;

    let mut job_id = None;
    if payload.deploy {
        job_id = Some(
            spawn_compose_job(
                &state,
                name.to_string(),
                "up".to_string(),
                dir,
                fname.to_string(),
                vec!["up".into(), "-d".into()],
            )
            .await,
        );
    }

    record_audit(
        &state,
        &user.username,
        "docker",
        "stack_create",
        name,
        &json!({ "compose_filename": fname, "deploy": payload.deploy }),
        "ok",
        None,
    )
    .await;

    Ok(Json(json!({ "ok": true, "name": name, "job_id": job_id })))
}

pub async fn get_stack_detail(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    validate_stack_name(&name)?;
    let dir = state.config.stacks_dir.join(&name);
    if !dir.is_dir() {
        return Err(AppError::NotFound(format!("stack '{name}' not found")));
    }

    let compose_filename = find_compose_file(&dir);
    let compose_content = match &compose_filename {
        Some(f) => tokio::fs::read_to_string(dir.join(f))
            .await
            .unwrap_or_default(),
        None => String::new(),
    };
    let env_path = dir.join(".env");
    let has_env = env_path.is_file();
    let env_content = if has_env {
        tokio::fs::read_to_string(&env_path).await.unwrap_or_default()
    } else {
        String::new()
    };

    let all_containers = list_docker_containers().await.unwrap_or_default();
    let matched = match_stack_containers(&name, &all_containers);
    let status = compute_stack_status(&matched);

    Ok(Json(json!({
        "name": name,
        "compose_filename": compose_filename,
        "compose_content": compose_content,
        "env_content": env_content,
        "has_env": has_env,
        "status": status,
        "is_self": name == "he-desk",
        "containers": matched,
    })))
}

#[derive(Debug, Deserialize)]
pub struct SaveStackPayload {
    pub compose_content: String,
    pub env_content: Option<String>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub deploy: bool,
}

pub async fn save_stack(
    user: AuthUser,
    State(state): State<AppState>,
    Path(name): Path<String>,
    Json(payload): Json<SaveStackPayload>,
) -> Result<impl IntoResponse, AppError> {
    ensure_docker_writes(&state).await?;
    validate_stack_name(&name)?;
    let dir = state.config.stacks_dir.join(&name);
    if !dir.is_dir() {
        return Err(AppError::NotFound(format!("stack '{name}' not found")));
    }
    if payload.compose_content.trim().is_empty() {
        return Err(AppError::BadRequest(
            "compose_content must not be empty".to_string(),
        ));
    }

    let fname = find_compose_file(&dir).unwrap_or_else(|| "compose.yaml".to_string());
    let compose_path = dir.join(&fname);
    let env_path = dir.join(".env");

    // Snapshot previous state before overwriting
    let prev_compose = if compose_path.is_file() {
        tokio::fs::read_to_string(&compose_path).await.unwrap_or_default()
    } else {
        String::new()
    };
    let prev_env = if env_path.is_file() {
        tokio::fs::read_to_string(&env_path).await.unwrap_or_default()
    } else {
        String::new()
    };
    if !prev_compose.is_empty() || !prev_env.is_empty() {
        record_revision(
            &state,
            &name,
            &fname,
            &prev_compose,
            &prev_env,
            &user.username,
            if payload.note.trim().is_empty() {
                "Auto snapshot before edit"
            } else {
                payload.note.trim()
            },
        )
        .await?;
    }

    tokio::fs::write(&compose_path, &payload.compose_content)
        .await
        .map_err(|e| AppError::Internal(format!("write {fname} failed: {e}")))?;

    if let Some(env_c) = &payload.env_content {
        if !env_c.is_empty() || env_path.is_file() {
            tokio::fs::write(&env_path, env_c)
                .await
                .map_err(|e| AppError::Internal(format!("write .env failed: {e}")))?;
        }
    }

    let mut job_id = None;
    if payload.deploy {
        job_id = Some(
            spawn_compose_job(
                &state,
                name.clone(),
                "up".to_string(),
                dir,
                fname.clone(),
                vec!["up".into(), "-d".into()],
            )
            .await,
        );
    }

    record_audit(
        &state,
        &user.username,
        "docker",
        "stack_save",
        &name,
        &json!({ "compose_filename": fname, "deploy": payload.deploy }),
        "ok",
        None,
    )
    .await;

    Ok(Json(json!({ "saved": true, "job_id": job_id })))
}

pub async fn list_stack_revisions(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    validate_stack_name(&name)?;
    let rows = sqlx::query(
        "SELECT id, compose_filename, compose_content, env_content, actor_username, note, created_at
         FROM stack_revisions
         WHERE stack_name = ?1
         ORDER BY created_at DESC, id DESC
         LIMIT 20",
    )
    .bind(&name)
    .fetch_all(&state.pool)
    .await?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.get::<i64, _>("id"),
                "compose_filename": r.get::<String, _>("compose_filename"),
                "compose_content": r.get::<String, _>("compose_content"),
                "env_content": r.get::<String, _>("env_content"),
                "actor_username": r.get::<String, _>("actor_username"),
                "note": r.get::<String, _>("note"),
                "created_at": r.get::<String, _>("created_at"),
            })
        })
        .collect();

    Ok(Json(json!({ "revisions": items })))
}

pub async fn rollback_stack_revision(
    user: AuthUser,
    State(state): State<AppState>,
    Path((name, rev_id)): Path<(String, i64)>,
) -> Result<impl IntoResponse, AppError> {
    ensure_docker_writes(&state).await?;
    validate_stack_name(&name)?;
    let dir = state.config.stacks_dir.join(&name);
    if !dir.is_dir() {
        return Err(AppError::NotFound(format!("stack '{name}' not found")));
    }

    let row = sqlx::query(
        "SELECT compose_filename, compose_content, env_content FROM stack_revisions WHERE id = ?1 AND stack_name = ?2",
    )
    .bind(rev_id)
    .bind(&name)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("revision {rev_id} not found")))?;

    let target_fname: String = row.get("compose_filename");
    let target_compose: String = row.get("compose_content");
    let target_env: String = row.get("env_content");

    let current_fname = find_compose_file(&dir).unwrap_or_else(|| target_fname.clone());
    let prev_compose = tokio::fs::read_to_string(dir.join(&current_fname))
        .await
        .unwrap_or_default();
    let prev_env = tokio::fs::read_to_string(dir.join(".env"))
        .await
        .unwrap_or_default();
    if !prev_compose.is_empty() {
        record_revision(
            &state,
            &name,
            &current_fname,
            &prev_compose,
            &prev_env,
            &user.username,
            &format!("Auto snapshot before rollback to #{rev_id}"),
        )
        .await?;
    }

    tokio::fs::write(dir.join(&current_fname), &target_compose)
        .await
        .map_err(|e| AppError::Internal(format!("write {current_fname} failed: {e}")))?;
    if !target_env.is_empty() || dir.join(".env").is_file() {
        tokio::fs::write(dir.join(".env"), &target_env)
            .await
            .map_err(|e| AppError::Internal(format!("write .env failed: {e}")))?;
    }

    record_audit(
        &state,
        &user.username,
        "docker",
        "stack_rollback",
        &name,
        &json!({ "revision_id": rev_id }),
        "ok",
        None,
    )
    .await;

    Ok(Json(json!({ "ok": true })))
}

#[derive(Debug, Deserialize)]
pub struct StackActionPayload {
    pub action: String,
}

pub async fn run_stack_action(
    user: AuthUser,
    State(state): State<AppState>,
    Path(name): Path<String>,
    Json(payload): Json<StackActionPayload>,
) -> Result<impl IntoResponse, AppError> {
    ensure_docker_writes(&state).await?;
    validate_stack_name(&name)?;
    let dir = state.config.stacks_dir.join(&name);
    if !dir.is_dir() {
        return Err(AppError::NotFound(format!("stack '{name}' not found")));
    }
    let compose_file = find_compose_file(&dir).ok_or_else(|| {
        AppError::BadRequest(format!("stack '{name}' has no compose file"))
    })?;

    let action = payload.action.trim();
    if name == "he-desk" && matches!(action, "down" | "stop") {
        return Err(AppError::BadRequest(
            "cannot stop or down he-desk from itself".to_string(),
        ));
    }

    let args: Vec<String> = match action {
        "up" => vec!["up".into(), "-d".into()],
        "up_build" => vec!["up".into(), "-d".into(), "--build".into()],
        "down" => vec!["down".into()],
        "restart" => vec!["restart".into()],
        "pull" => vec!["pull".into()],
        "stop" => vec!["stop".into()],
        "start" => vec!["start".into()],
        _ => return Err(AppError::BadRequest(format!("unsupported action: {action}"))),
    };

    let job_id = spawn_compose_job(
        &state,
        name.clone(),
        action.to_string(),
        dir,
        compose_file,
        args,
    )
    .await;

    record_audit(
        &state,
        &user.username,
        "docker",
        &format!("stack_{action}"),
        &name,
        &json!({ "job_id": job_id }),
        "ok",
        None,
    )
    .await;

    Ok(Json(json!({ "job_id": job_id })))
}

pub async fn get_stack_job(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(job_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let guard = state.stack_jobs.lock().await;
    let job = guard
        .get(&job_id)
        .cloned()
        .ok_or_else(|| AppError::NotFound(format!("stack job '{job_id}' not found")))?;
    Ok(Json(job))
}

#[derive(Debug, Deserialize)]
pub struct LogsQuery {
    #[serde(default = "default_tail")]
    pub tail: usize,
    pub service: Option<String>,
}
fn default_tail() -> usize {
    200
}

pub async fn get_stack_logs(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(name): Path<String>,
    Query(q): Query<LogsQuery>,
) -> Result<impl IntoResponse, AppError> {
    validate_stack_name(&name)?;
    let dir = state.config.stacks_dir.join(&name);
    let compose_file = find_compose_file(&dir).ok_or_else(|| {
        AppError::NotFound(format!("compose file not found for stack '{name}'"))
    })?;
    let tail = q.tail.clamp(10, 1000).to_string();

    let mut cmd = Command::new("docker");
    cmd.arg("compose")
        .arg("-f")
        .arg(dir.join(&compose_file))
        .arg("--project-directory")
        .arg(&dir)
        .args(["logs", "--tail", &tail, "--no-color"]);
    if let Some(svc) = q.service.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        validate_stack_name(svc)?;
        cmd.arg(svc);
    }

    let out = tokio::time::timeout(Duration::from_secs(10), cmd.output())
        .await
        .map_err(|_| AppError::Upstream("docker compose logs timed out".to_string()))?
        .map_err(|e| AppError::Upstream(format!("docker compose logs failed: {e}")))?;

    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    let err_text = String::from_utf8_lossy(&out.stderr);
    if !err_text.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&err_text);
    }

    Ok(Json(json!({ "logs": text })))
}

#[derive(Debug, Deserialize)]
pub struct DeleteStackPayload {
    pub confirm_name: String,
    #[serde(default)]
    pub remove_files: bool,
}

pub async fn delete_stack(
    user: AuthUser,
    State(state): State<AppState>,
    Path(name): Path<String>,
    Json(payload): Json<DeleteStackPayload>,
) -> Result<impl IntoResponse, AppError> {
    ensure_docker_writes(&state).await?;
    validate_stack_name(&name)?;
    if name == "he-desk" {
        return Err(AppError::BadRequest(
            "cannot delete he-desk stack from itself".to_string(),
        ));
    }
    if payload.confirm_name.trim() != name {
        return Err(AppError::BadRequest(
            "confirm_name does not match stack name".to_string(),
        ));
    }
    let dir = state.config.stacks_dir.join(&name);
    if !dir.is_dir() {
        return Err(AppError::NotFound(format!("stack '{name}' not found")));
    }

    if let Some(compose_file) = find_compose_file(&dir) {
        let out = tokio::time::timeout(
            Duration::from_secs(60),
            Command::new("docker")
                .arg("compose")
                .arg("-f")
                .arg(dir.join(&compose_file))
                .arg("--project-directory")
                .arg(&dir)
                .arg("down")
                .output(),
        )
        .await
        .map_err(|_| AppError::Upstream("docker compose down timed out".to_string()))?
        .map_err(|e| AppError::Upstream(format!("docker compose down failed: {e}")))?;

        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(AppError::Upstream(format!(
                "docker compose down failed: {err}"
            )));
        }
    }

    if payload.remove_files {
        tokio::fs::remove_dir_all(&dir)
            .await
            .map_err(|e| AppError::Internal(format!("remove stack directory failed: {e}")))?;
    }

    record_audit(
        &state,
        &user.username,
        "docker",
        "stack_delete",
        &name,
        &json!({ "remove_files": payload.remove_files }),
        "ok",
        None,
    )
    .await;

    Ok(Json(json!({ "ok": true })))
}

fn validate_container_id(id: &str) -> Result<(), AppError> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(AppError::BadRequest("invalid container id or name".to_string()));
    }
    Ok(())
}

pub async fn container_action(
    user: AuthUser,
    State(state): State<AppState>,
    Path((id, action)): Path<(String, String)>,
) -> Result<impl IntoResponse, AppError> {
    ensure_docker_writes(&state).await?;
    validate_container_id(&id)?;
    if !matches!(action.as_str(), "start" | "stop" | "restart") {
        return Err(AppError::BadRequest(format!("unsupported container action: {action}")));
    }

    // Self-protection: prevent stopping he-desk
    if action == "stop" {
        let containers = list_docker_containers().await.unwrap_or_default();
        if containers
            .iter()
            .any(|c| (c.id == id || c.name == id) && c.name == "he-desk")
        {
            return Err(AppError::BadRequest(
                "cannot stop he-desk container from itself".to_string(),
            ));
        }
    }

    let out = tokio::time::timeout(
        Duration::from_secs(30),
        Command::new("docker").args([&action, &id]).output(),
    )
    .await
    .map_err(|_| AppError::Upstream(format!("docker {action} timed out")))?
    .map_err(|e| AppError::Upstream(format!("docker {action} failed: {e}")))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        record_audit(
            &state,
            &user.username,
            "docker",
            &format!("container_{action}"),
            &id,
            &json!({}),
            "error",
            Some(&err),
        )
        .await;
        return Err(AppError::Upstream(format!("docker {action} failed: {err}")));
    }

    record_audit(
        &state,
        &user.username,
        "docker",
        &format!("container_{action}"),
        &id,
        &json!({}),
        "ok",
        None,
    )
    .await;

    Ok(Json(json!({ "ok": true })))
}

pub async fn container_logs(
    _user: AuthUser,
    Path(id): Path<String>,
    Query(q): Query<LogsQuery>,
) -> Result<impl IntoResponse, AppError> {
    validate_container_id(&id)?;
    let tail = q.tail.clamp(10, 1000).to_string();
    let out = tokio::time::timeout(
        Duration::from_secs(10),
        Command::new("docker")
            .args(["logs", "--tail", &tail, &id])
            .output(),
    )
    .await
    .map_err(|_| AppError::Upstream("docker logs timed out".to_string()))?
    .map_err(|e| AppError::Upstream(format!("docker logs failed: {e}")))?;

    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    let err_text = String::from_utf8_lossy(&out.stderr);
    if !err_text.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&err_text);
    }

    Ok(Json(json!({ "logs": text })))
}

pub async fn docker_stats(
    _user: AuthUser,
) -> Result<impl IntoResponse, AppError> {
    let out = tokio::time::timeout(
        Duration::from_secs(6),
        Command::new("docker")
            .args(["stats", "--no-stream", "--format", "{{json .}}"])
            .output(),
    )
    .await
    .map_err(|_| AppError::Upstream("docker stats timed out".to_string()))?
    .map_err(|e| AppError::Upstream(format!("docker stats failed: {e}")))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(AppError::Upstream(format!("docker stats error: {err}")));
    }

    let mut stats = serde_json::Map::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
            let name = v.get("Name").and_then(|x| x.as_str()).unwrap_or("");
            if !name.is_empty() {
                stats.insert(
                    name.to_string(),
                    json!({
                        "cpu": v.get("CPUPerc").and_then(|x| x.as_str()).unwrap_or(""),
                        "mem_usage": v.get("MemUsage").and_then(|x| x.as_str()).unwrap_or(""),
                        "mem_perc": v.get("MemPerc").and_then(|x| x.as_str()).unwrap_or(""),
                        "net_io": v.get("NetIO").and_then(|x| x.as_str()).unwrap_or(""),
                    }),
                );
            }
        }
    }

    Ok(Json(json!({ "stats": Value::Object(stats) })))
}

pub async fn test_docker_connection() -> Result<Value, AppError> {
    let out = tokio::time::timeout(
        Duration::from_secs(5),
        Command::new("docker")
            .args(["version", "--format", "{{json .}}"])
            .output(),
    )
    .await
    .map_err(|_| AppError::Upstream("docker version timed out".to_string()))?
    .map_err(|e| AppError::Upstream(format!("docker CLI failed: {e}")))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(AppError::Upstream(format!("docker daemon unreachable: {err}")));
    }

    let parsed: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|_| json!({}));
    let server_ver = parsed
        .get("Server")
        .and_then(|s| s.get("Version"))
        .and_then(|v| v.as_str())
        .unwrap_or("unknown");
    Ok(json!({
        "ok": true,
        "server_version": server_ver,
        "message": format!("Docker Engine {server_ver} connected"),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_stack_name_enforces_safe_identifiers() {
        assert!(validate_stack_name("he-desk").is_ok());
        assert!(validate_stack_name("nginx-proxy-manager").is_ok());
        assert!(validate_stack_name("my_app.v2").is_ok());
        assert!(validate_stack_name("").is_err());
        assert!(validate_stack_name(".").is_err());
        assert!(validate_stack_name("..").is_err());
        assert!(validate_stack_name("../etc").is_err());
        assert!(validate_stack_name("foo/bar").is_err());
        assert!(validate_stack_name("UpperCase").is_err());
        assert!(validate_stack_name("-leading").is_err());
    }

    #[test]
    fn find_compose_file_respects_priority() {
        let uniq = format!("hedesk-test-{}", generate_uuid_v4());
        let dir = std::env::temp_dir().join(uniq);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("docker-compose.yml"), "services: {}\n").unwrap();
        assert_eq!(
            find_compose_file(&dir).as_deref(),
            Some("docker-compose.yml")
        );
        std::fs::write(dir.join("compose.yaml"), "services: {}\n").unwrap();
        assert_eq!(find_compose_file(&dir).as_deref(), Some("compose.yaml"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
