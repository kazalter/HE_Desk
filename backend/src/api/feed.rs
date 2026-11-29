use crate::{
    auth::AuthUser,
    config::load_runtime_settings,
    error::AppError,
    state::{
        he_media_deep_link, he_proxy_thumb_url, mf_author_deep_link, mf_proxy_media_url,
        mf_signal_deep_link, AppState,
    },
};
use axum::{
    extract::{Query, State},
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{QueryBuilder, Row, Sqlite};

#[derive(Debug, Deserialize)]
pub struct FeedQuery {
    #[serde(default = "default_all")]
    pub source: String,
    #[serde(default = "default_all")]
    pub kind: String,
    #[serde(default = "default_all")]
    pub importance: String,
    #[serde(default)]
    pub unread_only: bool,
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default)]
    pub offset: usize,
}

fn default_all() -> String {
    "all".to_string()
}
fn default_limit() -> usize {
    50
}

pub async fn list_feed(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(params): Query<FeedQuery>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let he_pub = &cfg.he_manager_public_url;
    let mf_pub = &cfg.mangafinder_public_url;
    let limit = params.limit.clamp(1, 200) as i64;
    let offset = params.offset as i64;

    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT id, source, kind, importance, title, summary, occurred_at, is_read, unified_author_id, mf_author_id, mf_group_id, he_media_id, upstream_id, cover_url, metadata_json FROM feed_items WHERE 1=1",
    );
    let mut count_qb: QueryBuilder<Sqlite> =
        QueryBuilder::new("SELECT COUNT(*) FROM feed_items WHERE 1=1");

    if params.source != "all" {
        qb.push(" AND source = ").push_bind(&params.source);
        count_qb.push(" AND source = ").push_bind(&params.source);
    }
    if params.kind != "all" {
        qb.push(" AND kind = ").push_bind(&params.kind);
        count_qb.push(" AND kind = ").push_bind(&params.kind);
    }
    if params.importance != "all" {
        qb.push(" AND importance = ").push_bind(&params.importance);
        count_qb
            .push(" AND importance = ")
            .push_bind(&params.importance);
    }
    if params.unread_only {
        qb.push(" AND is_read = 0");
        count_qb.push(" AND is_read = 0");
    }

    qb.push(" ORDER BY occurred_at DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = qb.build().fetch_all(&state.pool).await?;
    let total: i64 = count_qb.build_query_scalar().fetch_one(&state.pool).await?;
    let unread_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM feed_items WHERE is_read = 0")
            .fetch_one(&state.pool)
            .await?;

    let items: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let source: String = r.get("source");
            let kind: String = r.get("kind");
            let cover_url: Option<String> = r.get("cover_url");
            let proxy_cover = if source == "he_manager" {
                he_proxy_thumb_url(cover_url.as_deref())
            } else {
                mf_proxy_media_url(cover_url.as_deref())
            };
            let upstream_id: Option<String> = r.get("upstream_id");
            let mf_author_id: Option<i64> = r.get("mf_author_id");
            let he_media_id: Option<i64> = r.get("he_media_id");
            let mut meta: Value =
                serde_json::from_str(r.get::<String, _>("metadata_json").as_str())
                    .unwrap_or_else(|_| json!({}));

            // Enrich collapsed ingest_batch items with proxy thumbnails + deep links
            if kind == "ingest_batch" {
                if let Some(arr) = meta.get_mut("items").and_then(|v| v.as_array_mut()) {
                    for item in arr.iter_mut() {
                        let iid = item.get("id").and_then(|v| v.as_i64());
                        let mtype = item
                            .get("media_type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("manga")
                            .to_string();
                        let cp = item
                            .get("cover_path")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                        if let Some(obj) = item.as_object_mut() {
                            if let Some(id_val) = iid {
                                obj.insert(
                                    "deep_link".to_string(),
                                    json!(he_media_deep_link(he_pub, id_val, &mtype)),
                                );
                            }
                            obj.insert(
                                "proxy_cover_url".to_string(),
                                json!(he_proxy_thumb_url(cp.as_deref())),
                            );
                        }
                    }
                }
            }

            let deep_link = if let Some(hid) = he_media_id {
                let mtype = meta
                    .get("media_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("manga");
                Some(he_media_deep_link(he_pub, hid, mtype))
            } else if kind == "signal" {
                upstream_id
                    .as_deref()
                    .and_then(|s| s.parse::<i64>().ok())
                    .map(|sid| mf_signal_deep_link(mf_pub, sid))
            } else {
                mf_author_id.map(|aid| mf_author_deep_link(mf_pub, aid))
            };

            json!({
                "id": r.get::<String, _>("id"),
                "source": source,
                "kind": kind,
                "importance": r.get::<String, _>("importance"),
                "title": r.get::<String, _>("title"),
                "summary": r.get::<String, _>("summary"),
                "occurred_at": r.get::<String, _>("occurred_at"),
                "is_read": r.get::<i64, _>("is_read") != 0,
                "unified_author_id": r.get::<Option<i64>, _>("unified_author_id"),
                "mf_author_id": mf_author_id,
                "mf_group_id": r.get::<Option<i64>, _>("mf_group_id"),
                "he_media_id": he_media_id,
                "upstream_id": upstream_id,
                "proxy_cover_url": proxy_cover,
                "deep_link": deep_link,
                "metadata": meta,
            })
        })
        .collect();

    Ok(Json(json!({
        "items": items,
        "total": total,
        "unread_count": unread_count,
    })))
}
