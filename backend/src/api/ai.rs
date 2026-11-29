use crate::{
    adapters::he_manager::HeManagerAdapter,
    api::actions::record_audit,
    auth::AuthUser,
    config::load_runtime_settings,
    error::AppError,
    state::{
        he_media_deep_link, he_proxy_thumb_url, mf_author_deep_link, mf_proxy_media_url,
        mf_signal_deep_link, AppState,
    },
};
use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    Json,
};
use rand::RngCore;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::Row;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossIntent {
    MissingSummary,
    RecommendTonight,
    UpcomingReleases,
    LibraryHealth,
    CrossSearch,
}

impl CrossIntent {
    pub fn as_str(&self) -> &'static str {
        match self {
            CrossIntent::MissingSummary => "missing_summary",
            CrossIntent::RecommendTonight => "recommend_tonight",
            CrossIntent::UpcomingReleases => "upcoming_releases",
            CrossIntent::LibraryHealth => "library_health",
            CrossIntent::CrossSearch => "cross_search",
        }
    }
}

pub fn classify_cross_intent(query: &str, explicit_intent: Option<&str>) -> CrossIntent {
    if let Some(intent) = explicit_intent {
        match intent.trim() {
            "missing_summary" => return CrossIntent::MissingSummary,
            "recommend_tonight" => return CrossIntent::RecommendTonight,
            "upcoming_releases" => return CrossIntent::UpcomingReleases,
            "library_health" => return CrossIntent::LibraryHealth,
            "cross_search" => return CrossIntent::CrossSearch,
            _ => {}
        }
    }
    let q = query.trim().to_ascii_lowercase();
    if ["缺失", "缺口", "没收", "未收", "补全", "missing", "gap", "下载"]
        .iter()
        .any(|kw| q.contains(kw))
    {
        return CrossIntent::MissingSummary;
    }
    if [
        "推荐",
        "今晚",
        "看什么",
        "读什么",
        "未读",
        "高分",
        "收藏",
        "tonight",
        "recommend",
        "unread",
    ]
    .iter()
    .any(|kw| q.contains(kw))
    {
        return CrossIntent::RecommendTonight;
    }
    if [
        "新刊",
        "发售",
        "待发",
        "预告",
        "c10",
        "comiket",
        "upcoming",
        "planned",
        "信号",
    ]
    .iter()
    .any(|kw| q.contains(kw))
    {
        return CrossIntent::UpcomingReleases;
    }
    if [
        "健康",
        "巡检",
        "丢失",
        "重复",
        "待确认",
        "校验",
        "清理",
        "health",
        "duplicate",
        "missing_file",
    ]
    .iter()
    .any(|kw| q.contains(kw))
    {
        return CrossIntent::LibraryHealth;
    }
    CrossIntent::CrossSearch
}

pub fn generate_uuid_v4() -> String {
    let mut b = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

#[derive(Debug, Deserialize)]
pub struct CrossQueryPayload {
    #[serde(default)]
    pub query: String,
    pub intent: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct HeRecommendPayload {
    #[serde(default)]
    pub query: String,
    pub limit: Option<usize>,
    #[serde(default)]
    pub avoid_tags: Vec<String>,
    #[serde(default)]
    pub preferred_tags: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSessionPayload {
    #[serde(default)]
    pub title: String,
}

#[derive(Debug, Deserialize)]
pub struct SubmitRunPayload {
    pub input: String,
}

#[derive(Debug, Deserialize)]
pub struct ApprovalsQuery {
    #[serde(default = "default_tab")]
    pub tab: String,
}
fn default_tab() -> String {
    "pending".to_string()
}

#[derive(Debug, Deserialize)]
pub struct ConfirmHeProposalPayload {
    pub payload_hash: String,
}

#[derive(Debug, Deserialize)]
pub struct MfChatMessagePayload {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct MfChatPayload {
    pub messages: Vec<MfChatMessagePayload>,
}

const SUGGESTED_PROMPTS: [&str; 4] = [
    "哪些作者缺失作品最多？",
    "今晚适合读什么未读高分漫画？",
    "近期有哪些待发售新刊？",
    "做一次跨项目馆藏健康巡检",
];

pub async fn get_ai_status(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let he_configured = HeManagerAdapter::is_configured(&cfg);
    let mf_admin_configured = !cfg.mangafinder_admin_password.is_empty();

    let he_rec_fut = async {
        if !he_configured {
            return Err("HE Manager 凭据未配置".to_string());
        }
        state
            .he
            .get_ai_recommend_status(&cfg)
            .await
            .map_err(|e| e.to_string())
    };
    let he_asst_fut = async {
        if !he_configured {
            return Err("HE Manager 凭据未配置".to_string());
        }
        state
            .he
            .get_assistant_status(&cfg)
            .await
            .map_err(|e| e.to_string())
    };
    let mf_agent_fut = async {
        state
            .mf
            .get_agent_reviews_status(&cfg)
            .await
            .map_err(|e| e.to_string())
    };

    let (he_rec_res, he_asst_res, mf_agent_res) = tokio::join!(he_rec_fut, he_asst_fut, mf_agent_fut);

    let mut he_errors = Vec::new();
    let rec_status = match he_rec_res {
        Ok(v) => v,
        Err(err) => {
            he_errors.push(err);
            json!({ "reachable": false })
        }
    };
    let asst_status = match he_asst_res {
        Ok(v) => v,
        Err(err) => {
            he_errors.push(err);
            json!({ "reachable": false })
        }
    };
    let (mf_status, mf_error) = match mf_agent_res {
        Ok(v) => (v, Value::Null),
        Err(err) => (json!({ "reachable": false }), json!(err)),
    };

    Ok(Json(json!({
        "local_advisor": {
            "enabled": true,
            "label": "He Desk 跨项目智囊",
        },
        "he_manager": {
            "configured": he_configured,
            "writes_enabled": cfg.he_manager_writes_enabled,
            "recommend_status": rec_status,
            "assistant_status": asst_status,
            "error": if he_errors.is_empty() { Value::Null } else { json!(he_errors.join("; ")) },
        },
        "mangafinder": {
            "admin_configured": mf_admin_configured,
            "writes_enabled": cfg.mangafinder_writes_enabled,
            "agent_status": mf_status,
            "error": mf_error,
        },
        "public_urls": {
            "he_manager": cfg.he_manager_public_url,
            "mangafinder": cfg.mangafinder_public_url,
        }
    })))
}

async fn load_mf_group_context(
    state: &AppState,
) -> Result<
    (
        HashMap<i64, String>,
        HashMap<i64, i64>,
        HashMap<i64, Vec<Value>>,
        HashMap<i64, (String, i64, String, Value)>,
    ),
    AppError,
> {
    let mf_author_rows = sqlx::query("SELECT id, name FROM mf_authors")
        .fetch_all(&state.pool)
        .await?;
    let mut mf_author_names = HashMap::new();
    for r in mf_author_rows {
        mf_author_names.insert(r.get::<i64, _>("id"), r.get::<String, _>("name"));
    }

    let ua_rows = sqlx::query("SELECT id, mf_author_id FROM unified_authors WHERE mf_author_id IS NOT NULL")
        .fetch_all(&state.pool)
        .await?;
    let mut mf_to_unified = HashMap::new();
    for r in ua_rows {
        mf_to_unified.insert(r.get::<i64, _>("mf_author_id"), r.get::<i64, _>("id"));
    }

    let src_rows = sqlx::query(
        "SELECT group_id, work_id, provider, external_id, source_url FROM mf_work_sources WHERE group_id IS NOT NULL",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut group_sources = HashMap::<i64, Vec<Value>>::new();
    for sr in src_rows {
        let gid: i64 = sr.get("group_id");
        group_sources.entry(gid).or_default().push(json!({
            "work_id": sr.get::<i64, _>("work_id"),
            "provider": sr.get::<String, _>("provider"),
            "external_id": sr.get::<String, _>("external_id"),
            "source_url": sr.get::<Option<String>, _>("source_url"),
        }));
    }

    let wl_rows = sqlx::query(
        "SELECT wl.mf_group_id, wl.he_media_id, wl.status, hm.title AS he_title, hm.media_type, hm.favorite, hm.rating, hm.view_status, hm.tags_json
         FROM work_links wl
         JOIN he_media hm ON hm.id = wl.he_media_id
         WHERE wl.status != 'manual_rejected' AND hm.is_deleted = 0
         ORDER BY CASE WHEN wl.status IN ('auto_verified', 'manual_confirmed') THEN 0 ELSE 1 END, wl.confidence DESC",
    )
    .fetch_all(&state.pool)
    .await?;
    let mut group_links = HashMap::new();
    for r in wl_rows {
        let gid: i64 = r.get("mf_group_id");
        if group_links.contains_key(&gid) {
            continue;
        }
        let status: String = r.get("status");
        let own = if status == "suggested" {
            "owned_probable".to_string()
        } else {
            "owned_exact".to_string()
        };
        let he_id: i64 = r.get("he_media_id");
        let mtype: String = r.get("media_type");
        let he_meta = json!({
            "title": r.get::<String, _>("he_title"),
            "media_type": mtype,
            "favorite": r.get::<i64, _>("favorite") != 0,
            "rating": r.get::<i64, _>("rating"),
            "view_status": r.get::<String, _>("view_status"),
            "tags": serde_json::from_str::<Value>(r.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
        });
        group_links.insert(gid, (own, he_id, mtype, he_meta));
    }

    Ok((mf_author_names, mf_to_unified, group_sources, group_links))
}

fn build_mf_item(
    gid: i64,
    title: String,
    cover_url: Option<String>,
    providers_json: &str,
    aids: &[i64],
    latest_source_at: Option<String>,
    reason: String,
    ownership: &str,
    he_pub: &str,
    mf_pub: &str,
    mf_author_names: &HashMap<i64, String>,
    mf_to_unified: &HashMap<i64, i64>,
    group_sources: &HashMap<i64, Vec<Value>>,
    he_link: Option<&(String, i64, String, Value)>,
) -> Value {
    let author_names: Vec<String> = aids
        .iter()
        .filter_map(|id| mf_author_names.get(id).cloned())
        .collect();
    let first_author_id = aids.first().copied();
    let unified_author_id = aids.iter().find_map(|id| mf_to_unified.get(id).copied());
    let providers: Vec<String> = serde_json::from_str(providers_json).unwrap_or_default();
    let sources = group_sources.get(&gid).cloned().unwrap_or_default();
    let first_work_id = sources
        .first()
        .and_then(|s| s.get("work_id").and_then(|v| v.as_i64()));
    let first_provider = sources
        .first()
        .and_then(|s| s.get("provider").and_then(|v| v.as_str()))
        .map(str::to_string)
        .or_else(|| providers.first().cloned());

    let (he_media_id, he_deep_link, he_fav, he_rating, he_view_status, he_tags) = match he_link {
        Some((_, hid, mtype, meta)) => (
            json!(hid),
            json!(he_media_deep_link(he_pub, *hid, mtype)),
            meta.get("favorite").cloned().unwrap_or(Value::Null),
            meta.get("rating").cloned().unwrap_or(Value::Null),
            meta.get("view_status").cloned().unwrap_or(Value::Null),
            meta.get("tags").cloned().unwrap_or_else(|| json!([])),
        ),
        None => (Value::Null, Value::Null, Value::Null, Value::Null, Value::Null, json!([])),
    };

    json!({
        "kind": if he_link.is_some() { "he_media" } else { "mf_missing" },
        "title": title,
        "subtitle": if author_names.is_empty() { "未关联作者".to_string() } else { author_names.join(" · ") },
        "reason": reason,
        "ownership": ownership,
        "proxy_cover_url": mf_proxy_media_url(cover_url.as_deref()),
        "he_media_id": he_media_id,
        "he_deep_link": he_deep_link,
        "he_favorite": he_fav,
        "he_rating": he_rating,
        "he_view_status": he_view_status,
        "he_tags": he_tags,
        "mf_group_id": gid,
        "mf_work_id": first_work_id,
        "mf_provider": first_provider,
        "mf_providers": providers,
        "mf_deep_link": first_author_id.map(|aid| mf_author_deep_link(mf_pub, aid)),
        "unified_author_id": unified_author_id,
        "meta": latest_source_at.unwrap_or_default(),
    })
}

async fn find_matching_author_for_query(
    state: &AppState,
    raw_query: &str,
) -> Result<Option<(i64, Option<i64>, String)>, AppError> {
    let mut cleaned = raw_query.trim().to_ascii_lowercase();
    for kw in [
        "缺失", "缺口", "没收", "未收", "补全", "missing", "gap", "下载", "有哪些", "哪些", "作者",
        "作品", "推荐", "帮我找", "帮我查", "查看", "的", "?", "？",
    ] {
        cleaned = cleaned.replace(kw, " ");
    }
    let needle = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if needle.chars().count() < 2 {
        return Ok(None);
    }
    let pat = format!("%{needle}%");
    let row = sqlx::query(
        "SELECT id, mf_author_id, canonical_name
         FROM unified_authors
         WHERE LOWER(canonical_name) LIKE ?1 OR LOWER(aliases_json) LIKE ?1 OR LOWER(COALESCE(x_handle, '')) LIKE ?1
         ORDER BY CASE WHEN mf_author_id IS NOT NULL THEN 0 ELSE 1 END, id ASC
         LIMIT 1",
    )
    .bind(&pat)
    .fetch_optional(&state.pool)
    .await?;

    Ok(row.map(|r| {
        (
            r.get::<i64, _>("id"),
            r.get::<Option<i64>, _>("mf_author_id"),
            r.get::<String, _>("canonical_name"),
        )
    }))
}

pub async fn cross_query(
    _user: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<CrossQueryPayload>,
) -> Result<impl IntoResponse, AppError> {
    let trimmed = payload.query.trim();
    if trimmed.chars().count() > 500 {
        return Err(AppError::BadRequest("query must be <= 500 characters".to_string()));
    }

    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let he_pub = &cfg.he_manager_public_url;
    let mf_pub = &cfg.mangafinder_public_url;
    let intent = classify_cross_intent(trimmed, payload.intent.as_deref());

    match intent {
        CrossIntent::MissingSummary => {
            let (mf_author_names, mf_to_unified, group_sources, group_links) =
                load_mf_group_context(&state).await?;

            // If user specified an author in free text (e.g. "mignon 缺失"), scope missing items to that author
            let matched_author = if payload.intent.is_none() {
                find_matching_author_for_query(&state, trimmed).await?
            } else {
                None
            };
            let filter_mf_aid = matched_author.as_ref().and_then(|a| a.1);

            let group_rows = sqlx::query(
                "SELECT id, title, cover_url, providers_json, author_ids_json, latest_source_at
                 FROM mf_work_groups
                 ORDER BY latest_source_at DESC, id DESC",
            )
            .fetch_all(&state.pool)
            .await?;

            let mut total_groups = 0usize;
            let mut total_exact = 0usize;
            let mut total_probable = 0usize;
            let mut total_missing = 0usize;
            let mut per_author = HashMap::<i64, (usize, usize, usize)>::new();
            let mut items = Vec::new();

            for gr in group_rows {
                let gid: i64 = gr.get("id");
                let aids: Vec<i64> =
                    serde_json::from_str(gr.get::<String, _>("author_ids_json").as_str())
                        .unwrap_or_default();
                let link = group_links.get(&gid);
                let is_owned_exact = link.map(|(o, _, _, _)| o == "owned_exact").unwrap_or(false);
                let is_probable = link.map(|(o, _, _, _)| o == "owned_probable").unwrap_or(false);

                total_groups += 1;
                if is_owned_exact {
                    total_exact += 1;
                } else if is_probable {
                    total_probable += 1;
                } else {
                    total_missing += 1;
                }

                for aid in &aids {
                    let entry = per_author.entry(*aid).or_insert((0, 0, 0));
                    entry.0 += 1;
                    if is_owned_exact {
                        entry.1 += 1;
                    } else if !is_probable {
                        entry.2 += 1;
                    }
                }

                if let Some(target_aid) = filter_mf_aid {
                    if !aids.contains(&target_aid) {
                        continue;
                    }
                }

                if !is_owned_exact && items.len() < 12 {
                    let ownership = if is_probable {
                        "owned_probable"
                    } else {
                        "missing_known"
                    };
                    let reason = if is_probable {
                        "存在高度相似的本地匹配候选，建议核对后确认关联".to_string()
                    } else {
                        "MangaFinder 已收录该作，但 HE Manager 本地馆藏尚未检测到匹配条目".to_string()
                    };
                    items.push(build_mf_item(
                        gid,
                        gr.get("title"),
                        gr.get("cover_url"),
                        gr.get::<String, _>("providers_json").as_str(),
                        &aids,
                        gr.get("latest_source_at"),
                        reason,
                        ownership,
                        he_pub,
                        mf_pub,
                        &mf_author_names,
                        &mf_to_unified,
                        &group_sources,
                        link,
                    ));
                }
            }

            let mut rankings: Vec<Value> = per_author
                .into_iter()
                .filter(|(_, (_, _, missing))| *missing > 0)
                .map(|(aid, (total, owned, missing))| {
                    let rate = if total > 0 {
                        (owned as f64) / (total as f64)
                    } else {
                        1.0
                    };
                    json!({
                        "unified_author_id": mf_to_unified.get(&aid).copied(),
                        "mf_author_id": aid,
                        "name": mf_author_names.get(&aid).cloned().unwrap_or_else(|| format!("Author #{aid}")),
                        "owned_count": owned,
                        "missing_count": missing,
                        "completion_rate": rate,
                    })
                })
                .collect();
            rankings.sort_by(|a, b| {
                let mb = b.get("missing_count").and_then(|v| v.as_u64()).unwrap_or(0);
                let ma = a.get("missing_count").and_then(|v| v.as_u64()).unwrap_or(0);
                mb.cmp(&ma)
            });
            rankings.truncate(6);

            let summary = if let Some((_, _, ref aname)) = matched_author {
                format!("已为作者「{aname}」检索当前缺口与待确认匹配，共展示 {} 条优先建议。", items.len())
            } else {
                format!(
                    "当前共追踪 {total_groups} 个作品组：已确认入库 {total_exact}、待确认匹配 {total_probable}、明确缺失 {total_missing}。以下按最近更新列出最值得优先补全的作品与作者缺口。"
                )
            };

            Ok(Json(json!({
                "intent": intent.as_str(),
                "title": if let Some((_, _, ref aname)) = matched_author {
                    format!("{aname} · 缺失作品补全建议")
                } else {
                    "缺失作品补全建议".to_string()
                },
                "summary": summary,
                "highlights": [
                    { "label": "已收录作品组", "value": total_groups.to_string(), "tone": "neutral" },
                    { "label": "已确认入库", "value": total_exact.to_string(), "tone": "primary" },
                    { "label": "待确认匹配", "value": total_probable.to_string(), "tone": "warning" },
                    { "label": "缺失待补全", "value": total_missing.to_string(), "tone": "accent" }
                ],
                "author_rankings": rankings,
                "items": items,
                "action_links": [
                    { "label": "打开完整度中心", "to": "/completeness" },
                    { "label": "前往作者目录", "to": "/authors" }
                ],
                "suggested_prompts": SUGGESTED_PROMPTS,
            })))
        }

        CrossIntent::RecommendTonight => {
            let rows = sqlx::query(
                "SELECT id, title, media_type, cover_path, page_count, rating, favorite, view_status, progress, artist, tags_json, created_at, last_opened_at
                 FROM he_media
                 WHERE is_deleted = 0
                   AND is_missing = 0
                   AND duplicate_status NOT IN ('confirmed_duplicate', 'ignored')
                   AND media_type = 'manga'
                 ORDER BY
                   CASE WHEN view_status = 'viewing' THEN 0 WHEN view_status = 'unviewed' THEN 1 ELSE 2 END,
                   favorite DESC,
                   rating DESC,
                   last_opened_at DESC,
                   id DESC
                 LIMIT 12",
            )
            .fetch_all(&state.pool)
            .await?;

            let total_unread: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM he_media WHERE is_deleted = 0 AND is_missing = 0 AND media_type = 'manga' AND view_status = 'unviewed'",
            )
            .fetch_one(&state.pool)
            .await?;
            let total_fav: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM he_media WHERE is_deleted = 0 AND is_missing = 0 AND favorite = 1",
            )
            .fetch_one(&state.pool)
            .await?;
            let in_progress: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM he_media WHERE is_deleted = 0 AND is_missing = 0 AND view_status = 'viewing'",
            )
            .fetch_one(&state.pool)
            .await?;

            let mut items = Vec::with_capacity(rows.len());
            for r in rows {
                let id: i64 = r.get("id");
                let title: String = r.get("title");
                let mtype: String = r.get("media_type");
                let cover_path: Option<String> = r.get("cover_path");
                let page_count: Option<i64> = r.get("page_count");
                let rating: i64 = r.get("rating");
                let favorite = r.get::<i64, _>("favorite") != 0;
                let view_status: String = r.get("view_status");
                let progress: i64 = r.get("progress");
                let artist: Option<String> = r.get("artist");
                let tags: Value = serde_json::from_str(r.get::<String, _>("tags_json").as_str())
                    .unwrap_or_else(|_| json!([]));

                let mut reasons = Vec::new();
                if view_status == "viewing" {
                    reasons.push(format!("正在阅读（第 {} 页）", progress + 1));
                } else if view_status == "unviewed" {
                    reasons.push("尚未阅读的新入库藏品".to_string());
                }
                if favorite {
                    reasons.push("已加入收藏".to_string());
                }
                if rating > 0 {
                    reasons.push(format!("{rating} 星高分"));
                }
                if let Some(p) = page_count {
                    reasons.push(format!("{p} 页"));
                }
                if reasons.is_empty() {
                    reasons.push("本地高优先候选".to_string());
                }

                items.push(json!({
                    "kind": "he_media",
                    "title": title,
                    "subtitle": artist.unwrap_or_else(|| "HE Manager 馆藏".to_string()),
                    "reason": reasons.join(" · "),
                    "ownership": "owned_exact",
                    "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                    "he_media_id": id,
                    "he_deep_link": he_media_deep_link(he_pub, id, &mtype),
                    "he_favorite": favorite,
                    "he_rating": rating,
                    "he_view_status": view_status,
                    "he_tags": tags,
                    "mf_group_id": null,
                    "mf_work_id": null,
                    "mf_provider": null,
                    "mf_providers": [],
                    "mf_deep_link": null,
                    "unified_author_id": null,
                    "meta": page_count.map(|p| format!("{p} 页")).unwrap_or_default(),
                }));
            }

            Ok(Json(json!({
                "intent": intent.as_str(),
                "title": "今晚阅读精选推荐",
                "summary": format!("根据你本地馆藏的阅读状态（在读 {in_progress}、未读漫画 {total_unread}、收藏 {total_fav}）与评分优先级，为你挑出 {} 部随时可看的作品。如需语义标签匹配，也可切换到上方「馆藏推荐（HE Manager）」。", items.len()),
                "highlights": [
                    { "label": "正在阅读", "value": in_progress.to_string(), "tone": "primary" },
                    { "label": "未读漫画", "value": total_unread.to_string(), "tone": "neutral" },
                    { "label": "收藏总数", "value": total_fav.to_string(), "tone": "accent" }
                ],
                "author_rankings": [],
                "items": items,
                "action_links": [
                    { "label": "返回今日工作台", "to": "/" },
                    { "label": "检索全部馆藏", "to": "/search" }
                ],
                "suggested_prompts": SUGGESTED_PROMPTS,
            })))
        }

        CrossIntent::UpcomingReleases => {
            let ua_rows =
                sqlx::query("SELECT id, mf_author_id FROM unified_authors WHERE mf_author_id IS NOT NULL")
                    .fetch_all(&state.pool)
                    .await?;
            let mut mf_to_unified = HashMap::new();
            for r in ua_rows {
                mf_to_unified.insert(r.get::<i64, _>("mf_author_id"), r.get::<i64, _>("id"));
            }

            let planned_rows = sqlx::query(
                "SELECT id, author_id, author_name, title, status, release_date, event_code, booth, signal_count
                 FROM mf_planned_releases
                 ORDER BY CASE WHEN status IN ('announced', 'discovered', 'linked') THEN 0 ELSE 1 END,
                          COALESCE(release_date, '9999-12-31') ASC, id DESC
                 LIMIT 12",
            )
            .fetch_all(&state.pool)
            .await?;

            let sig_rows = sqlx::query(
                "SELECT id, author_id, author_name, kind, title, event_code, booth, release_date, confidence, status, updated_at
                 FROM mf_social_signals
                 WHERE status = 'pending' OR confidence >= 0.7
                 ORDER BY CASE WHEN status = 'pending' THEN 0 ELSE 1 END, confidence DESC, updated_at DESC
                 LIMIT 8",
            )
            .fetch_all(&state.pool)
            .await?;

            let total_planned: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM mf_planned_releases WHERE status IN ('announced', 'discovered', 'linked')",
            )
            .fetch_one(&state.pool)
            .await?;
            let total_pending_sig: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM mf_social_signals WHERE status = 'pending'",
            )
            .fetch_one(&state.pool)
            .await?;

            let mut items = Vec::new();
            for r in planned_rows {
                let aid: i64 = r.get("author_id");
                let aname: String = r.get("author_name");
                let status: String = r.get("status");
                let rdate: Option<String> = r.get("release_date");
                let ev: Option<String> = r.get("event_code");
                let booth: Option<String> = r.get("booth");
                let mut meta_parts = Vec::new();
                if let Some(e) = ev.as_deref().filter(|s| !s.is_empty()) {
                    meta_parts.push(e.to_string());
                }
                if let Some(b) = booth.as_deref().filter(|s| !s.is_empty()) {
                    meta_parts.push(b.to_string());
                }
                if let Some(d) = rdate.as_deref().filter(|s| !s.is_empty()) {
                    meta_parts.push(d.to_string());
                }
                items.push(json!({
                    "kind": "planned",
                    "title": r.get::<String, _>("title"),
                    "subtitle": aname,
                    "reason": format!("待发布日程（状态：{status} · {} 条关联信号）", r.get::<i64, _>("signal_count")),
                    "ownership": "planned",
                    "proxy_cover_url": null,
                    "he_media_id": null,
                    "he_deep_link": null,
                    "he_favorite": null,
                    "he_rating": null,
                    "he_view_status": null,
                    "he_tags": [],
                    "mf_group_id": null,
                    "mf_work_id": null,
                    "mf_provider": null,
                    "mf_providers": [],
                    "mf_deep_link": mf_author_deep_link(mf_pub, aid),
                    "unified_author_id": mf_to_unified.get(&aid).copied(),
                    "meta": meta_parts.join(" · "),
                }));
            }

            for r in sig_rows {
                let sid: i64 = r.get("id");
                let aid: i64 = r.get("author_id");
                let conf: f64 = r.get("confidence");
                let st: String = r.get("status");
                items.push(json!({
                    "kind": "signal",
                    "title": r.get::<String, _>("title"),
                    "subtitle": r.get::<String, _>("author_name"),
                    "reason": format!("X/社交情报（{st} · 置信度 {:.0}%）", conf * 100.0),
                    "ownership": "planned",
                    "proxy_cover_url": null,
                    "he_media_id": null,
                    "he_deep_link": null,
                    "he_favorite": null,
                    "he_rating": null,
                    "he_view_status": null,
                    "he_tags": [],
                    "mf_group_id": null,
                    "mf_work_id": null,
                    "mf_provider": null,
                    "mf_providers": [],
                    "mf_deep_link": mf_signal_deep_link(mf_pub, sid),
                    "unified_author_id": mf_to_unified.get(&aid).copied(),
                    "meta": r.get::<Option<String>, _>("event_code").unwrap_or_default(),
                }));
            }

            Ok(Json(json!({
                "intent": intent.as_str(),
                "title": "近期新刊与社交情报简报",
                "summary": format!("当前共有 {total_planned} 条待发布新刊日程、{total_pending_sig} 条待审核情报信号。"),
                "highlights": [
                    { "label": "待发布新刊", "value": total_planned.to_string(), "tone": "primary" },
                    { "label": "待审情报信号", "value": total_pending_sig.to_string(), "tone": "accent" }
                ],
                "author_rankings": [],
                "items": items,
                "action_links": [
                    { "label": "打开动态情报流", "to": "/feed?kind=signal" },
                    { "label": "浏览作者主页", "to": "/authors" }
                ],
                "suggested_prompts": SUGGESTED_PROMPTS,
            })))
        }

        CrossIntent::LibraryHealth => {
            let missing_files: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM he_media WHERE is_deleted = 0 AND is_missing = 1",
            )
            .fetch_one(&state.pool)
            .await?;
            let dup_candidates: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM he_media WHERE is_deleted = 0 AND duplicate_status IN ('strong_duplicate', 'suspected_duplicate', 'weak_suspected', 'dedup_pending')",
            )
            .fetch_one(&state.pool)
            .await?;
            let suggested_work_links: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM work_links WHERE status = 'suggested'",
            )
            .fetch_one(&state.pool)
            .await?;
            let suggested_author_links: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM author_links WHERE status = 'suggested'",
            )
            .fetch_one(&state.pool)
            .await?;
            let unread_disc: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM mf_discovery_events WHERE state = 'unread'",
            )
            .fetch_one(&state.pool)
            .await?;

            let anomaly_rows = sqlx::query(
                "SELECT id, title, media_type, cover_path, rating, favorite, view_status, is_missing, duplicate_status, artist, tags_json
                 FROM he_media
                 WHERE is_deleted = 0 AND (is_missing = 1 OR duplicate_status IN ('strong_duplicate', 'suspected_duplicate', 'weak_suspected', 'dedup_pending'))
                 ORDER BY is_missing DESC, id DESC
                 LIMIT 10",
            )
            .fetch_all(&state.pool)
            .await?;

            let mut items = Vec::new();
            for r in anomaly_rows {
                let id: i64 = r.get("id");
                let mtype: String = r.get("media_type");
                let cover_path: Option<String> = r.get("cover_path");
                let is_missing = r.get::<i64, _>("is_missing") != 0;
                let dup_st: String = r.get("duplicate_status");
                let reason = if is_missing {
                    "HE Manager 标记为磁盘文件丢失，建议检查存储路径或重新扫描".to_string()
                } else {
                    format!("HE Manager 标记为疑似重复（{dup_st}），建议前往去重审阅")
                };
                items.push(json!({
                    "kind": "he_media",
                    "title": r.get::<String, _>("title"),
                    "subtitle": r.get::<Option<String>, _>("artist").unwrap_or_else(|| mtype.clone()),
                    "reason": reason,
                    "ownership": "owned_exact",
                    "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                    "he_media_id": id,
                    "he_deep_link": he_media_deep_link(he_pub, id, &mtype),
                    "he_favorite": r.get::<i64, _>("favorite") != 0,
                    "he_rating": r.get::<i64, _>("rating"),
                    "he_view_status": r.get::<String, _>("view_status"),
                    "he_tags": serde_json::from_str::<Value>(r.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
                    "mf_group_id": null,
                    "mf_work_id": null,
                    "mf_provider": null,
                    "mf_providers": [],
                    "mf_deep_link": null,
                    "unified_author_id": null,
                    "meta": if is_missing { "磁盘丢失" } else { "疑似重复" },
                }));
            }

            Ok(Json(json!({
                "intent": intent.as_str(),
                "title": "跨项目馆藏健康巡检",
                "summary": format!(
                    "巡检完成：HE Manager 磁盘丢失 {missing_files} 项、疑似重复 {dup_candidates} 项；跨项目待确认作者匹配 {suggested_author_links} 组、作品匹配 {suggested_work_links} 组；MangaFinder 未读新发现 {unread_disc} 条。"
                ),
                "highlights": [
                    { "label": "磁盘丢失文件", "value": missing_files.to_string(), "tone": if missing_files > 0 { "accent" } else { "primary" } },
                    { "label": "疑似重复候选", "value": dup_candidates.to_string(), "tone": if dup_candidates > 0 { "warning" } else { "primary" } },
                    { "label": "待确认跨项目匹配", "value": (suggested_work_links + suggested_author_links).to_string(), "tone": "warning" },
                    { "label": "未读新发现", "value": unread_disc.to_string(), "tone": "neutral" }
                ],
                "author_rankings": [],
                "items": items,
                "action_links": [
                    { "label": "进入完整度与异常巡检", "to": "/completeness" },
                    { "label": "查看任务与管线队列", "to": "/tasks" },
                    { "label": "审阅待确认匹配", "to": "/settings#suggestions" }
                ],
                "suggested_prompts": SUGGESTED_PROMPTS,
            })))
        }

        CrossIntent::CrossSearch => {
            if trimmed.is_empty() {
                return Ok(Json(json!({
                    "intent": intent.as_str(),
                    "title": "He Desk 跨项目智囊",
                    "summary": "输入任意作者名、作品关键词或点击下方快捷问题，即可基于两个项目的实时镜像索引生成零幻觉、带可追溯证据的跨项目分析。",
                    "highlights": [],
                    "author_rankings": [],
                    "items": [],
                    "action_links": [
                        { "label": "全局搜索", "to": "/search" },
                        { "label": "完整度中心", "to": "/completeness" }
                    ],
                    "suggested_prompts": SUGGESTED_PROMPTS,
                })));
            }

            let like_pat = format!("%{trimmed}%");
            let (mf_author_names, mf_to_unified, group_sources, group_links) =
                load_mf_group_context(&state).await?;

            // Matching unified authors
            let author_rows = sqlx::query(
                "SELECT id, mf_author_id, canonical_name, x_handle
                 FROM unified_authors
                 WHERE LOWER(canonical_name) LIKE LOWER(?1) OR LOWER(aliases_json) LIKE LOWER(?1) OR LOWER(COALESCE(x_handle, '')) LIKE LOWER(?1)
                 ORDER BY CASE WHEN mf_author_id IS NOT NULL THEN 0 ELSE 1 END, id ASC
                 LIMIT 6",
            )
            .bind(&like_pat)
            .fetch_all(&state.pool)
            .await?;

            let mut author_rankings = Vec::new();
            for r in author_rows {
                let uid: i64 = r.get("id");
                let mfid: Option<i64> = r.get("mf_author_id");
                author_rankings.push(json!({
                    "unified_author_id": uid,
                    "mf_author_id": mfid,
                    "name": r.get::<String, _>("canonical_name"),
                    "owned_count": 0,
                    "missing_count": 0,
                    "completion_rate": Value::Null,
                }));
            }

            // Matching MF work groups
            let group_rows = sqlx::query(
                "SELECT id, title, cover_url, providers_json, author_ids_json, latest_source_at
                 FROM mf_work_groups
                 WHERE LOWER(title) LIKE LOWER(?1) OR LOWER(tags_json) LIKE LOWER(?1)
                 ORDER BY latest_source_at DESC, id DESC
                 LIMIT 10",
            )
            .bind(&like_pat)
            .fetch_all(&state.pool)
            .await?;

            let mut seen_he_ids = HashSet::new();
            let mut items = Vec::new();
            for gr in group_rows {
                let gid: i64 = gr.get("id");
                let aids: Vec<i64> =
                    serde_json::from_str(gr.get::<String, _>("author_ids_json").as_str())
                        .unwrap_or_default();
                let link = group_links.get(&gid);
                let ownership = match link {
                    Some((own, hid, _, _)) => {
                        seen_he_ids.insert(*hid);
                        own.as_str()
                    }
                    None => "missing_known",
                };
                let reason = match ownership {
                    "owned_exact" => "双方已建立精确匹配（已入库）".to_string(),
                    "owned_probable" => "检测到疑似本地对应条目，建议确认关联".to_string(),
                    _ => "MangaFinder 已追踪到该作，本地 HE Manager 尚未入库".to_string(),
                };
                items.push(build_mf_item(
                    gid,
                    gr.get("title"),
                    gr.get("cover_url"),
                    gr.get::<String, _>("providers_json").as_str(),
                    &aids,
                    gr.get("latest_source_at"),
                    reason,
                    ownership,
                    he_pub,
                    mf_pub,
                    &mf_author_names,
                    &mf_to_unified,
                    &group_sources,
                    link,
                ));
            }

            // Matching HE Manager items not already covered
            let he_rows = sqlx::query(
                "SELECT id, title, media_type, cover_path, page_count, rating, favorite, view_status, artist, tags_json
                 FROM he_media
                 WHERE is_deleted = 0
                   AND (LOWER(title) LIKE LOWER(?1) OR LOWER(COALESCE(artist, '')) LIKE LOWER(?1) OR LOWER(tags_json) LIKE LOWER(?1))
                 ORDER BY favorite DESC, rating DESC, id DESC
                 LIMIT 10",
            )
            .bind(&like_pat)
            .fetch_all(&state.pool)
            .await?;

            for r in he_rows {
                let hid: i64 = r.get("id");
                if seen_he_ids.contains(&hid) || items.len() >= 18 {
                    continue;
                }
                let mtype: String = r.get("media_type");
                let cover_path: Option<String> = r.get("cover_path");
                let page_count: Option<i64> = r.get("page_count");
                items.push(json!({
                    "kind": "he_media",
                    "title": r.get::<String, _>("title"),
                    "subtitle": r.get::<Option<String>, _>("artist").unwrap_or_else(|| format!("HE {mtype}")),
                    "reason": "命中 HE Manager 本地馆藏（可直接打开阅读或编辑元数据）",
                    "ownership": "owned_exact",
                    "proxy_cover_url": he_proxy_thumb_url(cover_path.as_deref()),
                    "he_media_id": hid,
                    "he_deep_link": he_media_deep_link(he_pub, hid, &mtype),
                    "he_favorite": r.get::<i64, _>("favorite") != 0,
                    "he_rating": r.get::<i64, _>("rating"),
                    "he_view_status": r.get::<String, _>("view_status"),
                    "he_tags": serde_json::from_str::<Value>(r.get::<String, _>("tags_json").as_str()).unwrap_or_else(|_| json!([])),
                    "mf_group_id": null,
                    "mf_work_id": null,
                    "mf_provider": null,
                    "mf_providers": [],
                    "mf_deep_link": null,
                    "unified_author_id": null,
                    "meta": page_count.map(|p| format!("{p} 页")).unwrap_or_else(|| mtype.clone()),
                }));
            }

            Ok(Json(json!({
                "intent": intent.as_str(),
                "title": format!("跨项目分析：「{trimmed}」"),
                "summary": format!("在统一镜像索引中共命中 {} 位关联作者、{} 条跨项目作品结果。", author_rankings.len(), items.len()),
                "highlights": [
                    { "label": "关联作者", "value": author_rankings.len().to_string(), "tone": "primary" },
                    { "label": "命中作品", "value": items.len().to_string(), "tone": "neutral" }
                ],
                "author_rankings": author_rankings,
                "items": items,
                "action_links": [
                    { "label": "前往完整搜索页", "to": format!("/search?q={}", urlencoding::encode(trimmed)) }
                ],
                "suggested_prompts": SUGGESTED_PROMPTS,
            })))
        }
    }
}

pub async fn he_recommend_manga(
    _user: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<HeRecommendPayload>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let limit = payload.limit.unwrap_or(12).clamp(1, 24);
    let body = json!({
        "query": payload.query.trim(),
        "limit": limit,
        "avoid_tags": payload.avoid_tags,
        "preferred_tags": payload.preferred_tags,
    });
    let mut raw = state.he.recommend_manga(&cfg, body).await?;
    let he_pub = &cfg.he_manager_public_url;

    if let Some(arr) = raw
        .get_mut("recommendations")
        .and_then(|v| v.as_array_mut())
    {
        for item in arr.iter_mut() {
            let media_id = item
                .get("media")
                .and_then(|m| m.get("id"))
                .and_then(|v| v.as_i64());
            let media_type = item
                .get("media")
                .and_then(|m| m.get("media_type"))
                .and_then(|v| v.as_str())
                .unwrap_or("manga")
                .to_string();
            let cover_path = item
                .get("media")
                .and_then(|m| m.get("cover_path"))
                .and_then(|v| v.as_str())
                .map(str::to_string);

            if let Some(obj) = item.as_object_mut() {
                obj.insert(
                    "proxy_cover_url".to_string(),
                    json!(he_proxy_thumb_url(cover_path.as_deref())),
                );
                obj.insert(
                    "deep_link".to_string(),
                    media_id
                        .map(|id| json!(he_media_deep_link(he_pub, id, &media_type)))
                        .unwrap_or(Value::Null),
                );
            }
        }
    }

    Ok(Json(raw))
}

pub async fn he_list_sessions(
    _user: AuthUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let data = state.he.list_assistant_sessions(&cfg, 30).await?;
    Ok(Json(data))
}

pub async fn he_create_session(
    _user: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<CreateSessionPayload>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let title = if payload.title.trim().is_empty() {
        "He Desk 对话"
    } else {
        payload.title.trim()
    };
    let data = state.he.create_assistant_session(&cfg, title).await?;
    Ok(Json(data))
}

pub async fn he_delete_session(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let data = state.he.delete_assistant_session(&cfg, &id).await?;
    Ok(Json(data))
}

pub async fn he_session_messages(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let data = state.he.get_assistant_messages(&cfg, &id, 100).await?;
    Ok(Json(data))
}

pub async fn he_session_proposals(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let data = state.he.get_assistant_session_proposals(&cfg, &id, 50).await?;
    Ok(Json(data))
}

pub async fn he_submit_run(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(payload): Json<SubmitRunPayload>,
) -> Result<impl IntoResponse, AppError> {
    let input = payload.input.trim();
    if input.is_empty() {
        return Err(AppError::BadRequest("message input is required".to_string()));
    }
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let client_req_id = generate_uuid_v4();
    let data = state
        .he
        .submit_assistant_run(&cfg, &id, input, &client_req_id)
        .await?;
    Ok(Json(data))
}

pub async fn he_run_status(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let data = state.he.get_assistant_run(&cfg, &run_id).await?;
    Ok(Json(data))
}

pub async fn he_stop_run(
    _user: AuthUser,
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let data = state.he.stop_assistant_run(&cfg, &run_id).await?;
    Ok(Json(data))
}

pub async fn he_list_approvals(
    _user: AuthUser,
    State(state): State<AppState>,
    Query(q): Query<ApprovalsQuery>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let data = state.he.list_assistant_approvals(&cfg, &q.tab, 50).await?;
    Ok(Json(data))
}

pub async fn he_confirm_proposal(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(payload): Json<ConfirmHeProposalPayload>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let audit_body = json!({ "payload_hash": payload.payload_hash });
    match state
        .he
        .confirm_assistant_proposal(&cfg, &id, &payload.payload_hash)
        .await
    {
        Ok(resp) => {
            record_audit(
                &state,
                &user.username,
                "he_manager",
                "assistant_confirm_proposal",
                &id,
                &audit_body,
                "ok",
                None,
            )
            .await;
            Ok(Json(resp))
        }
        Err(e) => {
            record_audit(
                &state,
                &user.username,
                "he_manager",
                "assistant_confirm_proposal",
                &id,
                &audit_body,
                "error",
                Some(&e.to_string()),
            )
            .await;
            Err(e)
        }
    }
}

pub async fn he_reject_proposal(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let audit_body = json!({});
    match state.he.reject_assistant_proposal(&cfg, &id).await {
        Ok(resp) => {
            record_audit(
                &state,
                &user.username,
                "he_manager",
                "assistant_reject_proposal",
                &id,
                &audit_body,
                "ok",
                None,
            )
            .await;
            Ok(Json(resp))
        }
        Err(e) => {
            record_audit(
                &state,
                &user.username,
                "he_manager",
                "assistant_reject_proposal",
                &id,
                &audit_body,
                "error",
                Some(&e.to_string()),
            )
            .await;
            Err(e)
        }
    }
}

pub async fn mf_assistant_chat(
    _user: AuthUser,
    State(state): State<AppState>,
    Json(payload): Json<MfChatPayload>,
) -> Result<impl IntoResponse, AppError> {
    if payload.messages.is_empty() {
        return Err(AppError::BadRequest("messages must not be empty".to_string()));
    }
    if payload.messages.last().map(|m| m.role.as_str()) != Some("user") {
        return Err(AppError::BadRequest(
            "last message role must be user".to_string(),
        ));
    }
    let clean_messages: Vec<Value> = payload
        .messages
        .into_iter()
        .map(|m| {
            let role = if m.role == "assistant" { "assistant" } else { "user" };
            json!({
                "role": role,
                "content": m.content.trim(),
            })
        })
        .collect();
    if clean_messages
        .iter()
        .any(|m| m.get("content").and_then(|v| v.as_str()).unwrap_or("").is_empty())
    {
        return Err(AppError::BadRequest(
            "message content cannot be empty".to_string(),
        ));
    }

    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let data = state
        .mf
        .assistant_chat(&cfg, Value::Array(clean_messages))
        .await?;
    Ok(Json(data))
}

pub async fn mf_confirm_proposal(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let cfg = load_runtime_settings(&state.pool, &state.config).await?;
    let audit_body = json!({});
    match state.mf.confirm_assistant_proposal(&cfg, &id).await {
        Ok(resp) => {
            record_audit(
                &state,
                &user.username,
                "mangafinder",
                "assistant_confirm_proposal",
                &id,
                &audit_body,
                "ok",
                None,
            )
            .await;
            Ok(Json(resp))
        }
        Err(e) => {
            record_audit(
                &state,
                &user.username,
                "mangafinder",
                "assistant_confirm_proposal",
                &id,
                &audit_body,
                "error",
                Some(&e.to_string()),
            )
            .await;
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_v4_has_valid_rfc4122_format() {
        let id = generate_uuid_v4();
        let parts: Vec<&str> = id.split('-').collect();
        assert_eq!(parts.len(), 5);
        assert_eq!(parts[0].len(), 8);
        assert_eq!(parts[1].len(), 4);
        assert_eq!(parts[2].len(), 4);
        assert_eq!(parts[3].len(), 4);
        assert_eq!(parts[4].len(), 12);
        assert!(id.chars().all(|c| c == '-' || c.is_ascii_hexdigit()));
        assert_eq!(parts[2].chars().next(), Some('4'));
        let variant = parts[3].chars().next().unwrap();
        assert!(matches!(variant, '8' | '9' | 'a' | 'b'));
    }

    #[test]
    fn classify_cross_intent_routes_queries_accurately() {
        assert_eq!(
            classify_cross_intent("哪些作者缺失作品最多？", None),
            CrossIntent::MissingSummary
        );
        assert_eq!(
            classify_cross_intent("今晚适合读什么未读高分漫画？", None),
            CrossIntent::RecommendTonight
        );
        assert_eq!(
            classify_cross_intent("C108 有哪些新刊预告？", None),
            CrossIntent::UpcomingReleases
        );
        assert_eq!(
            classify_cross_intent("做一次馆藏健康巡检检查重复和丢失", None),
            CrossIntent::LibraryHealth
        );
        assert_eq!(
            classify_cross_intent("mignon", None),
            CrossIntent::CrossSearch
        );
        assert_eq!(
            classify_cross_intent("mignon", Some("missing_summary")),
            CrossIntent::MissingSummary
        );
    }
}
