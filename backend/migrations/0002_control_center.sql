CREATE TABLE IF NOT EXISTS nav_services (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    group_name TEXT NOT NULL DEFAULT '常用服务',
    url TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    icon TEXT NOT NULL DEFAULT '',
    ping_url TEXT,
    linked_stack TEXT,
    linked_container TEXT,
    pinned INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL DEFAULT 100,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS nav_bookmarks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    group_name TEXT NOT NULL DEFAULT '常用书签',
    abbr TEXT NOT NULL DEFAULT '',
    url TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 100,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS stack_revisions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    stack_name TEXT NOT NULL,
    compose_filename TEXT NOT NULL,
    compose_content TEXT NOT NULL,
    env_content TEXT NOT NULL DEFAULT '',
    actor_username TEXT NOT NULL,
    note TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_stack_revisions_name ON stack_revisions(stack_name, created_at DESC);
