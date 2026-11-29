mod adapters;
mod api;
mod auth;
mod config;
mod db;
mod error;
mod matching;
mod state;
mod sync;

use crate::{
    adapters::{he_manager::HeManagerAdapter, mangafinder::MangaFinderAdapter},
    auth::{bootstrap_admin, has_any_user, LoginThrottle},
    config::AppConfig,
    state::AppState,
    sync::SyncCoordinator,
};
use std::{collections::HashMap, sync::Arc};
use tokio::sync::Mutex;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "he_desk=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let cfg = AppConfig::from_env();
    tokio::fs::create_dir_all(&cfg.cache_dir()).await?;
    let pool = db::init_pool(&cfg.db_path()).await?;

    // Optional env-based auto-bootstrap for first admin user
    if let Some(pw) = &cfg.admin_password {
        if !has_any_user(&pool).await.unwrap_or(true) {
            if let Err(err) = bootstrap_admin(&pool, &cfg.admin_username, pw).await {
                tracing::warn!(error = %err, "auto-bootstrap skipped");
            } else {
                tracing::info!(username = %cfg.admin_username, "auto-bootstrapped admin user");
            }
        }
    }

    let he = Arc::new(HeManagerAdapter::new());
    let mf = Arc::new(MangaFinderAdapter::new());
    let sync = SyncCoordinator::new(pool.clone(), cfg.clone(), Arc::clone(&he), Arc::clone(&mf));
    sync.spawn_scheduler();

    let state = AppState {
        pool,
        config: cfg.clone(),
        he,
        mf,
        sync,
        throttle: Arc::new(LoginThrottle::default()),
        stack_jobs: Arc::new(Mutex::new(HashMap::new())),
        cpu_sample: Arc::new(Mutex::new(None)),
    };

    let router = api::build_router(state);
    let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
    tracing::info!(bind = %cfg.bind, "He Desk listening");
    axum::serve(listener, router).await?;
    Ok(())
}
