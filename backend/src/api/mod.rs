pub mod actions;
pub mod ai;
pub mod auth;
pub mod authors;
pub mod completeness;
pub mod control;
pub mod feed;
pub mod home;
pub mod links;
pub mod proxy;
pub mod search;
pub mod settings;
pub mod stacks;
pub mod tasks;

use crate::state::AppState;
use axum::{
    routing::{delete, get, patch, post},
    Router,
};
use tower_http::{
    compression::CompressionLayer,
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

pub fn build_router(state: AppState) -> Router {
    let api_routes = Router::new()
        // Health & Auth
        .route("/health", get(auth::health))
        .route("/auth/status", get(auth::auth_status))
        .route("/auth/bootstrap", post(auth::bootstrap))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        // Core Unified Views
        .route("/home", get(home::get_home))
        .route("/search", get(search::search))
        .route("/authors", get(authors::list_authors))
        .route("/authors/{id}", get(authors::get_author_detail))
        .route("/feed", get(feed::list_feed))
        .route("/completeness/overview", get(completeness::get_overview))
        .route("/completeness/works", get(completeness::get_works))
        .route("/tasks/overview", get(tasks::get_overview))
        // Unified AI Command Center & Bridges
        .route("/ai/status", get(ai::get_ai_status))
        .route("/ai/cross-query", post(ai::cross_query))
        .route("/ai/he-manager/recommend", post(ai::he_recommend_manga))
        .route("/ai/he-manager/sessions", get(ai::he_list_sessions).post(ai::he_create_session))
        .route("/ai/he-manager/sessions/{id}", delete(ai::he_delete_session))
        .route("/ai/he-manager/sessions/{id}/messages", get(ai::he_session_messages))
        .route("/ai/he-manager/sessions/{id}/proposals", get(ai::he_session_proposals))
        .route("/ai/he-manager/sessions/{id}/runs", post(ai::he_submit_run))
        .route("/ai/he-manager/runs/{run_id}", get(ai::he_run_status))
        .route("/ai/he-manager/runs/{run_id}/stop", post(ai::he_stop_run))
        .route("/ai/he-manager/approvals", get(ai::he_list_approvals))
        .route("/ai/he-manager/proposals/{id}/confirm", post(ai::he_confirm_proposal))
        .route("/ai/he-manager/proposals/{id}/reject", post(ai::he_reject_proposal))
        .route("/ai/mangafinder/chat", post(ai::mf_assistant_chat))
        .route("/ai/mangafinder/proposals/{id}/confirm", post(ai::mf_confirm_proposal))
        // Master Control: System Metrics, Service Launcher & Custom Stacks Manager
        .route("/system/metrics", get(control::get_system_metrics))
        .route("/services", get(control::list_services).post(control::create_service))
        .route("/services/{id}", axum::routing::put(control::update_service).delete(control::delete_service))
        .route("/services/probe", post(control::probe_services))
        .route("/bookmarks", post(control::create_bookmark))
        .route("/bookmarks/{id}", delete(control::delete_bookmark))
        .route("/stacks", get(stacks::list_stacks).post(stacks::create_stack))
        .route("/stacks/jobs/{job_id}", get(stacks::get_stack_job))
        .route("/stacks/{name}", get(stacks::get_stack_detail).put(stacks::save_stack).delete(stacks::delete_stack))
        .route("/stacks/{name}/revisions", get(stacks::list_stack_revisions))
        .route("/stacks/{name}/rollback/{rev_id}", post(stacks::rollback_stack_revision))
        .route("/stacks/{name}/action", post(stacks::run_stack_action))
        .route("/stacks/{name}/logs", get(stacks::get_stack_logs))
        .route("/docker/containers/{id}/{action}", post(stacks::container_action))
        .route("/docker/containers/{id}/logs", get(stacks::container_logs))
        .route("/docker/stats", get(stacks::docker_stats))
        // Identity Links & Evidence
        .route("/links/suggestions", get(links::list_suggestions))
        .route("/links/he-creators", get(links::list_he_creators_picker))
        .route("/links/he-media-search", get(links::search_he_media_picker))
        .route("/links/authors/{id}/confirm", post(links::confirm_author_link))
        .route("/links/authors/{id}/reject", post(links::reject_author_link))
        .route("/links/authors/manual", post(links::create_manual_author_link))
        .route("/links/works/{id}/confirm", post(links::confirm_work_link))
        .route("/links/works/{id}/reject", post(links::reject_work_link))
        .route("/links/works/manual", post(links::create_manual_work_link))
        // Authorized Upstream Actions & Audit
        .route("/actions/he-manager/media/{id}", patch(actions::patch_he_media))
        .route("/actions/he-manager/media/{id}/tags", post(actions::add_he_media_tag))
        .route("/actions/he-manager/media/{id}/tags/{tag_id}", delete(actions::remove_he_media_tag))
        .route("/actions/he-manager/folders/scan-all", post(actions::scan_he_folders))
        .route("/actions/he-manager/auto-sync/{source_type}/{source_id}/trigger", post(actions::trigger_he_auto_sync))
        .route("/actions/mangafinder/discovery/{id}", patch(actions::patch_mf_discovery))
        .route("/actions/mangafinder/discovery/bulk", post(actions::bulk_mf_discovery))
        .route("/actions/mangafinder/authors/{id}", patch(actions::patch_mf_author))
        .route("/actions/mangafinder/authors/{id}/refresh", post(actions::refresh_mf_author))
        .route("/actions/mangafinder/signals/{id}/review", post(actions::review_mf_signal))
        .route("/actions/mangafinder/signals/{id}/read", post(actions::mark_mf_signal_read))
        .route("/actions/mangafinder/activity/{id}/read", post(actions::mark_mf_activity_read))
        .route("/actions/mangafinder/works/{work_id}/download", post(actions::start_mf_work_download))
        .route("/audit-logs", get(actions::list_audit_logs))
        // Settings, Sync, Webhook, SSE
        .route("/settings", get(settings::get_settings).put(settings::update_settings))
        .route("/settings/test/{source}", post(settings::test_source))
        .route("/sync/status", get(settings::get_sync_status))
        .route("/sync/trigger", post(settings::trigger_sync))
        .route("/webhooks/mangafinder", post(settings::mangafinder_webhook))
        .route("/events/stream", get(settings::events_stream))
        // Media Proxy
        .route("/proxy/he-manager/thumb/{*path}", get(proxy::proxy_he_thumb))
        .route("/proxy/mangafinder/media", get(proxy::proxy_mf_media));

    let static_dir = state.config.static_dir.clone();
    let index_file = static_dir.join("index.html");
    let spa = ServeDir::new(static_dir).fallback(ServeFile::new(index_file));

    Router::new()
        .nest("/api/v1", api_routes)
        .fallback_service(spa)
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
