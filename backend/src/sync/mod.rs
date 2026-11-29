use crate::{
    adapters::{
        he_manager::{HeManagerAdapter, HeMediaDto},
        mangafinder::MangaFinderAdapter,
    },
    config::{load_runtime_settings, AppConfig, RuntimeSettings},
    matching::{
        canonical_source_key_from_provider, canonical_source_key_from_url, normalize_title_core,
        reconcile_all,
    },
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::Arc,
    time::Duration,
};
use tokio::sync::{broadcast, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncEvent {
    pub event_type: String,
    pub source: String,
    pub tier: String,
    pub message: String,
    pub timestamp: String,
}

pub struct SyncCoordinator {
    pub pool: SqlitePool,
    pub app_cfg: AppConfig,
    pub he: Arc<HeManagerAdapter>,
    pub mf: Arc<MangaFinderAdapter>,
    pub events_tx: broadcast::Sender<SyncEvent>,
    tier1_lock: Mutex<()>,
    tier2_lock: Mutex<()>,
    tier3_lock: Mutex<()>,
}

impl SyncCoordinator {
    pub fn new(
        pool: SqlitePool,
        app_cfg: AppConfig,
        he: Arc<HeManagerAdapter>,
        mf: Arc<MangaFinderAdapter>,
    ) -> Arc<Self> {
        let (events_tx, _) = broadcast::channel(64);
        Arc::new(Self {
            pool,
            app_cfg,
            he,
            mf,
            events_tx,
            tier1_lock: Mutex::new(()),
            tier2_lock: Mutex::new(()),
            tier3_lock: Mutex::new(()),
        })
    }

    pub fn spawn_scheduler(self: &Arc<Self>) {
        let coord = Arc::clone(self);
        tokio::spawn(async move {
            // Initial bootstrap sync (Tier 2 structural + Tier 1 delta)
            tokio::time::sleep(Duration::from_secs(2)).await;
            coord.run_tier2().await;
            coord.run_tier1().await;

            let mut tier1_interval = tokio::time::interval(Duration::from_secs(180));
            let mut tier2_interval = tokio::time::interval(Duration::from_secs(1800));
            let mut tier3_interval = tokio::time::interval(Duration::from_secs(21600));
            tier1_interval.tick().await;
            tier2_interval.tick().await;
            tier3_interval.tick().await;

            loop {
                tokio::select! {
                    _ = tier1_interval.tick() => {
                        coord.run_tier1().await;
                    }
                    _ = tier2_interval.tick() => {
                        coord.run_tier2().await;
                    }
                    _ = tier3_interval.tick() => {
                        coord.run_tier3().await;
                    }
                }
            }
        });
    }

    fn emit(&self, event_type: &str, source: &str, tier: &str, message: &str) {
        let _ = self.events_tx.send(SyncEvent {
            event_type: event_type.to_string(),
            source: source.to_string(),
            tier: tier.to_string(),
            message: message.to_string(),
            timestamp: Utc::now().to_rfc3339(),
        });
    }

    pub async fn trigger_tier(&self, tier: &str) -> Result<(), String> {
        match tier {
            "tier1" => {
                self.run_tier1().await;
                Ok(())
            }
            "tier2" => {
                self.run_tier2().await;
                Ok(())
            }
            "tier3" => {
                self.run_tier3().await;
                Ok(())
            }
            "all" => {
                self.run_tier2().await;
                self.run_tier1().await;
                Ok(())
            }
            other => Err(format!("unknown sync tier: {other}")),
        }
    }

    pub async fn run_tier1(&self) {
        let _guard = self.tier1_lock.lock().await;
        let Ok(cfg) = load_runtime_settings(&self.pool, &self.app_cfg).await else {
            return;
        };
        self.emit("sync_started", "all", "tier1", "Tier 1 incremental sync started");

        let mut need_mf_tier2 = false;
        if !cfg.mangafinder_url.is_empty() {
            match self.sync_mangafinder_tier1(&cfg).await {
                Ok(trigger_t2) => {
                    need_mf_tier2 = trigger_t2;
                }
                Err(err) => {
                    tracing::warn!(error = %err, "mangafinder tier1 sync failed");
                    let _ = mark_source_error(&self.pool, "mangafinder", &err).await;
                }
            }
        }

        if HeManagerAdapter::is_configured(&cfg) {
            if let Err(err) = self.sync_he_manager_tier1(&cfg).await {
                tracing::warn!(error = %err, "he-manager tier1 sync failed");
                let _ = mark_source_error(&self.pool, "he_manager", &err).await;
            }
        } else {
            let _ = mark_source_idle(&self.pool, "he_manager", "credentials not configured").await;
        }

        drop(_guard);
        if need_mf_tier2 {
            self.run_tier2().await;
            return;
        }

        if let Err(err) = post_sync_pipeline(&self.pool).await {
            tracing::error!(error = %err, "post-sync pipeline failed");
        }
        self.emit("data_updated", "all", "tier1", "Tier 1 incremental sync completed");
    }

    pub async fn run_tier2(&self) {
        let _guard = self.tier2_lock.lock().await;
        let Ok(cfg) = load_runtime_settings(&self.pool, &self.app_cfg).await else {
            return;
        };
        self.emit("sync_started", "all", "tier2", "Tier 2 catalog sync started");

        if !cfg.mangafinder_url.is_empty() {
            if let Err(err) = self.sync_mangafinder_tier2(&cfg).await {
                tracing::warn!(error = %err, "mangafinder tier2 sync failed");
                let _ = mark_source_error(&self.pool, "mangafinder", &err).await;
            }
        }

        if HeManagerAdapter::is_configured(&cfg) {
            if let Err(err) = self.sync_he_manager_tier2(&cfg).await {
                tracing::warn!(error = %err, "he-manager tier2 sync failed");
                let _ = mark_source_error(&self.pool, "he_manager", &err).await;
            }
        }

        if let Err(err) = post_sync_pipeline(&self.pool).await {
            tracing::error!(error = %err, "post-sync pipeline failed");
        }
        self.emit("data_updated", "all", "tier2", "Tier 2 catalog sync completed");
    }

    pub async fn run_tier3(&self) {
        let _guard = self.tier3_lock.lock().await;
        let Ok(cfg) = load_runtime_settings(&self.pool, &self.app_cfg).await else {
            return;
        };
        self.emit("sync_started", "he_manager", "tier3", "Tier 3 full reconciliation started");

        if HeManagerAdapter::is_configured(&cfg) {
            if let Err(err) = self.sync_he_manager_tier3(&cfg).await {
                tracing::warn!(error = %err, "he-manager tier3 sync failed");
                let _ = mark_source_error(&self.pool, "he_manager", &err).await;
            }
        }

        drop(_guard);
        self.run_tier2().await;
    }

    async fn sync_mangafinder_tier1(&self, cfg: &RuntimeSettings) -> Result<bool, String> {
        let now = Utc::now().to_rfc3339();
        let base = &cfg.mangafinder_url;

        let events = self
            .mf
            .discovery_inbox(base, "all", 250, 0)
            .await
            .map_err(|e| e.to_string())?;
        for ev in &events {
            sqlx::query(
                "INSERT INTO mf_discovery_events (id, author_id, author_name, group_id, work_id, provider, external_id, event_type, title, cover_url, state, created_at, read_at, synced_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT(id) DO UPDATE SET
                    author_name = excluded.author_name,
                    group_id = excluded.group_id,
                    work_id = excluded.work_id,
                    title = excluded.title,
                    cover_url = excluded.cover_url,
                    state = excluded.state,
                    read_at = excluded.read_at,
                    synced_at = excluded.synced_at",
            )
            .bind(ev.id)
            .bind(ev.author_id)
            .bind(&ev.author_name)
            .bind(ev.group_id)
            .bind(ev.work_id)
            .bind(&ev.provider)
            .bind(&ev.external_id)
            .bind(&ev.event_type)
            .bind(&ev.title)
            .bind(&ev.cover_url)
            .bind(&ev.state)
            .bind(&ev.created_at)
            .bind(&ev.read_at)
            .bind(&now)
            .execute(&self.pool)
            .await
            .map_err(|e| e.to_string())?;
        }

        let ops = self
            .mf
            .catalog_operations(base, 30)
            .await
            .map_err(|e| e.to_string())?;
        let max_op_id = ops.iter().map(|o| o.id).max().unwrap_or(0);
        let prev_op_id: i64 = sqlx::query_scalar(
            "SELECT mf_last_op_id FROM sync_state WHERE source = 'mangafinder'",
        )
        .fetch_one(&self.pool)
        .await
        .unwrap_or(0);

        let group_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM mf_work_groups")
            .fetch_one(&self.pool)
            .await
            .unwrap_or(0);
        let need_tier2 = group_count == 0 || (max_op_id > prev_op_id && prev_op_id > 0);

        let signals = self
            .mf
            .social_radar(base, 200)
            .await
            .map_err(|e| e.to_string())?;
        for sig in &signals {
            let sig_title = if sig.title.trim().is_empty() {
                format!(
                    "{} {}",
                    sig.kind,
                    sig.event_code.as_deref().unwrap_or("")
                )
                .trim()
                .to_string()
            } else {
                sig.title.clone()
            };
            sqlx::query(
                "INSERT INTO mf_social_signals (id, author_id, author_name, kind, title, event_code, booth, release_date, store_urls_json, confidence, status, is_read, evidence_json, counter_evidence_json, missing_information_json, planned_release_id, linked_group_id, posts_json, created_at, updated_at, synced_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)
                 ON CONFLICT(id) DO UPDATE SET
                    author_name = excluded.author_name,
                    kind = excluded.kind,
                    title = excluded.title,
                    event_code = excluded.event_code,
                    booth = excluded.booth,
                    release_date = excluded.release_date,
                    store_urls_json = excluded.store_urls_json,
                    confidence = excluded.confidence,
                    status = excluded.status,
                    is_read = excluded.is_read,
                    evidence_json = excluded.evidence_json,
                    counter_evidence_json = excluded.counter_evidence_json,
                    missing_information_json = excluded.missing_information_json,
                    planned_release_id = excluded.planned_release_id,
                    linked_group_id = excluded.linked_group_id,
                    posts_json = excluded.posts_json,
                    updated_at = excluded.updated_at,
                    synced_at = excluded.synced_at",
            )
            .bind(sig.id)
            .bind(sig.author_id)
            .bind(&sig.author_name)
            .bind(&sig.kind)
            .bind(&sig_title)
            .bind(&sig.event_code)
            .bind(&sig.booth)
            .bind(&sig.release_date)
            .bind(serde_json::to_string(&sig.store_urls).unwrap_or_else(|_| "[]".to_string()))
            .bind(sig.confidence)
            .bind(&sig.status)
            .bind(if sig.is_read { 1 } else { 0 })
            .bind(serde_json::to_string(&sig.evidence).unwrap_or_else(|_| "[]".to_string()))
            .bind(serde_json::to_string(&sig.counter_evidence).unwrap_or_else(|_| "[]".to_string()))
            .bind(serde_json::to_string(&sig.missing_information).unwrap_or_else(|_| "[]".to_string()))
            .bind(sig.planned_release_id)
            .bind(sig.linked_group_id)
            .bind(serde_json::to_string(&sig.posts).unwrap_or_else(|_| "[]".to_string()))
            .bind(&sig.created_at)
            .bind(&sig.updated_at)
            .bind(&now)
            .execute(&self.pool)
            .await
            .map_err(|e| e.to_string())?;
        }

        let activities = self
            .mf
            .social_activity(base, 300)
            .await
            .map_err(|e| e.to_string())?;
        for act in &activities {
            sqlx::query(
                "INSERT INTO mf_social_activities (id, author_id, author_name, category, headline, summary, importance, confidence, is_read, started_at, ended_at, posts_json, synced_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT(id) DO UPDATE SET
                    author_name = excluded.author_name,
                    category = excluded.category,
                    headline = excluded.headline,
                    summary = excluded.summary,
                    importance = excluded.importance,
                    confidence = excluded.confidence,
                    is_read = excluded.is_read,
                    started_at = excluded.started_at,
                    ended_at = excluded.ended_at,
                    posts_json = excluded.posts_json,
                    synced_at = excluded.synced_at",
            )
            .bind(act.id)
            .bind(act.author_id)
            .bind(&act.author_name)
            .bind(&act.category)
            .bind(&act.headline)
            .bind(&act.summary)
            .bind(&act.importance)
            .bind(act.confidence)
            .bind(if act.is_read { 1 } else { 0 })
            .bind(&act.started_at)
            .bind(&act.ended_at)
            .bind(serde_json::to_string(&act.posts).unwrap_or_else(|_| "[]".to_string()))
            .bind(&now)
            .execute(&self.pool)
            .await
            .map_err(|e| e.to_string())?;
        }

        let planned = self
            .mf
            .planned_releases(base, true, 300)
            .await
            .map_err(|e| e.to_string())?;
        for pr in &planned {
            sqlx::query(
                "INSERT INTO mf_planned_releases (id, author_id, author_name, title, status, release_date, event_code, booth, linked_group_id, suggested_group_id, signal_count, created_at, updated_at, synced_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT(id) DO UPDATE SET
                    author_name = excluded.author_name,
                    title = excluded.title,
                    status = excluded.status,
                    release_date = excluded.release_date,
                    event_code = excluded.event_code,
                    booth = excluded.booth,
                    linked_group_id = excluded.linked_group_id,
                    suggested_group_id = excluded.suggested_group_id,
                    signal_count = excluded.signal_count,
                    updated_at = excluded.updated_at,
                    synced_at = excluded.synced_at",
            )
            .bind(pr.id)
            .bind(pr.author_id)
            .bind(&pr.author_name)
            .bind(&pr.title)
            .bind(&pr.status)
            .bind(&pr.release_date)
            .bind(&pr.event_code)
            .bind(&pr.booth)
            .bind(pr.linked_group_id)
            .bind(pr.suggested_group_id)
            .bind(pr.signal_count)
            .bind(&pr.created_at)
            .bind(&pr.updated_at)
            .bind(&now)
            .execute(&self.pool)
            .await
            .map_err(|e| e.to_string())?;
        }

        let dash = self.mf.dashboard(base, 30).await.unwrap_or_default();
        let social_st = self.mf.social_status(base).await.unwrap_or_default();
        let jobs = self.mf.list_jobs(base, 50).await.unwrap_or_default();

        sqlx::query(
            "INSERT INTO mf_dashboard_snapshot (id, payload_json, social_status_json, jobs_json, updated_at)
             VALUES (1, ?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET
                payload_json = excluded.payload_json,
                social_status_json = excluded.social_status_json,
                jobs_json = excluded.jobs_json,
                updated_at = excluded.updated_at",
        )
        .bind(serde_json::to_string(&dash).unwrap_or_else(|_| "{}".to_string()))
        .bind(serde_json::to_string(&social_st).unwrap_or_else(|_| "{}".to_string()))
        .bind(serde_json::to_string(&jobs).unwrap_or_else(|_| "[]".to_string()))
        .bind(&now)
        .execute(&self.pool)
        .await
        .map_err(|e| e.to_string())?;

        let max_event_id = events.iter().map(|e| e.id).max().unwrap_or(0);
        sqlx::query(
            "UPDATE sync_state SET
                status = 'ok',
                last_tier1_at = ?1,
                last_success_at = ?1,
                last_error = NULL,
                mf_last_event_id = MAX(mf_last_event_id, ?2),
                mf_last_op_id = MAX(mf_last_op_id, ?3)
             WHERE source = 'mangafinder'",
        )
        .bind(&now)
        .bind(max_event_id)
        .bind(max_op_id)
        .execute(&self.pool)
        .await
        .map_err(|e| e.to_string())?;

        Ok(need_tier2)
    }

    async fn sync_mangafinder_tier2(&self, cfg: &RuntimeSettings) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let base = &cfg.mangafinder_url;

        let authors = self.mf.list_authors(base).await.map_err(|e| e.to_string())?;
        let groups_api = self
            .mf
            .list_work_groups(base)
            .await
            .map_err(|e| e.to_string())?;
        let backup = self
            .mf
            .backup_catalog(base)
            .await
            .map_err(|e| e.to_string())?;

        let mut group_api_map = HashMap::with_capacity(groups_api.len());
        for g in groups_api {
            group_api_map.insert(g.id, g);
        }

        let mut work_to_group = HashMap::<i64, i64>::new();
        for bg in &backup.work_groups {
            for wid in &bg.member_work_ids {
                work_to_group.insert(*wid, bg.id);
            }
        }

        let mut tx = self.pool.begin().await.map_err(|e| e.to_string())?;

        sqlx::query("DELETE FROM mf_authors")
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        for a in &authors {
            sqlx::query(
                "INSERT INTO mf_authors (id, name, aliases_json, circle_names_json, provider_query_names_json, identity_note, avatar_url, x_handle, x_display_name, x_last_synced_at, x_sync_error, work_count, created_at, last_checked_at, synced_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            )
            .bind(a.id)
            .bind(&a.name)
            .bind(serde_json::to_string(&a.aliases).unwrap_or_else(|_| "[]".to_string()))
            .bind(serde_json::to_string(&a.circle_names).unwrap_or_else(|_| "[]".to_string()))
            .bind(serde_json::to_string(&a.provider_query_names).unwrap_or_else(|_| "{}".to_string()))
            .bind(&a.identity_note)
            .bind(&a.avatar_url)
            .bind(&a.x_handle)
            .bind(&a.x_display_name)
            .bind(&a.x_last_synced_at)
            .bind(&a.x_sync_error)
            .bind(a.work_count)
            .bind(&a.created_at)
            .bind(&a.last_checked_at)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        }

        sqlx::query("DELETE FROM mf_work_groups")
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        for bg in &backup.work_groups {
            let api_g = group_api_map.get(&bg.id);
            let title = api_g
                .map(|g| g.title.clone())
                .unwrap_or_else(|| bg.title.clone());
            let cover_url = api_g
                .and_then(|g| g.cover_url.clone())
                .or_else(|| bg.cover_url.clone());
            let providers = api_g
                .map(|g| g.providers.clone())
                .unwrap_or_default();
            let author_ids: Vec<i64> = api_g
                .map(|g| g.authors.iter().map(|a| a.id).collect())
                .unwrap_or_default();
            let edition_count = api_g
                .map(|g| g.edition_count)
                .unwrap_or(bg.member_work_ids.len() as i64);
            let first_source_at = api_g.and_then(|g| g.first_source_at.clone());
            let latest_source_at = api_g.and_then(|g| g.latest_source_at.clone());
            let norm_title = normalize_title_core(&title);

            sqlx::query(
                "INSERT INTO mf_work_groups (id, title, normalized_title, description, cover_url, status, year, language, tags_json, providers_json, author_ids_json, member_work_ids_json, edition_count, first_source_at, latest_source_at, created_at, updated_at, synced_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            )
            .bind(bg.id)
            .bind(&title)
            .bind(&norm_title)
            .bind(api_g.and_then(|g| g.description.clone()).or_else(|| bg.description.clone()))
            .bind(&cover_url)
            .bind(api_g.and_then(|g| g.status.clone()).or_else(|| bg.status.clone()))
            .bind(api_g.and_then(|g| g.year).or(bg.year))
            .bind(api_g.and_then(|g| g.language.clone()).or_else(|| bg.language.clone()))
            .bind(serde_json::to_string(api_g.map(|g| &g.tags).unwrap_or(&bg.tags)).unwrap_or_else(|_| "[]".to_string()))
            .bind(serde_json::to_string(&providers).unwrap_or_else(|_| "[]".to_string()))
            .bind(serde_json::to_string(&author_ids).unwrap_or_else(|_| "[]".to_string()))
            .bind(serde_json::to_string(&bg.member_work_ids).unwrap_or_else(|_| "[]".to_string()))
            .bind(edition_count)
            .bind(&first_source_at)
            .bind(&latest_source_at)
            .bind(&bg.created_at)
            .bind(&bg.updated_at)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        }

        sqlx::query("DELETE FROM mf_works")
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        sqlx::query("DELETE FROM mf_work_sources")
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;

        for w in &backup.works {
            let gid = work_to_group.get(&w.id).copied();
            let norm = normalize_title_core(&w.title);
            sqlx::query(
                "INSERT INTO mf_works (id, group_id, title, normalized_title, cover_url, status, year, language, tags_json, author_ids_json, created_at, updated_at, synced_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            )
            .bind(w.id)
            .bind(gid)
            .bind(&w.title)
            .bind(&norm)
            .bind(&w.cover_url)
            .bind(&w.status)
            .bind(w.year)
            .bind(&w.language)
            .bind(serde_json::to_string(&w.tags).unwrap_or_else(|_| "[]".to_string()))
            .bind(serde_json::to_string(&w.author_ids).unwrap_or_else(|_| "[]".to_string()))
            .bind(&w.created_at)
            .bind(&w.updated_at)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;

            for s in &w.sources {
                let skey = canonical_source_key_from_provider(&s.provider, &s.external_id)
                    .or_else(|| s.source_url.as_deref().and_then(canonical_source_key_from_url));
                sqlx::query(
                    "INSERT INTO mf_work_sources (work_id, group_id, provider, external_id, source_url, canonical_source_key, source_updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                     ON CONFLICT(work_id, provider, external_id) DO UPDATE SET
                        group_id = excluded.group_id,
                        source_url = excluded.source_url,
                        canonical_source_key = excluded.canonical_source_key,
                        source_updated_at = excluded.source_updated_at",
                )
                .bind(w.id)
                .bind(gid)
                .bind(&s.provider)
                .bind(&s.external_id)
                .bind(&s.source_url)
                .bind(&skey)
                .bind(&s.source_updated_at)
                .execute(&mut *tx)
                .await
                .map_err(|e| e.to_string())?;
            }
        }

        sqlx::query("DELETE FROM mf_series")
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        for sr in &backup.series {
            sqlx::query(
                "INSERT INTO mf_series (id, title, members_json, missing_volumes_json, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(sr.id)
            .bind(&sr.title)
            .bind(serde_json::to_string(&sr.members).unwrap_or_else(|_| "[]".to_string()))
            .bind(serde_json::to_string(&sr.missing_volumes).unwrap_or_else(|_| "[]".to_string()))
            .bind(&sr.created_at)
            .bind(&sr.updated_at)
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        }

        tx.commit().await.map_err(|e| e.to_string())?;

        // Fetch author digests sequentially (small author count)
        for a in &authors {
            if let Ok(Some(digest)) = self.mf.author_digest(base, a.id).await {
                let _ = sqlx::query(
                    "INSERT INTO mf_author_digests (author_id, digest_id, author_name, period_type, period_start, period_end, summary, highlights_json, uncertainties_json, evidence_posts_json, generated_by, model, error, updated_at, synced_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                     ON CONFLICT(author_id) DO UPDATE SET
                        digest_id = excluded.digest_id,
                        author_name = excluded.author_name,
                        period_type = excluded.period_type,
                        period_start = excluded.period_start,
                        period_end = excluded.period_end,
                        summary = excluded.summary,
                        highlights_json = excluded.highlights_json,
                        uncertainties_json = excluded.uncertainties_json,
                        evidence_posts_json = excluded.evidence_posts_json,
                        generated_by = excluded.generated_by,
                        model = excluded.model,
                        error = excluded.error,
                        updated_at = excluded.updated_at,
                        synced_at = excluded.synced_at",
                )
                .bind(a.id)
                .bind(digest.id)
                .bind(&digest.author_name)
                .bind(&digest.period_type)
                .bind(&digest.period_start)
                .bind(&digest.period_end)
                .bind(&digest.summary)
                .bind(serde_json::to_string(&digest.highlights).unwrap_or_else(|_| "[]".to_string()))
                .bind(serde_json::to_string(&digest.uncertainties).unwrap_or_else(|_| "[]".to_string()))
                .bind(serde_json::to_string(&digest.evidence_posts).unwrap_or_else(|_| "[]".to_string()))
                .bind(&digest.generated_by)
                .bind(&digest.model)
                .bind(&digest.error)
                .bind(&digest.updated_at)
                .bind(&now)
                .execute(&self.pool)
                .await;
            }
        }

        sqlx::query(
            "UPDATE sync_state SET status = 'ok', last_tier2_at = ?1, last_success_at = ?1, last_error = NULL WHERE source = 'mangafinder'",
        )
        .bind(&now)
        .execute(&self.pool)
        .await
        .map_err(|e| e.to_string())?;

        Ok(())
    }

    async fn sync_he_manager_tier1(&self, cfg: &RuntimeSettings) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let prev_max_id: i64 = sqlx::query_scalar(
            "SELECT he_max_media_id FROM sync_state WHERE source = 'he_manager'",
        )
        .fetch_one(&self.pool)
        .await
        .unwrap_or(0);

        let mut offset = 0usize;
        let mut new_max_id = prev_max_id;
        loop {
            let (items, _total) = self
                .he
                .list_media(cfg, "date", 200, offset, false)
                .await
                .map_err(|e| e.to_string())?;
            if items.is_empty() {
                break;
            }
            let mut hit_watermark = false;
            for item in &items {
                if item.id > new_max_id {
                    new_max_id = item.id;
                }
                if prev_max_id > 0 && item.id <= prev_max_id {
                    hit_watermark = true;
                    break;
                }
                upsert_he_media(&self.pool, item, &now)
                    .await
                    .map_err(|e| e.to_string())?;
            }
            if hit_watermark || items.len() < 200 {
                break;
            }
            offset += 200;
            if offset > 50_000 {
                break;
            }
        }

        // Capture recent reading/watching progress
        if let Ok((opened_items, _)) = self.he.list_media(cfg, "opened", 60, 0, false).await {
            for item in &opened_items {
                upsert_he_media(&self.pool, item, &now)
                    .await
                    .map_err(|e| e.to_string())?;
            }
        }

        let overview = self
            .he
            .stats_overview(cfg)
            .await
            .unwrap_or_else(|_| serde_json::json!({}));
        let dedup = self
            .he
            .dedup_summary(cfg)
            .await
            .ok()
            .flatten()
            .unwrap_or_else(|| serde_json::json!({}));
        let auto_sync_st = self
            .he
            .auto_sync_status(cfg)
            .await
            .ok()
            .flatten()
            .unwrap_or_else(|| serde_json::json!({}));

        sqlx::query(
            "INSERT INTO he_stats_snapshot (id, overview_json, dedup_summary_json, auto_sync_status_json, updated_at)
             VALUES (1, ?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET
                overview_json = excluded.overview_json,
                dedup_summary_json = excluded.dedup_summary_json,
                auto_sync_status_json = excluded.auto_sync_status_json,
                updated_at = excluded.updated_at",
        )
        .bind(serde_json::to_string(&overview).unwrap_or_else(|_| "{}".to_string()))
        .bind(serde_json::to_string(&dedup).unwrap_or_else(|_| "{}".to_string()))
        .bind(serde_json::to_string(&auto_sync_st).unwrap_or_else(|_| "{}".to_string()))
        .bind(&now)
        .execute(&self.pool)
        .await
        .map_err(|e| e.to_string())?;

        if let Ok(Some(logs)) = self.he.auto_sync_logs(cfg, 80).await {
            for l in logs {
                sqlx::query(
                    "INSERT INTO he_auto_sync_logs (id, source_type, source_id, action, status, synced_count, downloaded_count, failed_count, message, started_at, finished_at, duration_seconds)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                     ON CONFLICT(id) DO UPDATE SET
                        status = excluded.status,
                        synced_count = excluded.synced_count,
                        downloaded_count = excluded.downloaded_count,
                        failed_count = excluded.failed_count,
                        message = excluded.message,
                        finished_at = excluded.finished_at,
                        duration_seconds = excluded.duration_seconds",
                )
                .bind(l.id)
                .bind(&l.source_type)
                .bind(l.source_id)
                .bind(&l.action)
                .bind(&l.status)
                .bind(l.synced_count)
                .bind(l.downloaded_count)
                .bind(l.failed_count)
                .bind(&l.message)
                .bind(&l.started_at)
                .bind(&l.finished_at)
                .bind(l.duration_seconds)
                .execute(&self.pool)
                .await
                .map_err(|e| e.to_string())?;
            }
        }

        sqlx::query(
            "UPDATE sync_state SET
                status = 'ok',
                last_tier1_at = ?1,
                last_success_at = ?1,
                last_error = NULL,
                he_max_media_id = MAX(he_max_media_id, ?2)
             WHERE source = 'he_manager'",
        )
        .bind(&now)
        .bind(new_max_id)
        .execute(&self.pool)
        .await
        .map_err(|e| e.to_string())?;

        Ok(())
    }

    async fn sync_he_manager_tier2(&self, cfg: &RuntimeSettings) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let creators = self
            .he
            .list_creators(cfg)
            .await
            .map_err(|e| e.to_string())?;

        let mut tx = self.pool.begin().await.map_err(|e| e.to_string())?;
        sqlx::query("DELETE FROM he_creators")
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        for c in creators {
            sqlx::query(
                "INSERT INTO he_creators (creator_key, kind, screen_name, display_name, media_count, posts_known, posts_pending, cover_path, synced_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )
            .bind(&c.key)
            .bind(&c.kind)
            .bind(&c.screen_name)
            .bind(&c.display_name)
            .bind(c.media_count)
            .bind(c.posts_known)
            .bind(c.posts_pending)
            .bind(&c.cover_path)
            .bind(&now)
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        }
        tx.commit().await.map_err(|e| e.to_string())?;

        sqlx::query(
            "UPDATE sync_state SET status = 'ok', last_tier2_at = ?1, last_success_at = ?1, last_error = NULL WHERE source = 'he_manager'",
        )
        .bind(&now)
        .execute(&self.pool)
        .await
        .map_err(|e| e.to_string())?;

        Ok(())
    }

    async fn sync_he_manager_tier3(&self, cfg: &RuntimeSettings) -> Result<(), String> {
        let now = Utc::now().to_rfc3339();
        let mut offset = 0usize;
        let mut seen_ids = HashSet::<i64>::new();
        let mut max_id = 0i64;

        loop {
            let (items, _total) = self
                .he
                .list_media(cfg, "date", 200, offset, true)
                .await
                .map_err(|e| e.to_string())?;
            if items.is_empty() {
                break;
            }
            let count = items.len();
            for item in &items {
                seen_ids.insert(item.id);
                if item.id > max_id {
                    max_id = item.id;
                }
                upsert_he_media(&self.pool, item, &now)
                    .await
                    .map_err(|e| e.to_string())?;
            }
            if count < 200 {
                break;
            }
            offset += 200;
            if offset > 50_000 {
                break;
            }
        }

        // Soft-delete items no longer in upstream HE Manager
        let existing_ids: Vec<i64> =
            sqlx::query_scalar("SELECT id FROM he_media WHERE is_deleted = 0")
                .fetch_all(&self.pool)
                .await
                .unwrap_or_default();
        for id in existing_ids {
            if !seen_ids.contains(&id) {
                let _ = sqlx::query("UPDATE he_media SET is_deleted = 1 WHERE id = ?1")
                    .bind(id)
                    .execute(&self.pool)
                    .await;
            }
        }

        sqlx::query(
            "UPDATE sync_state SET
                status = 'ok',
                last_tier3_at = ?1,
                last_success_at = ?1,
                last_error = NULL,
                he_max_media_id = MAX(he_max_media_id, ?2)
             WHERE source = 'he_manager'",
        )
        .bind(&now)
        .bind(max_id)
        .execute(&self.pool)
        .await
        .map_err(|e| e.to_string())?;

        Ok(())
    }
}

pub async fn upsert_he_media(
    pool: &SqlitePool,
    item: &HeMediaDto,
    synced_at: &str,
) -> Result<(), sqlx::Error> {
    let skey = item
        .source_url
        .as_deref()
        .and_then(canonical_source_key_from_url);
    let norm_title = if !item.normalized_title.is_empty() {
        item.normalized_title.clone()
    } else {
        normalize_title_core(&item.title)
    };
    let tags_json = serde_json::to_string(&item.tags).unwrap_or_else(|_| "[]".to_string());

    sqlx::query(
        "INSERT INTO he_media (
            id, title, relative_path, media_type, extension, file_size, cover_path, duration, width, height, page_count,
            rating, favorite, view_status, progress, last_opened_at, source_url, source_site, canonical_source_key,
            artist, is_missing, missing_since, normalized_title, duplicate_status, tags_json, created_at, synced_at, is_deleted
         ) VALUES (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11,
            ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19,
            ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, 0
         )
         ON CONFLICT(id) DO UPDATE SET
            title = excluded.title,
            relative_path = excluded.relative_path,
            media_type = excluded.media_type,
            extension = excluded.extension,
            file_size = excluded.file_size,
            cover_path = excluded.cover_path,
            duration = excluded.duration,
            width = excluded.width,
            height = excluded.height,
            page_count = excluded.page_count,
            rating = excluded.rating,
            favorite = excluded.favorite,
            view_status = excluded.view_status,
            progress = excluded.progress,
            last_opened_at = excluded.last_opened_at,
            source_url = excluded.source_url,
            source_site = excluded.source_site,
            canonical_source_key = excluded.canonical_source_key,
            artist = excluded.artist,
            is_missing = excluded.is_missing,
            missing_since = excluded.missing_since,
            normalized_title = excluded.normalized_title,
            duplicate_status = excluded.duplicate_status,
            tags_json = excluded.tags_json,
            synced_at = excluded.synced_at,
            is_deleted = 0",
    )
    .bind(item.id)
    .bind(&item.title)
    .bind(&item.relative_path)
    .bind(&item.media_type)
    .bind(&item.extension)
    .bind(item.file_size)
    .bind(&item.cover_path)
    .bind(item.duration)
    .bind(item.width)
    .bind(item.height)
    .bind(item.page_count)
    .bind(item.rating)
    .bind(if item.favorite { 1 } else { 0 })
    .bind(&item.view_status)
    .bind(item.progress)
    .bind(&item.last_opened_at)
    .bind(&item.source_url)
    .bind(&item.source_site)
    .bind(&skey)
    .bind(&item.artist)
    .bind(if item.is_missing { 1 } else { 0 })
    .bind(&item.missing_since)
    .bind(&norm_title)
    .bind(&item.duplicate_status)
    .bind(&tags_json)
    .bind(&item.created_at)
    .bind(synced_at)
    .execute(pool)
    .await?;

    Ok(())
}

async fn mark_source_error(pool: &SqlitePool, source: &str, err: &str) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE sync_state SET status = 'error', last_error = ?1 WHERE source = ?2")
        .bind(err)
        .bind(source)
        .execute(pool)
        .await?;
    Ok(())
}

async fn mark_source_idle(pool: &SqlitePool, source: &str, note: &str) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE sync_state SET status = 'idle', last_error = ?1 WHERE source = ?2")
        .bind(note)
        .bind(source)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn post_sync_pipeline(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let _stats = reconcile_all(pool).await?;
    rebuild_feed_items(pool).await?;
    rebuild_search_fts(pool).await?;
    Ok(())
}

pub async fn rebuild_feed_items(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let author_map_rows =
        sqlx::query("SELECT id, mf_author_id FROM unified_authors WHERE mf_author_id IS NOT NULL")
            .fetch_all(pool)
            .await?;
    let mut mf_to_uid = HashMap::<i64, i64>::new();
    for r in author_map_rows {
        mf_to_uid.insert(r.get("mf_author_id"), r.get("id"));
    }

    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM feed_items")
        .execute(&mut *tx)
        .await?;

    // 1. MangaFinder Discovery Events
    let discoveries = sqlx::query(
        "SELECT id, author_id, author_name, group_id, work_id, provider, external_id, event_type, title, cover_url, state, created_at
         FROM mf_discovery_events
         ORDER BY created_at DESC, id DESC
         LIMIT 200",
    )
    .fetch_all(&mut *tx)
    .await?;
    for r in discoveries {
        let id: i64 = r.get("id");
        let author_id: i64 = r.get("author_id");
        let author_name: String = r.get("author_name");
        let group_id: Option<i64> = r.get("group_id");
        let provider: String = r.get("provider");
        let external_id: String = r.get("external_id");
        let event_type: String = r.get("event_type");
        let title: String = r.get("title");
        let cover_url: Option<String> = r.get("cover_url");
        let state: String = r.get("state");
        let created_at: String = r.get("created_at");
        let is_read = if state == "unread" { 0 } else { 1 };
        let summary = format!("{author_name} · {provider}:{external_id} ({event_type})");
        let meta = serde_json::json!({
            "provider": provider,
            "external_id": external_id,
            "event_type": event_type,
            "state": state,
            "author_name": author_name,
        });

        sqlx::query(
            "INSERT INTO feed_items (id, source, kind, importance, title, summary, occurred_at, is_read, unified_author_id, mf_author_id, mf_group_id, he_media_id, upstream_id, cover_url, metadata_json)
             VALUES (?1, 'mangafinder', 'discovery', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, ?10, ?11, ?12)",
        )
        .bind(format!("mf_disc:{id}"))
        .bind(if state == "unread" { "normal" } else { "low" })
        .bind(&title)
        .bind(&summary)
        .bind(&created_at)
        .bind(is_read)
        .bind(mf_to_uid.get(&author_id).copied())
        .bind(author_id)
        .bind(group_id)
        .bind(id.to_string())
        .bind(&cover_url)
        .bind(meta.to_string())
        .execute(&mut *tx)
        .await?;
    }

    // 2. MangaFinder Release Signals
    let signals = sqlx::query(
        "SELECT id, author_id, author_name, kind, title, event_code, booth, release_date, confidence, status, is_read, linked_group_id, created_at, updated_at
         FROM mf_social_signals
         ORDER BY updated_at DESC
         LIMIT 150",
    )
    .fetch_all(&mut *tx)
    .await?;
    for r in signals {
        let id: i64 = r.get("id");
        let author_id: i64 = r.get("author_id");
        let author_name: String = r.get("author_name");
        let sig_kind: String = r.get("kind");
        let title: String = r.get("title");
        let event_code: Option<String> = r.get("event_code");
        let booth: Option<String> = r.get("booth");
        let release_date: Option<String> = r.get("release_date");
        let confidence: f64 = r.get("confidence");
        let status: String = r.get("status");
        let is_read: i64 = r.get("is_read");
        let linked_group_id: Option<i64> = r.get("linked_group_id");
        let updated_at: String = r.get("updated_at");

        let mut parts = vec![author_name.clone(), sig_kind.clone()];
        if let Some(ec) = &event_code {
            parts.push(ec.clone());
        }
        if let Some(rd) = &release_date {
            parts.push(rd.clone());
        }
        let summary = parts.join(" · ");
        let importance = if status == "pending" { "high" } else { "normal" };
        let meta = serde_json::json!({
            "signal_kind": sig_kind,
            "status": status,
            "confidence": confidence,
            "event_code": event_code,
            "booth": booth,
            "release_date": release_date,
            "author_name": author_name,
        });

        sqlx::query(
            "INSERT INTO feed_items (id, source, kind, importance, title, summary, occurred_at, is_read, unified_author_id, mf_author_id, mf_group_id, he_media_id, upstream_id, cover_url, metadata_json)
             VALUES (?1, 'mangafinder', 'signal', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, ?10, NULL, ?11)",
        )
        .bind(format!("mf_sig:{id}"))
        .bind(importance)
        .bind(&title)
        .bind(&summary)
        .bind(&updated_at)
        .bind(is_read)
        .bind(mf_to_uid.get(&author_id).copied())
        .bind(author_id)
        .bind(linked_group_id)
        .bind(id.to_string())
        .bind(meta.to_string())
        .execute(&mut *tx)
        .await?;
    }

    // 3. MangaFinder Social Activities
    let activities = sqlx::query(
        "SELECT id, author_id, author_name, category, headline, summary, importance, is_read, ended_at
         FROM mf_social_activities
         ORDER BY ended_at DESC, id DESC
         LIMIT 200",
    )
    .fetch_all(&mut *tx)
    .await?;
    for r in activities {
        let id: i64 = r.get("id");
        let author_id: i64 = r.get("author_id");
        let author_name: String = r.get("author_name");
        let category: String = r.get("category");
        let headline: String = r.get("headline");
        let summary: String = r.get("summary");
        let importance: String = r.get("importance");
        let is_read: i64 = r.get("is_read");
        let ended_at: String = r.get("ended_at");
        let meta = serde_json::json!({
            "category": category,
            "author_name": author_name,
        });

        sqlx::query(
            "INSERT INTO feed_items (id, source, kind, importance, title, summary, occurred_at, is_read, unified_author_id, mf_author_id, mf_group_id, he_media_id, upstream_id, cover_url, metadata_json)
             VALUES (?1, 'mangafinder', 'social_activity', ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL, ?9, NULL, ?10)",
        )
        .bind(format!("mf_act:{id}"))
        .bind(&importance)
        .bind(format!("{author_name}: {headline}"))
        .bind(&summary)
        .bind(&ended_at)
        .bind(is_read)
        .bind(mf_to_uid.get(&author_id).copied())
        .bind(author_id)
        .bind(id.to_string())
        .bind(meta.to_string())
        .execute(&mut *tx)
        .await?;
    }

    // 4. HE Manager Recent Ingests (collapsed into 10-minute buckets by media_type)
    let ingests = sqlx::query(
        "SELECT id, title, media_type, artist, cover_path, created_at
         FROM he_media
         WHERE is_deleted = 0 AND is_missing = 0
         ORDER BY created_at DESC, id DESC
         LIMIT 250",
    )
    .fetch_all(&mut *tx)
    .await?;

    #[derive(Clone)]
    struct IngestItem {
        id: i64,
        title: String,
        media_type: String,
        artist: Option<String>,
        cover_path: Option<String>,
        created_at: String,
    }

    let mut buckets = BTreeMap::<(String, String), Vec<IngestItem>>::new();
    for r in ingests {
        let created_at: String = r.get("created_at");
        let media_type: String = r.get("media_type");
        // 2026-11-28T10:34:12 -> 10-minute bucket key: "2026-11-28T10:3"
        let bucket = created_at.chars().take(15).collect::<String>();
        buckets
            .entry((bucket, media_type.clone()))
            .or_default()
            .push(IngestItem {
                id: r.get("id"),
                title: r.get("title"),
                media_type,
                artist: r.get("artist"),
                cover_path: r.get("cover_path"),
                created_at,
            });
    }

    for ((bucket, media_type), items) in buckets {
        let latest = &items[0];
        let count = items.len();
        let type_label = match media_type.as_str() {
            "manga" => "漫画",
            "video" => "视频",
            "image" => "图片",
            "audio" => "音频",
            other => other,
        };
        let (title, summary, he_media_id) = if count == 1 {
            (
                latest.title.clone(),
                format!(
                    "HE Manager 入库{type_label}{}",
                    latest
                        .artist
                        .as_deref()
                        .map(|a| format!(" · {a}"))
                        .unwrap_or_default()
                ),
                Some(latest.id),
            )
        } else {
            let preview: Vec<&str> = items.iter().take(3).map(|i| i.title.as_str()).collect();
            (
                format!("HE Manager 入库 {count} 部{type_label}"),
                preview.join(" / "),
                None,
            )
        };
        let member_json: Vec<serde_json::Value> = items
            .iter()
            .take(20)
            .map(|i| {
                serde_json::json!({
                    "id": i.id,
                    "title": i.title,
                    "media_type": i.media_type,
                    "artist": i.artist,
                    "cover_path": i.cover_path,
                    "created_at": i.created_at,
                })
            })
            .collect();
        let meta = serde_json::json!({
            "media_type": media_type,
            "count": count,
            "items": member_json,
        });

        sqlx::query(
            "INSERT INTO feed_items (id, source, kind, importance, title, summary, occurred_at, is_read, unified_author_id, mf_author_id, mf_group_id, he_media_id, upstream_id, cover_url, metadata_json)
             VALUES (?1, 'he_manager', 'ingest_batch', 'normal', ?2, ?3, ?4, 1, NULL, NULL, NULL, ?5, NULL, ?6, ?7)",
        )
        .bind(format!("he_ingest:{bucket}:{media_type}"))
        .bind(&title)
        .bind(&summary)
        .bind(&latest.created_at)
        .bind(he_media_id)
        .bind(&latest.cover_path)
        .bind(meta.to_string())
        .execute(&mut *tx)
        .await?;
    }

    // 5. HE Manager Auto-Sync Logs
    let sync_logs = sqlx::query(
        "SELECT id, source_type, action, status, synced_count, downloaded_count, failed_count, message, started_at
         FROM he_auto_sync_logs
         ORDER BY started_at DESC, id DESC
         LIMIT 40",
    )
    .fetch_all(&mut *tx)
    .await?;
    for r in sync_logs {
        let id: i64 = r.get("id");
        let source_type: String = r.get("source_type");
        let action: String = r.get("action");
        let status: String = r.get("status");
        let synced: i64 = r.get("synced_count");
        let downloaded: i64 = r.get("downloaded_count");
        let failed: i64 = r.get("failed_count");
        let message: String = r.get("message");
        let started_at: String = r.get("started_at");
        let importance = if status == "error" || failed > 0 {
            "high"
        } else {
            "low"
        };
        let title = format!("HE 自动同步 ({source_type} · {action}) [{status}]");
        let summary = format!("同步 {synced} · 下载 {downloaded} · 失败 {failed} · {message}");

        sqlx::query(
            "INSERT INTO feed_items (id, source, kind, importance, title, summary, occurred_at, is_read, unified_author_id, mf_author_id, mf_group_id, he_media_id, upstream_id, cover_url, metadata_json)
             VALUES (?1, 'he_manager', 'sync_log', ?2, ?3, ?4, ?5, 1, NULL, NULL, NULL, NULL, ?6, NULL, '{}')",
        )
        .bind(format!("he_sync:{id}"))
        .bind(importance)
        .bind(&title)
        .bind(&summary)
        .bind(&started_at)
        .bind(id.to_string())
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(())
}

pub async fn rebuild_search_fts(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM search_fts")
        .execute(&mut *tx)
        .await?;

    // Index Unified Authors
    let authors = sqlx::query(
        "SELECT id, canonical_name, x_handle, aliases_json, circle_names_json FROM unified_authors",
    )
    .fetch_all(&mut *tx)
    .await?;
    for r in authors {
        let id: i64 = r.get("id");
        let name: String = r.get("canonical_name");
        let xh: Option<String> = r.get("x_handle");
        let aliases: Vec<String> =
            serde_json::from_str(r.get::<String, _>("aliases_json").as_str()).unwrap_or_default();
        let circles: Vec<String> =
            serde_json::from_str(r.get::<String, _>("circle_names_json").as_str())
                .unwrap_or_default();
        let subtitle = xh.clone().unwrap_or_default();
        let mut kw = Vec::new();
        if let Some(x) = xh {
            kw.push(x);
        }
        kw.extend(aliases);
        kw.extend(circles);

        sqlx::query(
            "INSERT INTO search_fts (entity_type, entity_id, title, subtitle, keywords) VALUES ('author', ?1, ?2, ?3, ?4)",
        )
        .bind(id.to_string())
        .bind(&name)
        .bind(&subtitle)
        .bind(kw.join(" "))
        .execute(&mut *tx)
        .await?;
    }

    // Index MangaFinder Work Groups
    let author_names_rows = sqlx::query("SELECT id, name FROM mf_authors")
        .fetch_all(&mut *tx)
        .await?;
    let mut mf_author_names = HashMap::<i64, String>::new();
    for r in author_names_rows {
        mf_author_names.insert(r.get("id"), r.get("name"));
    }

    let source_keys_rows = sqlx::query(
        "SELECT group_id, canonical_source_key FROM mf_work_sources WHERE group_id IS NOT NULL AND canonical_source_key IS NOT NULL",
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut group_keys = HashMap::<i64, Vec<String>>::new();
    for r in source_keys_rows {
        group_keys
            .entry(r.get("group_id"))
            .or_default()
            .push(r.get("canonical_source_key"));
    }

    let groups = sqlx::query(
        "SELECT id, title, tags_json, author_ids_json, providers_json FROM mf_work_groups",
    )
    .fetch_all(&mut *tx)
    .await?;
    for r in groups {
        let id: i64 = r.get("id");
        let title: String = r.get("title");
        let tags: Vec<String> =
            serde_json::from_str(r.get::<String, _>("tags_json").as_str()).unwrap_or_default();
        let aids: Vec<i64> =
            serde_json::from_str(r.get::<String, _>("author_ids_json").as_str())
                .unwrap_or_default();
        let providers: Vec<String> =
            serde_json::from_str(r.get::<String, _>("providers_json").as_str()).unwrap_or_default();
        let anames: Vec<String> = aids
            .iter()
            .filter_map(|aid| mf_author_names.get(aid).cloned())
            .collect();
        let subtitle = anames.join(", ");
        let mut kw = Vec::new();
        kw.extend(tags);
        kw.extend(providers);
        if let Some(keys) = group_keys.get(&id) {
            kw.extend(keys.clone());
        }

        sqlx::query(
            "INSERT INTO search_fts (entity_type, entity_id, title, subtitle, keywords) VALUES ('mf_group', ?1, ?2, ?3, ?4)",
        )
        .bind(id.to_string())
        .bind(&title)
        .bind(&subtitle)
        .bind(kw.join(" "))
        .execute(&mut *tx)
        .await?;
    }

    // Index HE Manager Media
    let medias = sqlx::query(
        "SELECT id, title, artist, media_type, canonical_source_key, tags_json FROM he_media WHERE is_deleted = 0",
    )
    .fetch_all(&mut *tx)
    .await?;
    for r in medias {
        let id: i64 = r.get("id");
        let title: String = r.get("title");
        let artist: String = r.get::<Option<String>, _>("artist").unwrap_or_default();
        let mtype: String = r.get("media_type");
        let skey: String = r
            .get::<Option<String>, _>("canonical_source_key")
            .unwrap_or_default();
        let tags_val: Vec<serde_json::Value> =
            serde_json::from_str(r.get::<String, _>("tags_json").as_str()).unwrap_or_default();
        let tag_names: Vec<String> = tags_val
            .iter()
            .filter_map(|t| t.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()))
            .collect();
        let kw = format!("{mtype} {skey} {}", tag_names.join(" "));

        sqlx::query(
            "INSERT INTO search_fts (entity_type, entity_id, title, subtitle, keywords) VALUES ('he_media', ?1, ?2, ?3, ?4)",
        )
        .bind(id.to_string())
        .bind(&title)
        .bind(&artist)
        .bind(&kw)
        .execute(&mut *tx)
        .await?;
    }

    // Index Planned Releases
    let planned =
        sqlx::query("SELECT id, title, author_name, event_code, booth FROM mf_planned_releases")
            .fetch_all(&mut *tx)
            .await?;
    for r in planned {
        let id: i64 = r.get("id");
        let title: String = r.get("title");
        let aname: String = r.get("author_name");
        let ec: String = r
            .get::<Option<String>, _>("event_code")
            .unwrap_or_default();
        let booth: String = r.get::<Option<String>, _>("booth").unwrap_or_default();
        sqlx::query(
            "INSERT INTO search_fts (entity_type, entity_id, title, subtitle, keywords) VALUES ('planned', ?1, ?2, ?3, ?4)",
        )
        .bind(id.to_string())
        .bind(&title)
        .bind(&aname)
        .bind(format!("{ec} {booth}"))
        .execute(&mut *tx)
        .await?;
    }

    // Index Social Signals
    let signals =
        sqlx::query("SELECT id, title, author_name, kind, event_code FROM mf_social_signals")
            .fetch_all(&mut *tx)
            .await?;
    for r in signals {
        let id: i64 = r.get("id");
        let title: String = r.get("title");
        let aname: String = r.get("author_name");
        let kind: String = r.get("kind");
        let ec: String = r
            .get::<Option<String>, _>("event_code")
            .unwrap_or_default();
        sqlx::query(
            "INSERT INTO search_fts (entity_type, entity_id, title, subtitle, keywords) VALUES ('signal', ?1, ?2, ?3, ?4)",
        )
        .bind(id.to_string())
        .bind(&title)
        .bind(&aname)
        .bind(format!("{kind} {ec}"))
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    Ok(())
}
