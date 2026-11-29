-- Users & Sessions
CREATE TABLE IF NOT EXISTS app_users (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    is_admin INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS app_sessions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES app_users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    expires_at TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_app_sessions_expires ON app_sessions(expires_at);

-- Runtime Integration Settings
CREATE TABLE IF NOT EXISTS integration_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Sync Coordinator State
CREATE TABLE IF NOT EXISTS sync_state (
    source TEXT PRIMARY KEY,
    status TEXT NOT NULL DEFAULT 'idle',
    last_tier1_at TEXT,
    last_tier2_at TEXT,
    last_tier3_at TEXT,
    last_success_at TEXT,
    last_error TEXT,
    he_max_media_id INTEGER NOT NULL DEFAULT 0,
    mf_last_event_id INTEGER NOT NULL DEFAULT 0,
    mf_last_op_id INTEGER NOT NULL DEFAULT 0,
    metrics_json TEXT NOT NULL DEFAULT '{}'
);

-- Upstream Write Audit Log
CREATE TABLE IF NOT EXISTS audit_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    actor_username TEXT NOT NULL,
    target_source TEXT NOT NULL,
    action TEXT NOT NULL,
    target_id TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    status TEXT NOT NULL,
    error_message TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_logs_created ON audit_logs(created_at DESC);

-- HE Manager Mirror Tables
CREATE TABLE IF NOT EXISTS he_media (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    relative_path TEXT NOT NULL DEFAULT '',
    media_type TEXT NOT NULL,
    extension TEXT NOT NULL DEFAULT '',
    file_size INTEGER NOT NULL DEFAULT 0,
    cover_path TEXT,
    duration INTEGER,
    width INTEGER,
    height INTEGER,
    page_count INTEGER,
    rating INTEGER NOT NULL DEFAULT 0,
    favorite INTEGER NOT NULL DEFAULT 0,
    view_status TEXT NOT NULL DEFAULT 'unviewed',
    progress INTEGER NOT NULL DEFAULT 0,
    last_opened_at TEXT,
    source_url TEXT,
    source_site TEXT,
    canonical_source_key TEXT,
    artist TEXT,
    is_missing INTEGER NOT NULL DEFAULT 0,
    missing_since TEXT,
    normalized_title TEXT NOT NULL DEFAULT '',
    duplicate_status TEXT NOT NULL DEFAULT 'unique',
    tags_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    synced_at TEXT NOT NULL,
    is_deleted INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_he_media_opened ON he_media(last_opened_at DESC);
CREATE INDEX IF NOT EXISTS idx_he_media_created ON he_media(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_he_media_artist ON he_media(artist);
CREATE INDEX IF NOT EXISTS idx_he_media_source_key ON he_media(canonical_source_key);
CREATE INDEX IF NOT EXISTS idx_he_media_type ON he_media(media_type, is_deleted);

CREATE TABLE IF NOT EXISTS he_creators (
    creator_key TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    screen_name TEXT,
    display_name TEXT,
    media_count INTEGER NOT NULL DEFAULT 0,
    posts_known INTEGER NOT NULL DEFAULT 0,
    posts_pending INTEGER NOT NULL DEFAULT 0,
    cover_path TEXT,
    synced_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS he_auto_sync_logs (
    id INTEGER PRIMARY KEY,
    source_type TEXT NOT NULL,
    source_id INTEGER NOT NULL DEFAULT 0,
    action TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL,
    synced_count INTEGER NOT NULL DEFAULT 0,
    downloaded_count INTEGER NOT NULL DEFAULT 0,
    failed_count INTEGER NOT NULL DEFAULT 0,
    message TEXT NOT NULL DEFAULT '',
    started_at TEXT NOT NULL,
    finished_at TEXT,
    duration_seconds REAL
);

CREATE TABLE IF NOT EXISTS he_stats_snapshot (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    overview_json TEXT NOT NULL DEFAULT '{}',
    dedup_summary_json TEXT NOT NULL DEFAULT '{}',
    auto_sync_status_json TEXT NOT NULL DEFAULT '[]',
    updated_at TEXT NOT NULL
);

-- MangaFinder Mirror Tables
CREATE TABLE IF NOT EXISTS mf_authors (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    aliases_json TEXT NOT NULL DEFAULT '[]',
    circle_names_json TEXT NOT NULL DEFAULT '[]',
    provider_query_names_json TEXT NOT NULL DEFAULT '{}',
    identity_note TEXT,
    avatar_url TEXT,
    x_handle TEXT,
    x_display_name TEXT,
    x_last_synced_at TEXT,
    x_sync_error TEXT,
    work_count INTEGER NOT NULL DEFAULT 0,
    created_at TEXT,
    last_checked_at TEXT,
    synced_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mf_work_groups (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    normalized_title TEXT NOT NULL DEFAULT '',
    description TEXT,
    cover_url TEXT,
    status TEXT,
    year INTEGER,
    language TEXT,
    tags_json TEXT NOT NULL DEFAULT '[]',
    providers_json TEXT NOT NULL DEFAULT '[]',
    author_ids_json TEXT NOT NULL DEFAULT '[]',
    member_work_ids_json TEXT NOT NULL DEFAULT '[]',
    edition_count INTEGER NOT NULL DEFAULT 0,
    first_source_at TEXT,
    latest_source_at TEXT,
    created_at TEXT,
    updated_at TEXT,
    synced_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_mf_work_groups_latest ON mf_work_groups(latest_source_at DESC);

CREATE TABLE IF NOT EXISTS mf_works (
    id INTEGER PRIMARY KEY,
    group_id INTEGER,
    title TEXT NOT NULL,
    normalized_title TEXT NOT NULL DEFAULT '',
    cover_url TEXT,
    status TEXT,
    year INTEGER,
    language TEXT,
    tags_json TEXT NOT NULL DEFAULT '[]',
    author_ids_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT,
    updated_at TEXT,
    synced_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mf_work_sources (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    work_id INTEGER NOT NULL,
    group_id INTEGER,
    provider TEXT NOT NULL,
    external_id TEXT NOT NULL,
    source_url TEXT,
    canonical_source_key TEXT,
    source_updated_at TEXT,
    UNIQUE(work_id, provider, external_id)
);

CREATE INDEX IF NOT EXISTS idx_mf_work_sources_key ON mf_work_sources(canonical_source_key);
CREATE INDEX IF NOT EXISTS idx_mf_work_sources_group ON mf_work_sources(group_id);

CREATE TABLE IF NOT EXISTS mf_planned_releases (
    id INTEGER PRIMARY KEY,
    author_id INTEGER NOT NULL,
    author_name TEXT NOT NULL DEFAULT '',
    title TEXT NOT NULL,
    status TEXT NOT NULL,
    release_date TEXT,
    event_code TEXT,
    booth TEXT,
    linked_group_id INTEGER,
    suggested_group_id INTEGER,
    signal_count INTEGER NOT NULL DEFAULT 0,
    created_at TEXT,
    updated_at TEXT,
    synced_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mf_discovery_events (
    id INTEGER PRIMARY KEY,
    author_id INTEGER NOT NULL,
    author_name TEXT NOT NULL DEFAULT '',
    group_id INTEGER,
    work_id INTEGER,
    provider TEXT NOT NULL,
    external_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    title TEXT NOT NULL,
    cover_url TEXT,
    state TEXT NOT NULL,
    created_at TEXT NOT NULL,
    read_at TEXT,
    synced_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_mf_discovery_created ON mf_discovery_events(created_at DESC, id DESC);

CREATE TABLE IF NOT EXISTS mf_social_signals (
    id INTEGER PRIMARY KEY,
    author_id INTEGER NOT NULL,
    author_name TEXT NOT NULL DEFAULT '',
    kind TEXT NOT NULL,
    title TEXT NOT NULL,
    event_code TEXT,
    booth TEXT,
    release_date TEXT,
    store_urls_json TEXT NOT NULL DEFAULT '[]',
    confidence REAL NOT NULL DEFAULT 0,
    status TEXT NOT NULL,
    is_read INTEGER NOT NULL DEFAULT 0,
    evidence_json TEXT NOT NULL DEFAULT '[]',
    counter_evidence_json TEXT NOT NULL DEFAULT '[]',
    missing_information_json TEXT NOT NULL DEFAULT '[]',
    planned_release_id INTEGER,
    linked_group_id INTEGER,
    posts_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    synced_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_mf_signals_updated ON mf_social_signals(updated_at DESC);

CREATE TABLE IF NOT EXISTS mf_social_activities (
    id INTEGER PRIMARY KEY,
    author_id INTEGER NOT NULL,
    author_name TEXT NOT NULL DEFAULT '',
    category TEXT NOT NULL,
    headline TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    importance TEXT NOT NULL DEFAULT 'normal',
    confidence REAL NOT NULL DEFAULT 0,
    is_read INTEGER NOT NULL DEFAULT 0,
    started_at TEXT NOT NULL,
    ended_at TEXT NOT NULL,
    posts_json TEXT NOT NULL DEFAULT '[]',
    synced_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_mf_activity_ended ON mf_social_activities(ended_at DESC, id DESC);

CREATE TABLE IF NOT EXISTS mf_author_digests (
    author_id INTEGER PRIMARY KEY,
    digest_id INTEGER,
    author_name TEXT NOT NULL DEFAULT '',
    period_type TEXT NOT NULL DEFAULT '',
    period_start TEXT,
    period_end TEXT,
    summary TEXT NOT NULL DEFAULT '',
    highlights_json TEXT NOT NULL DEFAULT '[]',
    uncertainties_json TEXT NOT NULL DEFAULT '[]',
    evidence_posts_json TEXT NOT NULL DEFAULT '[]',
    generated_by TEXT,
    model TEXT,
    error TEXT,
    updated_at TEXT,
    synced_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mf_series (
    id INTEGER PRIMARY KEY,
    title TEXT NOT NULL,
    members_json TEXT NOT NULL DEFAULT '[]',
    missing_volumes_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT,
    updated_at TEXT
);

CREATE TABLE IF NOT EXISTS mf_dashboard_snapshot (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    payload_json TEXT NOT NULL DEFAULT '{}',
    social_status_json TEXT NOT NULL DEFAULT '{}',
    jobs_json TEXT NOT NULL DEFAULT '[]',
    updated_at TEXT NOT NULL
);

-- Unified Cross-Project Entities
CREATE TABLE IF NOT EXISTS unified_authors (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    canonical_name TEXT NOT NULL,
    normalized_name TEXT NOT NULL,
    mf_author_id INTEGER UNIQUE,
    avatar_url TEXT,
    x_handle TEXT,
    aliases_json TEXT NOT NULL DEFAULT '[]',
    circle_names_json TEXT NOT NULL DEFAULT '[]',
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_unified_authors_norm ON unified_authors(normalized_name);

CREATE TABLE IF NOT EXISTS author_links (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    unified_author_id INTEGER NOT NULL REFERENCES unified_authors(id) ON DELETE CASCADE,
    he_creator_key TEXT NOT NULL,
    match_method TEXT NOT NULL,
    confidence REAL NOT NULL DEFAULT 0,
    status TEXT NOT NULL,
    evidence_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(unified_author_id, he_creator_key)
);

CREATE INDEX IF NOT EXISTS idx_author_links_unified ON author_links(unified_author_id);
CREATE INDEX IF NOT EXISTS idx_author_links_he ON author_links(he_creator_key);

CREATE TABLE IF NOT EXISTS work_links (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mf_group_id INTEGER NOT NULL,
    mf_work_id INTEGER,
    canonical_source_key TEXT,
    he_media_id INTEGER NOT NULL,
    link_kind TEXT NOT NULL,
    match_method TEXT NOT NULL,
    confidence REAL NOT NULL DEFAULT 0,
    status TEXT NOT NULL,
    evidence_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(mf_group_id, he_media_id)
);

CREATE INDEX IF NOT EXISTS idx_work_links_group ON work_links(mf_group_id);
CREATE INDEX IF NOT EXISTS idx_work_links_media ON work_links(he_media_id);

CREATE TABLE IF NOT EXISTS feed_items (
    id TEXT PRIMARY KEY,
    source TEXT NOT NULL,
    kind TEXT NOT NULL,
    importance TEXT NOT NULL DEFAULT 'normal',
    title TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    occurred_at TEXT NOT NULL,
    is_read INTEGER NOT NULL DEFAULT 0,
    unified_author_id INTEGER,
    mf_author_id INTEGER,
    mf_group_id INTEGER,
    he_media_id INTEGER,
    upstream_id TEXT,
    cover_url TEXT,
    metadata_json TEXT NOT NULL DEFAULT '{}'
);

CREATE INDEX IF NOT EXISTS idx_feed_items_occurred ON feed_items(occurred_at DESC);
CREATE INDEX IF NOT EXISTS idx_feed_items_source_kind ON feed_items(source, kind);

-- Unified FTS5 Search Index
CREATE VIRTUAL TABLE IF NOT EXISTS search_fts USING fts5(
    entity_type,
    entity_id UNINDEXED,
    title,
    subtitle,
    keywords,
    tokenize='unicode61'
);
