use chrono::Utc;
use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use std::collections::{HashMap, HashSet};

static RE_NHENTAI: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)nhentai\.net/g/(\d+)").expect("valid nhentai regex"));
static RE_WNACG_HOST: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)(?:wnacg|wn\d+)\.[a-z0-9.-]+").expect("valid wnacg host regex")
});
static RE_WNACG_AID: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)(?:aid-|/aid/)(\d+)").expect("valid wnacg aid regex"));
static RE_BRACKETS: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(\[[^\]]*\]|\([^\)]*\)|【[^】]*】|（[^）]*）|《[^》]*》|〈[^〉]*〉)")
        .expect("valid brackets regex")
});

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReconcileStats {
    pub unified_authors: usize,
    pub author_links_auto: usize,
    pub author_links_suggested: usize,
    pub work_links_exact: usize,
    pub work_links_probable: usize,
}

pub fn canonical_source_key_from_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(caps) = RE_NHENTAI.captures(trimmed) {
        if let Some(id) = caps.get(1) {
            return Some(format!("nhentai:{}", id.as_str()));
        }
    }
    if RE_WNACG_HOST.is_match(trimmed) {
        if let Some(caps) = RE_WNACG_AID.captures(trimmed) {
            if let Some(id) = caps.get(1) {
                return Some(format!("wnacg:{}", id.as_str()));
            }
        }
    }
    None
}

pub fn canonical_source_key_from_provider(provider: &str, external_id: &str) -> Option<String> {
    let p = provider.trim().to_ascii_lowercase();
    let eid = external_id.trim();
    if eid.is_empty() {
        return None;
    }
    match p.as_str() {
        "nhentai" | "wnacg" => Some(format!("{p}:{eid}")),
        _ => None,
    }
}

fn fold_char(c: char) -> char {
    let folded_width = match c {
        '\u{3000}' => ' ',
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
        _ => c,
    };
    let lower = folded_width.to_ascii_lowercase();
    // Common Traditional <-> Simplified / Kyujitai <-> Shinjitai folds for doujinshi matching
    match lower {
        '絵' => '绘',
        '亜' => '亚',
        '桜' => '樱',
        '龍' => '龙',
        '竜' => '龙',
        '黒' => '黑',
        '沢' => '泽',
        '斎' => '斋',
        '邊' => '边',
        '辺' => '边',
        '島' => '岛',
        '鳥' => '鸟',
        '葉' => '叶',
        '東' => '东',
        '愛' => '爱',
        '華' => '华',
        '夢' => '梦',
        '風' => '风',
        '雲' => '云',
        '蒼' => '苍',
        '紅' => '红',
        '銀' => '银',
        '鈴' => '铃',
        '鉄' => '铁',
        '姫' => '姬',
        '恋' => '恋',
        '涙' => '泪',
        '声' => '声',
        '楽' => '乐',
        '画' => '画',
        '書' => '书',
        '館' => '馆',
        '園' => '园',
        '組' => '组',
        '団' => '团',
        '会' => '会',
        '語' => '语',
        '訳' => '译',
        '編' => '编',
        '総' => '总',
        '巻' => '卷',
        '話' => '话',
        '無' => '无',
        '変' => '变',
        '壊' => '坏',
        '悪' => '恶',
        '堕' => '堕',
        '絶' => '绝',
        '処' => '处',
        '学' => '学',
        '実' => '实',
        '体' => '体',
        '気' => '气',
        '戦' => '战',
        '闘' => '斗',
        '剣' => '剑',
        '銃' => '枪',
        '車' => '车',
        '電' => '电',
        '機' => '机',
        '動' => '动',
        '闇' => '暗',
        '緑' => '绿',
        '黄' => '黄',
        '梅' => '梅',
        '蘭' => '兰',
        '蓮' => '莲',
        '楓' => '枫',
        '菓' => '果',
        '餅' => '饼',
        '飯' => '饭',
        '魚' => '鱼',
        '犬' => '犬',
        '兎' => '兔',
        '馬' => '马',
        '豚' => '猪',
        '鯨' => '鲸',
        '鮫' => '鲨',
        '鳳' => '凤',
        '鶴' => '鹤',
        '亀' => '龟',
        '鷹' => '鹰',
        '烏' => '乌',
        '鴉' => '鸦',
        '鳩' => '鸠',
        '漢' => '汉',
        '翻' => '翻',
        '重' => '重',
        '嵌' => '嵌',
        '修' => '修',
        '正' => '正',
        '國' => '国',
        '国' => '国',
        '広' => '广',
        '廣' => '广',
        '発' => '发',
        '發' => '发',
        '見' => '见',
        '観' => '观',
        '読' => '读',
        '讀' => '读',
        '買' => '买',
        '売' => '卖',
        '開' => '开',
        '閉' => '闭',
        '関' => '关',
        '門' => '门',
        '間' => '间',
        '時' => '时',
        '長' => '长',
        '張' => '张',
        '強' => '强',
        '帰' => '归',
        '歸' => '归',
        '来' => '来',
        '來' => '来',
        '転' => '转',
        '轉' => '转',
        '軽' => '轻',
        '輪' => '轮',
        '軍' => '军',
        '連' => '连',
        '進' => '进',
        '違' => '违',
        '遠' => '远',
        '選' => '选',
        '還' => '还',
        '錯' => '错',
        '録' => '录',
        '鏡' => '镜',
        '陽' => '阳',
        '陰' => '阴',
        '階' => '阶',
        '際' => '际',
        '隠' => '隐',
        '離' => '离',
        '難' => '难',
        '霊' => '灵',
        '静' => '静',
        '響' => '响',
        '頁' => '页',
        '頭' => '头',
        '題' => '题',
        '顔' => '颜',
        '願' => '愿',
        '類' => '类',
        '飛' => '飞',
        '食' => '食',
        '飲' => '饮',
        '飾' => '饰',
        '飼' => '饲',
        '駅' => '站',
        '髪' => '发',
        '鳴' => '鸣',
        '麗' => '丽',
        '点' => '点',
        '齊' => '齐',
        '斉' => '齐',
        other => other,
    }
}

pub fn normalize_title_core(input: &str) -> String {
    let halfwidth: String = input.chars().map(fold_char).collect();
    let stripped = RE_BRACKETS.replace_all(&halfwidth, " ");
    let compact: String = stripped
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    if !compact.is_empty() {
        return compact;
    }
    // Fallback if entire string was wrapped in brackets
    halfwidth.chars().filter(|c| c.is_alphanumeric()).collect()
}

pub fn normalize_identity_key(input: &str) -> String {
    let halfwidth: String = input.chars().map(fold_char).collect();
    let no_at = halfwidth.trim().trim_start_matches('@');
    let stripped = RE_BRACKETS.replace_all(no_at, " ");
    let compact: String = stripped.chars().filter(|c| c.is_alphanumeric()).collect();
    if !compact.is_empty() {
        compact
    } else {
        no_at.chars().filter(|c| c.is_alphanumeric()).collect()
    }
}

pub fn dice_bigram_similarity(a: &str, b: &str) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let ca: Vec<char> = a.chars().collect();
    let cb: Vec<char> = b.chars().collect();
    if ca.len() < 2 || cb.len() < 2 {
        return if ca == cb { 1.0 } else { 0.0 };
    }
    let mut bigrams_a: HashMap<(char, char), usize> = HashMap::new();
    for w in ca.windows(2) {
        *bigrams_a.entry((w[0], w[1])).or_insert(0) += 1;
    }
    let mut intersection = 0usize;
    for w in cb.windows(2) {
        if let Some(cnt) = bigrams_a.get_mut(&(w[0], w[1])) {
            if *cnt > 0 {
                *cnt -= 1;
                intersection += 1;
            }
        }
    }
    let total = (ca.len() - 1) + (cb.len() - 1);
    (2.0 * intersection as f64) / (total as f64)
}

#[derive(Debug, Clone)]
struct MfAuthorRow {
    id: i64,
    name: String,
    aliases: Vec<String>,
    circle_names: Vec<String>,
    query_names: Vec<String>,
    x_handle: Option<String>,
}

#[derive(Debug, Clone)]
struct HeCreatorRow {
    creator_key: String,
    kind: String,
    screen_name: Option<String>,
    display_name: Option<String>,
}

pub async fn reconcile_all(pool: &SqlitePool) -> Result<ReconcileStats, sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    let mut stats = ReconcileStats::default();

    // 1. Load MangaFinder authors
    let mf_rows = sqlx::query(
        "SELECT id, name, aliases_json, circle_names_json, provider_query_names_json, avatar_url, x_handle
         FROM mf_authors ORDER BY id ASC",
    )
    .fetch_all(pool)
    .await?;

    let mut mf_authors = Vec::with_capacity(mf_rows.len());
    let mut mf_to_unified = HashMap::<i64, i64>::new();

    for r in mf_rows {
        let id: i64 = r.get("id");
        let name: String = r.get("name");
        let aliases: Vec<String> =
            serde_json::from_str(r.get::<String, _>("aliases_json").as_str()).unwrap_or_default();
        let circle_names: Vec<String> =
            serde_json::from_str(r.get::<String, _>("circle_names_json").as_str())
                .unwrap_or_default();
        let pqn: serde_json::Value =
            serde_json::from_str(r.get::<String, _>("provider_query_names_json").as_str())
                .unwrap_or_default();
        let mut query_names = Vec::new();
        if let Some(obj) = pqn.as_object() {
            for v in obj.values() {
                if let Some(s) = v.as_str() {
                    if !s.trim().is_empty() {
                        query_names.push(s.to_string());
                    }
                }
            }
        }
        let avatar_url: Option<String> = r.get("avatar_url");
        let x_handle: Option<String> = r.get("x_handle");
        let norm_name = normalize_identity_key(&name);

        let aliases_json = serde_json::to_string(&aliases).unwrap_or_else(|_| "[]".to_string());
        let circles_json =
            serde_json::to_string(&circle_names).unwrap_or_else(|_| "[]".to_string());

        sqlx::query(
            "INSERT INTO unified_authors (canonical_name, normalized_name, mf_author_id, avatar_url, x_handle, aliases_json, circle_names_json, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(mf_author_id) DO UPDATE SET
                canonical_name = excluded.canonical_name,
                normalized_name = excluded.normalized_name,
                avatar_url = excluded.avatar_url,
                x_handle = excluded.x_handle,
                aliases_json = excluded.aliases_json,
                circle_names_json = excluded.circle_names_json,
                updated_at = excluded.updated_at",
        )
        .bind(&name)
        .bind(&norm_name)
        .bind(id)
        .bind(&avatar_url)
        .bind(&x_handle)
        .bind(&aliases_json)
        .bind(&circles_json)
        .bind(&now)
        .execute(pool)
        .await?;

        let uid: i64 = sqlx::query_scalar("SELECT id FROM unified_authors WHERE mf_author_id = ?1")
            .bind(id)
            .fetch_one(pool)
            .await?;
        mf_to_unified.insert(id, uid);

        mf_authors.push(MfAuthorRow {
            id,
            name,
            aliases,
            circle_names,
            query_names,
            x_handle,
        });
    }

    // Remove unified_authors pointing to deleted mf_authors
    if mf_authors.is_empty() {
        sqlx::query("DELETE FROM unified_authors WHERE mf_author_id IS NOT NULL")
            .execute(pool)
            .await?;
    } else {
        let valid_mf_ids: HashSet<i64> = mf_authors.iter().map(|a| a.id).collect();
        let existing_mf_rows = sqlx::query(
            "SELECT id, mf_author_id FROM unified_authors WHERE mf_author_id IS NOT NULL",
        )
        .fetch_all(pool)
        .await?;
        for r in existing_mf_rows {
            let uid: i64 = r.get("id");
            let mfid: i64 = r.get("mf_author_id");
            if !valid_mf_ids.contains(&mfid) {
                sqlx::query("DELETE FROM unified_authors WHERE id = ?1")
                    .bind(uid)
                    .execute(pool)
                    .await?;
            }
        }
    }

    // 2. Load HE creators
    let he_creator_rows = sqlx::query(
        "SELECT creator_key, kind, screen_name, display_name, cover_path FROM he_creators",
    )
    .fetch_all(pool)
    .await?;
    let mut he_creators = Vec::with_capacity(he_creator_rows.len());
    for r in he_creator_rows {
        he_creators.push(HeCreatorRow {
            creator_key: r.get("creator_key"),
            kind: r.get("kind"),
            screen_name: r.get("screen_name"),
            display_name: r.get("display_name"),
        });
    }
    let valid_he_keys: HashSet<String> = he_creators.iter().map(|c| c.creator_key.clone()).collect();

    // Load existing author_links so we preserve manual_confirmed / manual_rejected
    let existing_author_links = sqlx::query(
        "SELECT id, unified_author_id, he_creator_key, status FROM author_links",
    )
    .fetch_all(pool)
    .await?;
    let mut manual_author_status = HashMap::<(i64, String), String>::new();
    let mut active_he_keys_linked_to_mf = HashSet::<String>::new();
    for r in existing_author_links {
        let uid: i64 = r.get("unified_author_id");
        let hkey: String = r.get("he_creator_key");
        let st: String = r.get("status");
        if !valid_he_keys.contains(&hkey) {
            sqlx::query("DELETE FROM author_links WHERE id = ?1")
                .bind(r.get::<i64, _>("id"))
                .execute(pool)
                .await?;
            continue;
        }
        if st == "manual_confirmed" || st == "manual_rejected" {
            manual_author_status.insert((uid, hkey.clone()), st.clone());
            if st == "manual_confirmed" {
                let is_mf: Option<i64> =
                    sqlx::query_scalar("SELECT mf_author_id FROM unified_authors WHERE id = ?1")
                        .bind(uid)
                        .fetch_optional(pool)
                        .await?
                        .flatten();
                if is_mf.is_some() {
                    active_he_keys_linked_to_mf.insert(hkey);
                }
            }
        }
    }

    // Match MangaFinder authors -> HE creators (Tier 1 & Tier 2)
    for mf in &mf_authors {
        let Some(&uid) = mf_to_unified.get(&mf.id) else {
            continue;
        };
        let mf_x_norm = mf
            .x_handle
            .as_deref()
            .map(|s| s.trim().trim_start_matches('@').to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        let mf_name_norm = normalize_identity_key(&mf.name);
        let mf_alias_norms: Vec<String> = mf
            .aliases
            .iter()
            .chain(mf.query_names.iter())
            .map(|s| normalize_identity_key(s))
            .filter(|s| !s.is_empty())
            .collect();
        let mf_circle_norms: Vec<String> = mf
            .circle_names
            .iter()
            .map(|s| normalize_identity_key(s))
            .filter(|s| !s.is_empty())
            .collect();

        for hc in &he_creators {
            if let Some(st) = manual_author_status.get(&(uid, hc.creator_key.clone())) {
                if st == "manual_rejected" || st == "manual_confirmed" {
                    continue;
                }
            }

            let mut matched: Option<(&str, f64, serde_json::Value)> = None;

            if hc.kind == "x" {
                if let (Some(mx), Some(sn)) = (&mf_x_norm, &hc.screen_name) {
                    let hc_x = sn.trim().trim_start_matches('@').to_ascii_lowercase();
                    if !hc_x.is_empty() && &hc_x == mx {
                        matched = Some((
                            "x_handle_exact",
                            1.0,
                            serde_json::json!([{
                                "type": "x_handle_exact",
                                "mf_x_handle": mf.x_handle,
                                "he_screen_name": sn
                            }]),
                        ));
                    }
                }
            }

            if matched.is_none() {
                let candidates = [
                    hc.display_name.as_deref().unwrap_or(""),
                    hc.screen_name.as_deref().unwrap_or(""),
                ];
                for raw in candidates {
                    let hnorm = normalize_identity_key(raw);
                    if hnorm.is_empty() {
                        continue;
                    }
                    if !mf_name_norm.is_empty() && hnorm == mf_name_norm {
                        matched = Some((
                            "name_exact",
                            0.95,
                            serde_json::json!([{
                                "type": "name_exact",
                                "mf_name": mf.name,
                                "he_name": raw,
                                "normalized": hnorm
                            }]),
                        ));
                        break;
                    }
                    if mf_alias_norms.iter().any(|a| a == &hnorm) {
                        matched = Some((
                            "alias_exact",
                            0.93,
                            serde_json::json!([{
                                "type": "alias_exact",
                                "mf_aliases": mf.aliases,
                                "he_name": raw,
                                "normalized": hnorm
                            }]),
                        ));
                        break;
                    }
                    if mf_circle_norms.iter().any(|c| c == &hnorm) {
                        matched = Some((
                            "circle_exact",
                            0.90,
                            serde_json::json!([{
                                "type": "circle_exact",
                                "mf_circles": mf.circle_names,
                                "he_name": raw,
                                "normalized": hnorm
                            }]),
                        ));
                        break;
                    }
                }
            }

            if let Some((method, conf, evidence)) = matched {
                let ev_json = serde_json::to_string(&evidence).unwrap_or_else(|_| "[]".to_string());
                sqlx::query(
                    "INSERT INTO author_links (unified_author_id, he_creator_key, match_method, confidence, status, evidence_json, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, 'auto_verified', ?5, ?6, ?6)
                     ON CONFLICT(unified_author_id, he_creator_key) DO UPDATE SET
                        match_method = excluded.match_method,
                        confidence = excluded.confidence,
                        status = CASE WHEN author_links.status IN ('manual_confirmed', 'manual_rejected') THEN author_links.status ELSE 'auto_verified' END,
                        evidence_json = excluded.evidence_json,
                        updated_at = excluded.updated_at",
                )
                .bind(uid)
                .bind(&hc.creator_key)
                .bind(method)
                .bind(conf)
                .bind(ev_json)
                .bind(&now)
                .execute(pool)
                .await?;
                active_he_keys_linked_to_mf.insert(hc.creator_key.clone());
            }
        }
    }

    // 3. Work Matching Pass 1: Exact source key match
    let exact_rows = sqlx::query(
        "SELECT DISTINCT
            mws.group_id AS mf_group_id,
            mws.work_id AS mf_work_id,
            mws.canonical_source_key AS source_key,
            mws.source_url AS mf_source_url,
            hm.id AS he_media_id,
            hm.source_url AS he_source_url,
            hm.artist AS he_artist
         FROM mf_work_sources mws
         JOIN he_media hm ON hm.canonical_source_key = mws.canonical_source_key
         WHERE mws.group_id IS NOT NULL
           AND mws.canonical_source_key IS NOT NULL
           AND hm.is_deleted = 0",
    )
    .fetch_all(pool)
    .await?;

    let mut exact_matched_groups = HashSet::<i64>::new();
    let mut exact_pairs = HashSet::<(i64, i64)>::new();
    let mut cooccurrence_evidence = HashMap::<(i64, String), Vec<String>>::new();

    for r in &exact_rows {
        let gid: i64 = r.get("mf_group_id");
        let wid: i64 = r.get("mf_work_id");
        let hid: i64 = r.get("he_media_id");
        let skey: String = r.get("source_key");
        let mf_url: Option<String> = r.get("mf_source_url");
        let he_url: Option<String> = r.get("he_source_url");
        let he_artist: Option<String> = r.get("he_artist");

        exact_matched_groups.insert(gid);
        exact_pairs.insert((gid, hid));

        let ev_json = serde_json::to_string(&serde_json::json!([{
            "type": "source_key_exact",
            "source_key": skey,
            "mf_source_url": mf_url,
            "he_source_url": he_url,
        }]))
        .unwrap_or_else(|_| "[]".to_string());

        sqlx::query(
            "INSERT INTO work_links (mf_group_id, mf_work_id, canonical_source_key, he_media_id, link_kind, match_method, confidence, status, evidence_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 'owned_exact', 'source_key_exact', 1.0, 'auto_verified', ?5, ?6, ?6)
             ON CONFLICT(mf_group_id, he_media_id) DO UPDATE SET
                mf_work_id = excluded.mf_work_id,
                canonical_source_key = excluded.canonical_source_key,
                link_kind = CASE WHEN work_links.status IN ('manual_confirmed', 'manual_rejected') THEN work_links.link_kind ELSE 'owned_exact' END,
                match_method = CASE WHEN work_links.status IN ('manual_confirmed', 'manual_rejected') THEN work_links.match_method ELSE 'source_key_exact' END,
                confidence = CASE WHEN work_links.status IN ('manual_confirmed', 'manual_rejected') THEN work_links.confidence ELSE 1.0 END,
                status = CASE WHEN work_links.status IN ('manual_confirmed', 'manual_rejected') THEN work_links.status ELSE 'auto_verified' END,
                evidence_json = excluded.evidence_json,
                updated_at = excluded.updated_at",
        )
        .bind(gid)
        .bind(wid)
        .bind(&skey)
        .bind(hid)
        .bind(ev_json)
        .bind(&now)
        .execute(pool)
        .await?;

        if let Some(artist) = he_artist {
            let trimmed = artist.trim();
            if !trimmed.is_empty() {
                let hkey = format!("a:{trimmed}");
                if valid_he_keys.contains(&hkey) {
                    cooccurrence_evidence
                        .entry((gid, hkey))
                        .or_default()
                        .push(skey);
                }
            }
        }
    }

    // Tier 3 Author Co-occurrence Suggestions
    if !cooccurrence_evidence.is_empty() {
        let group_authors_rows =
            sqlx::query("SELECT id, author_ids_json FROM mf_work_groups")
                .fetch_all(pool)
                .await?;
        let mut group_to_authors = HashMap::<i64, Vec<i64>>::new();
        for r in group_authors_rows {
            let gid: i64 = r.get("id");
            let aids: Vec<i64> =
                serde_json::from_str(r.get::<String, _>("author_ids_json").as_str())
                    .unwrap_or_default();
            group_to_authors.insert(gid, aids);
        }

        let mut pair_keys = HashMap::<(i64, String), Vec<String>>::new();
        for ((gid, hkey), keys) in cooccurrence_evidence {
            if let Some(aids) = group_to_authors.get(&gid) {
                for aid in aids {
                    if let Some(&uid) = mf_to_unified.get(aid) {
                        pair_keys
                            .entry((uid, hkey.clone()))
                            .or_default()
                            .extend(keys.clone());
                    }
                }
            }
        }

        for ((uid, hkey), mut keys) in pair_keys {
            if active_he_keys_linked_to_mf.contains(&hkey) {
                continue;
            }
            if manual_author_status.contains_key(&(uid, hkey.clone())) {
                continue;
            }
            keys.sort();
            keys.dedup();
            let ev_json = serde_json::to_string(&serde_json::json!([{
                "type": "work_cooccurrence",
                "shared_source_keys": keys,
                "he_creator_key": hkey,
            }]))
            .unwrap_or_else(|_| "[]".to_string());

            sqlx::query(
                "INSERT INTO author_links (unified_author_id, he_creator_key, match_method, confidence, status, evidence_json, created_at, updated_at)
                 VALUES (?1, ?2, 'work_cooccurrence', 0.85, 'suggested', ?3, ?4, ?4)
                 ON CONFLICT(unified_author_id, he_creator_key) DO NOTHING",
            )
            .bind(uid)
            .bind(&hkey)
            .bind(ev_json)
            .bind(&now)
            .execute(pool)
            .await?;
        }
    }

    // 4. Standalone unified_authors for unlinked HE creators (with stable IDs)
    for hc in &he_creators {
        if active_he_keys_linked_to_mf.contains(&hc.creator_key) {
            // Clean up any stale standalone unified_author row if this creator is now linked to an mf_author
            let stale_uid: Option<i64> = sqlx::query_scalar(
                "SELECT ua.id FROM unified_authors ua
                 JOIN author_links al ON al.unified_author_id = ua.id
                 WHERE ua.mf_author_id IS NULL AND al.he_creator_key = ?1",
            )
            .bind(&hc.creator_key)
            .fetch_optional(pool)
            .await?;
            if let Some(uid) = stale_uid {
                sqlx::query("DELETE FROM unified_authors WHERE id = ?1")
                    .bind(uid)
                    .execute(pool)
                    .await?;
            }
            continue;
        }

        let display = hc
            .display_name
            .as_deref()
            .or(hc.screen_name.as_deref())
            .unwrap_or(&hc.creator_key)
            .to_string();
        let norm = normalize_identity_key(&display);
        let x_handle = if hc.kind == "x" {
            hc.screen_name.clone()
        } else {
            None
        };

        let existing_uid: Option<i64> = sqlx::query_scalar(
            "SELECT ua.id FROM unified_authors ua
             JOIN author_links al ON al.unified_author_id = ua.id
             WHERE ua.mf_author_id IS NULL AND al.he_creator_key = ?1",
        )
        .bind(&hc.creator_key)
        .fetch_optional(pool)
        .await?;

        let uid = if let Some(uid) = existing_uid {
            sqlx::query(
                "UPDATE unified_authors SET canonical_name = ?1, normalized_name = ?2, x_handle = ?3, updated_at = ?4 WHERE id = ?5",
            )
            .bind(&display)
            .bind(&norm)
            .bind(&x_handle)
            .bind(&now)
            .bind(uid)
            .execute(pool)
            .await?;
            uid
        } else {
            let res = sqlx::query(
                "INSERT INTO unified_authors (canonical_name, normalized_name, mf_author_id, avatar_url, x_handle, aliases_json, circle_names_json, updated_at)
                 VALUES (?1, ?2, NULL, NULL, ?3, '[]', '[]', ?4)",
            )
            .bind(&display)
            .bind(&norm)
            .bind(&x_handle)
            .bind(&now)
            .execute(pool)
            .await?;
            let new_uid = res.last_insert_rowid();
            sqlx::query(
                "INSERT INTO author_links (unified_author_id, he_creator_key, match_method, confidence, status, evidence_json, created_at, updated_at)
                 VALUES (?1, ?2, 'he_only', 1.0, 'auto_verified', '[]', ?3, ?3)",
            )
            .bind(new_uid)
            .bind(&hc.creator_key)
            .bind(&now)
            .execute(pool)
            .await?;
            new_uid
        };
        let _ = uid;
    }

    // 5. Work Matching Pass 2: Probable title similarity for unmatched MangaFinder work groups
    let active_author_links = sqlx::query(
        "SELECT ua.mf_author_id, al.he_creator_key
         FROM author_links al
         JOIN unified_authors ua ON ua.id = al.unified_author_id
         WHERE ua.mf_author_id IS NOT NULL
           AND al.status IN ('auto_verified', 'manual_confirmed')",
    )
    .fetch_all(pool)
    .await?;

    let mut mf_author_to_he_artists = HashMap::<i64, Vec<String>>::new();
    for r in active_author_links {
        let mfid: i64 = r.get("mf_author_id");
        let hkey: String = r.get("he_creator_key");
        if let Some(artist) = hkey.strip_prefix("a:") {
            mf_author_to_he_artists
                .entry(mfid)
                .or_default()
                .push(artist.to_string());
        }
    }

    let existing_work_links =
        sqlx::query("SELECT id, mf_group_id, he_media_id, status FROM work_links")
            .fetch_all(pool)
            .await?;
    let mut confirmed_groups = exact_matched_groups.clone();
    let mut rejected_work_pairs = HashSet::<(i64, i64)>::new();
    for r in existing_work_links {
        let gid: i64 = r.get("mf_group_id");
        let hid: i64 = r.get("he_media_id");
        let st: String = r.get("status");
        if st == "manual_confirmed" {
            confirmed_groups.insert(gid);
        } else if st == "manual_rejected" {
            rejected_work_pairs.insert((gid, hid));
        }
    }

    let he_manga_rows = sqlx::query(
        "SELECT id, title, normalized_title, artist, page_count
         FROM he_media
         WHERE is_deleted = 0 AND media_type = 'manga'",
    )
    .fetch_all(pool)
    .await?;

    #[derive(Clone)]
    struct HeMangaCandidate {
        id: i64,
        title: String,
        norm: String,
        artist: Option<String>,
        page_count: Option<i64>,
    }

    let he_candidates: Vec<HeMangaCandidate> = he_manga_rows
        .into_iter()
        .map(|r| {
            let title: String = r.get("title");
            let norm = normalize_title_core(&title);
            HeMangaCandidate {
                id: r.get("id"),
                title,
                norm,
                artist: r.get("artist"),
                page_count: r.get("page_count"),
            }
        })
        .filter(|c| c.norm.chars().count() >= 4)
        .collect();

    let mf_groups_rows = sqlx::query("SELECT id, title, author_ids_json FROM mf_work_groups")
        .fetch_all(pool)
        .await?;

    let mut valid_group_ids = HashSet::<i64>::new();
    for r in mf_groups_rows {
        let gid: i64 = r.get("id");
        valid_group_ids.insert(gid);
        if confirmed_groups.contains(&gid) {
            continue;
        }
        let mf_title: String = r.get("title");
        let mf_norm = normalize_title_core(&mf_title);
        if mf_norm.chars().count() < 5 {
            continue;
        }
        let author_ids: Vec<i64> =
            serde_json::from_str(r.get::<String, _>("author_ids_json").as_str())
                .unwrap_or_default();
        let linked_artists: Vec<String> = author_ids
            .iter()
            .filter_map(|aid| mf_author_to_he_artists.get(aid))
            .flatten()
            .cloned()
            .collect();

        let mut best: Option<(f64, &HeMangaCandidate)> = None;
        for cand in &he_candidates {
            if rejected_work_pairs.contains(&(gid, cand.id)) {
                continue;
            }
            let same_artist = match &cand.artist {
                Some(a) => linked_artists.iter().any(|la| la == a),
                None => false,
            };
            if !same_artist && mf_norm.chars().count() < 8 {
                continue;
            }
            let sim = dice_bigram_similarity(&mf_norm, &cand.norm);
            let threshold = if same_artist { 0.80 } else { 0.88 };
            if sim >= threshold {
                if best.as_ref().map(|(b, _)| sim > *b).unwrap_or(true) {
                    best = Some((sim, cand));
                }
            }
        }

        if let Some((sim, cand)) = best {
            let ev_json = serde_json::to_string(&serde_json::json!([{
                "type": "title_similarity",
                "similarity": (sim * 1000.0).round() / 1000.0,
                "mf_title": mf_title,
                "he_title": cand.title,
                "mf_normalized": mf_norm,
                "he_normalized": cand.norm,
                "he_page_count": cand.page_count,
            }]))
            .unwrap_or_else(|_| "[]".to_string());

            sqlx::query(
                "INSERT INTO work_links (mf_group_id, mf_work_id, canonical_source_key, he_media_id, link_kind, match_method, confidence, status, evidence_json, created_at, updated_at)
                 VALUES (?1, NULL, NULL, ?2, 'owned_probable', 'title_similarity', ?3, 'suggested', ?4, ?5, ?5)
                 ON CONFLICT(mf_group_id, he_media_id) DO UPDATE SET
                    confidence = CASE WHEN work_links.status IN ('manual_confirmed', 'manual_rejected') THEN work_links.confidence ELSE excluded.confidence END,
                    evidence_json = excluded.evidence_json,
                    updated_at = excluded.updated_at",
            )
            .bind(gid)
            .bind(cand.id)
            .bind(sim)
            .bind(ev_json)
            .bind(&now)
            .execute(pool)
            .await?;
        }
    }

    // Prune stale auto/suggested work_links referencing deleted groups or deleted media
    let all_wl = sqlx::query("SELECT id, mf_group_id, he_media_id, status FROM work_links")
        .fetch_all(pool)
        .await?;
    let valid_he_ids: HashSet<i64> = sqlx::query_scalar("SELECT id FROM he_media WHERE is_deleted = 0")
        .fetch_all(pool)
        .await?
        .into_iter()
        .collect();
    for r in all_wl {
        let id: i64 = r.get("id");
        let gid: i64 = r.get("mf_group_id");
        let hid: i64 = r.get("he_media_id");
        let st: String = r.get("status");
        if (!valid_group_ids.contains(&gid) || !valid_he_ids.contains(&hid))
            && st != "manual_confirmed"
        {
            sqlx::query("DELETE FROM work_links WHERE id = ?1")
                .bind(id)
                .execute(pool)
                .await?;
        }
    }

    stats.unified_authors = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM unified_authors")
        .fetch_one(pool)
        .await? as usize;
    stats.author_links_auto = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM author_links WHERE status IN ('auto_verified', 'manual_confirmed')",
    )
    .fetch_one(pool)
    .await? as usize;
    stats.author_links_suggested = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM author_links WHERE status = 'suggested'",
    )
    .fetch_one(pool)
    .await? as usize;
    stats.work_links_exact = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM work_links WHERE link_kind = 'owned_exact' AND status != 'manual_rejected'",
    )
    .fetch_one(pool)
    .await? as usize;
    stats.work_links_probable = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM work_links WHERE link_kind = 'owned_probable' AND status = 'suggested'",
    )
    .fetch_one(pool)
    .await? as usize;

    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_source_keys_handle_mirrors() {
        assert_eq!(
            canonical_source_key_from_url("https://nhentai.net/g/512345/").as_deref(),
            Some("nhentai:512345")
        );
        assert_eq!(
            canonical_source_key_from_url("https://www.wnacg.com/photos-index-aid-380488.html")
                .as_deref(),
            Some("wnacg:380488")
        );
        assert_eq!(
            canonical_source_key_from_url("https://www.wn08.cfd/photos-index-aid-380488.html")
                .as_deref(),
            Some("wnacg:380488")
        );
        assert_eq!(
            canonical_source_key_from_provider("wnacg", "380488").as_deref(),
            Some("wnacg:380488")
        );
        assert_eq!(
            canonical_source_key_from_url("https://example.com/foo"),
            None
        );
    }

    #[test]
    fn title_normalization_strips_doujin_brackets_and_folds_variants() {
        let a = normalize_title_core("[mignon] (C105) 透けおなか 総集編 [中国翻訳] [DL版]");
        let b = normalize_title_core("透けおなか総集編");
        assert_eq!(a, b);
    }

    #[test]
    fn dice_similarity_detects_close_titles() {
        let a = normalize_title_core("[Author] 夏休みの思い出 [漢化]");
        let b = normalize_title_core("夏休みの思い出 総集編");
        let sim = dice_bigram_similarity(&a, &b);
        assert!(sim >= 0.70, "sim was {sim}");
        assert_eq!(dice_bigram_similarity(&a, &a), 1.0);
    }
}
