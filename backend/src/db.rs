use chrono::Utc;
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    SqlitePool,
};
use std::{path::Path, str::FromStr, time::Duration};

pub async fn init_pool(db_path: &Path) -> anyhow::Result<SqlitePool> {
    if let Some(parent) = db_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let url = format!("sqlite://{}", db_path.to_string_lossy());
    let options = SqliteConnectOptions::from_str(&url)?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(Duration::from_secs(5))
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(8)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    // Ensure sync_state rows exist for both upstream sources
    for source in ["he_manager", "mangafinder"] {
        sqlx::query("INSERT OR IGNORE INTO sync_state (source, status) VALUES (?1, 'idle')")
            .bind(source)
            .execute(&pool)
            .await?;
    }

    seed_default_navigation(&pool).await?;

    Ok(pool)
}

async fn seed_default_navigation(pool: &SqlitePool) -> anyhow::Result<()> {
    let now = Utc::now().to_rfc3339();

    let svc_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM nav_services")
        .fetch_one(pool)
        .await?;
    if svc_count == 0 {
        let defaults: [(&str, &str, &str, &str, &str, Option<&str>, Option<&str>, Option<&str>, i64, i64); 7] = [
            (
                "HE Manager",
                "媒体与内容",
                "http://192.168.0.101:8011/",
                "本地漫画、视频与图集馆藏",
                "/icons/hemanager.png",
                None,
                Some("he-manager"),
                Some("he-manager"),
                1,
                10,
            ),
            (
                "MangaFinder",
                "媒体与内容",
                "http://192.168.0.101:8000/",
                "漫画作者订阅与新刊情报发现",
                "/icons/mangafinder.png",
                Some("http://mangafinder:8000/api/health"),
                Some("mangafinder"),
                Some("mangafinder-mangafinder-1"),
                1,
                20,
            ),
            (
                "Immich",
                "媒体与内容",
                "http://192.168.0.101:2283/",
                "自托管照片与视频备份库",
                "immich",
                None,
                Some("immich"),
                Some("immich_server"),
                1,
                30,
            ),
            (
                "StreamCap",
                "媒体与内容",
                "http://192.168.0.101:6006/",
                "多平台直播流自动录制",
                "streamcap",
                None,
                Some("streamcap"),
                Some("streamcap"),
                1,
                40,
            ),
            (
                "Mihomo Dashboard",
                "网络与基础设施",
                "http://proxy.local/",
                "网络代理规则与节点控制台",
                "mihomo",
                Some("http://mihomo-dashboard/"),
                Some("mihomo"),
                Some("mihomo-dashboard"),
                1,
                50,
            ),
            (
                "Nginx Proxy Manager",
                "网络与基础设施",
                "http://192.168.0.101:81/",
                "反向代理与本地域名路由",
                "npm",
                None,
                Some("nginx-proxy-manager"),
                Some("nginx-proxy-manager-app-1"),
                1,
                60,
            ),
            (
                "Dockge",
                "网络与基础设施",
                "http://dockge.local/",
                "旧版 Compose 管理器（可随时移除）",
                "dockge",
                None,
                Some("dockge"),
                Some("dockge-dockge-1"),
                0,
                70,
            ),
        ];

        for (name, group, url, desc, icon, ping_url, stack, container, pinned, order) in defaults {
            sqlx::query(
                "INSERT INTO nav_services (name, group_name, url, description, icon, ping_url, linked_stack, linked_container, pinned, sort_order, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)",
            )
            .bind(name)
            .bind(group)
            .bind(url)
            .bind(desc)
            .bind(icon)
            .bind(ping_url)
            .bind(stack)
            .bind(container)
            .bind(pinned)
            .bind(order)
            .bind(&now)
            .execute(pool)
            .await?;
        }
    }

    let bm_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM nav_bookmarks")
        .fetch_one(pool)
        .await?;
    if bm_count == 0 {
        let bms = [
            ("GitHub", "开发工具", "GH", "https://github.com/", 10i64),
            ("Reddit", "社区资讯", "RE", "https://reddit.com/", 20i64),
            ("YouTube", "影音娱乐", "YT", "https://youtube.com/", 30i64),
        ];
        for (name, group, abbr, url, order) in bms {
            sqlx::query(
                "INSERT INTO nav_bookmarks (name, group_name, abbr, url, sort_order, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(name)
            .bind(group)
            .bind(abbr)
            .bind(url)
            .bind(order)
            .bind(&now)
            .execute(pool)
            .await?;
        }
    }

    Ok(())
}
