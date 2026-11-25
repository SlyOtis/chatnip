use crate::models::app_setting::{AppSetting, CACHE_FILES_MB, CACHE_FILES_MB_PREFIX, CACHE_MESSAGES_MB, CACHE_MESSAGES_MB_PREFIX};
use crate::services::attachment_service::{cache_root, safe_name};
use crate::services::link_service::LinkPreview;
use chrono::Utc;
use serde::Serialize;
use sqlx::{Pool, Row, Sqlite};
use std::collections::{HashMap, HashSet};
use std::path::{Component, Path};

const LOCAL_PROVIDER: &str = "local";

const MESSAGE_BYTES: &str = "(LENGTH(CAST(COALESCE(m.content, '') AS BLOB)) + LENGTH(CAST(COALESCE(m.subject, '') AS BLOB)) + LENGTH(CAST(COALESCE(m.summary, '') AS BLOB)) + LENGTH(CAST(COALESCE(m.recipients, '') AS BLOB)) + LENGTH(CAST(COALESCE(m.cc_recipients, '') AS BLOB)) + LENGTH(CAST(COALESCE(m.bcc_recipients, '') AS BLOB)) + LENGTH(CAST(COALESCE(m.attachments, '') AS BLOB)) + LENGTH(CAST(COALESCE(m.metadata, '') AS BLOB)) + LENGTH(CAST(COALESCE(m.headers, '') AS BLOB)))";

const KEPT_CONVERSATION: &str = "(COALESCE(c.is_pinned, 0) = 1
    OR c.favourite_position IS NOT NULL
    OR c.type = 'local'
    OR c.id IN (SELECT conversation_id FROM reminder WHERE status = 'pending' AND conversation_id IS NOT NULL)
    OR c.id IN (SELECT conversation_id FROM case_item WHERE conversation_id IS NOT NULL)
    OR c.id IN (SELECT source_conversation_id FROM content_item WHERE source_conversation_id IS NOT NULL)
    OR c.id IN (SELECT last_id FROM profile WHERE last_id IS NOT NULL)
    OR c.id IN (SELECT conversation_id FROM draft)
    OR c.id IN (SELECT conversation_id FROM message_schedule WHERE status = 'pending')
    OR c.id IN (SELECT conversation_id FROM outbound_hold WHERE status = 'pending'))";

const KEPT_MESSAGE: &str = "(COALESCE(m.is_draft, 0) = 1
    OR m.provider_id = 'local'
    OR m.id IN (SELECT message_id FROM bookmarked_message)
    OR m.id IN (SELECT message_id FROM pinned_message)
    OR m.id IN (SELECT message_id FROM reminder WHERE status = 'pending' AND message_id IS NOT NULL)
    OR m.id IN (SELECT message_id FROM case_item WHERE message_id IS NOT NULL)
    OR m.id IN (SELECT source_message_id FROM content_item WHERE source_message_id IS NOT NULL))";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProviderSize {
    pub provider_id: String,
    pub provider_name: String,
    pub messages_bytes: u64,
    pub files_bytes: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ConversationSize {
    pub provider_id: String,
    pub conversation_id: String,
    pub messages_bytes: u64,
    pub files_bytes: u64,
    pub kept: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CacheSizes {
    pub messages_bytes: u64,
    pub files_bytes: u64,
    pub providers: Vec<ProviderSize>,
    pub conversations: Vec<ConversationSize>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Orphans,
    Files,
    Messages,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Victim {
    pub provider_id: String,
    pub conversation_id: String,
    pub stage: Stage,
}

#[derive(Debug, Clone)]
struct Owner {
    provider_id: String,
    conversation_id: String,
    kept: bool,
}

#[derive(Debug, Clone)]
struct Unit {
    provider_id: String,
    conversation_id: String,
    messages_bytes: u64,
    messages_removable: u64,
    files_bytes: u64,
    files_removable: u64,
    kept: bool,
}

#[derive(Debug, Clone)]
struct Measure {
    units: Vec<Unit>,
    providers: Vec<ProviderSize>,
    orphan_bytes: u64,
}

#[derive(Debug, Clone)]
struct PreviewFiles {
    url: String,
    files: Vec<(String, u64)>,
    owner: Option<Owner>,
}

#[derive(Debug, Clone, Default)]
struct Limits {
    messages_total: u64,
    files_total: u64,
    messages: HashMap<String, u64>,
    files: HashMap<String, u64>,
}

impl Limits {
    fn is_empty(&self) -> bool {
        self.messages_total == 0 && self.files_total == 0 && self.messages.values().all(|v| *v == 0) && self.files.values().all(|v| *v == 0)
    }
}

struct Simulation {
    units: Vec<Unit>,
    files_done: Vec<bool>,
    messages_done: Vec<bool>,
    provider_files: HashMap<String, u64>,
    provider_messages: HashMap<String, u64>,
    total_files: u64,
    total_messages: u64,
    plan: Vec<Victim>,
}

impl Simulation {
    fn take_files(&mut self, index: usize) {
        if self.files_done[index] || self.units[index].files_removable == 0 {
            return;
        }
        self.files_done[index] = true;
        let unit = &self.units[index];
        self.plan.push(Victim { provider_id: unit.provider_id.clone(), conversation_id: unit.conversation_id.clone(), stage: Stage::Files });
        if let Some(size) = self.provider_files.get_mut(&unit.provider_id) {
            *size = size.saturating_sub(unit.files_removable);
        }
        self.total_files = self.total_files.saturating_sub(unit.files_removable);
    }

    fn take_messages(&mut self, index: usize) {
        if self.messages_done[index] || self.units[index].messages_removable == 0 {
            return;
        }
        self.take_files(index);
        self.messages_done[index] = true;
        let unit = &self.units[index];
        self.plan.push(Victim { provider_id: unit.provider_id.clone(), conversation_id: unit.conversation_id.clone(), stage: Stage::Messages });
        if let Some(size) = self.provider_messages.get_mut(&unit.provider_id) {
            *size = size.saturating_sub(unit.messages_removable);
        }
        self.total_messages = self.total_messages.saturating_sub(unit.messages_removable);
    }
}

fn get_bytes(row: &sqlx::sqlite::SqliteRow, column: &str) -> u64 {
    row.try_get::<Option<i64>, _>(column).ok().flatten().unwrap_or(0).max(0) as u64
}

fn dir_bytes(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else { return 0 };
    entries
        .flatten()
        .map(|entry| match entry.metadata() {
            Ok(meta) if meta.is_dir() => dir_bytes(&entry.path()),
            Ok(meta) => meta.len(),
            Err(_) => 0,
        })
        .sum()
}

fn get_owner<'a, V>(name: &str, owners: &'a HashMap<String, V>) -> Option<&'a V> {
    name.match_indices('-').rev().find_map(|(at, _)| owners.get(&name[..at]))
}

fn scan_folders(root: &Path) -> Vec<(String, u64)> {
    let Ok(entries) = std::fs::read_dir(root) else { return Vec::new() };
    entries
        .flatten()
        .filter(|entry| entry.metadata().map(|meta| meta.is_dir()).unwrap_or(false))
        .map(|entry| (entry.file_name().to_string_lossy().to_string(), dir_bytes(&entry.path())))
        .collect()
}

fn remove_folders<V>(root: &Path, owners: &HashMap<String, V>, orphans: bool) -> u64 {
    let Ok(entries) = std::fs::read_dir(root) else { return 0 };
    let mut removed = 0;
    for entry in entries.flatten() {
        if !entry.metadata().map(|meta| meta.is_dir()).unwrap_or(false) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if get_owner(&name, owners).is_some() == orphans {
            continue;
        }
        let bytes = dir_bytes(&entry.path());
        match std::fs::remove_dir_all(entry.path()) {
            Ok(()) => removed += bytes,
            Err(e) => log::warn!("Could not remove the cached files {}: {}", name, e),
        }
    }
    removed
}

fn is_relative(path: &str) -> bool {
    Path::new(path).components().all(|part| matches!(part, Component::Normal(_)))
}

async fn get_owners(pool: &Pool<Sqlite>) -> Result<HashMap<String, Owner>, String> {
    let rows = sqlx::query(&format!(
        "SELECT m.id, m.provider_id, m.conversation_id, ({KEPT_CONVERSATION} OR {KEPT_MESSAGE}) AS kept
         FROM message m JOIN conversation c ON c.id = m.conversation_id
         WHERE m.has_attachments = 1"
    ))
    .fetch_all(pool)
    .await
    .map_err(|e| format!("Failed to read the messages with attachments: {}", e))?;
    Ok(rows
        .iter()
        .map(|row| {
            let id: String = row.get("id");
            (safe_name(&id), Owner { provider_id: row.get("provider_id"), conversation_id: row.get("conversation_id"), kept: row.get::<i64, _>("kept") != 0 })
        })
        .collect())
}

async fn get_preview_owner(pool: &Pool<Sqlite>, url: &str) -> Result<Option<Owner>, String> {
    let row = sqlx::query(&format!(
        "SELECT m.provider_id, m.conversation_id, ({KEPT_CONVERSATION} OR {KEPT_MESSAGE}) AS kept
         FROM message m JOIN conversation c ON c.id = m.conversation_id
         WHERE instr(m.content, ?1) > 0
         ORDER BY m.timestamp DESC
         LIMIT 1"
    ))
    .bind(url)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Failed to find the message of a link: {}", e))?;
    Ok(row.map(|row| Owner { provider_id: row.get("provider_id"), conversation_id: row.get("conversation_id"), kept: row.get::<i64, _>("kept") != 0 }))
}

async fn get_previews(pool: &Pool<Sqlite>, app_data: &Path, scope: Option<(&str, &str)>) -> Result<Vec<PreviewFiles>, String> {
    let rows = match scope {
        Some((provider_id, conversation_id)) => sqlx::query(
            "SELECT url, json FROM link_preview
             WHERE status = 'ok'
             AND EXISTS (SELECT 1 FROM message m WHERE m.provider_id = ?1 AND m.conversation_id = ?2 AND instr(m.content, link_preview.url) > 0)",
        )
        .bind(provider_id)
        .bind(conversation_id)
        .fetch_all(pool)
        .await,
        None => sqlx::query("SELECT url, json FROM link_preview WHERE status = 'ok'").fetch_all(pool).await,
    }
    .map_err(|e| format!("Failed to read the link previews: {}", e))?;
    let mut previews = Vec::new();
    for row in rows {
        let url: String = row.get("url");
        let Ok(preview) = serde_json::from_str::<LinkPreview>(&row.get::<String, _>("json")) else { continue };
        let mut files: Vec<(String, u64)> = Vec::new();
        for relative in [preview.image, preview.favicon].into_iter().flatten() {
            if !is_relative(&relative) || files.iter().any(|(seen, _)| *seen == relative) {
                continue;
            }
            if let Ok(meta) = std::fs::metadata(app_data.join(&relative)) {
                files.push((relative, meta.len()));
            }
        }
        if files.is_empty() {
            continue;
        }
        let owner = get_preview_owner(pool, &url).await?;
        if let Some((provider_id, conversation_id)) = scope {
            if !owner.as_ref().is_some_and(|o| o.provider_id == provider_id && o.conversation_id == conversation_id) {
                continue;
            }
        }
        previews.push(PreviewFiles { url, files, owner });
    }
    Ok(previews)
}

async fn get_measure(pool: &Pool<Sqlite>, cache: &Path, app_data: &Path) -> Result<Measure, String> {
    let rows = sqlx::query(&format!(
        "SELECT m.provider_id, m.conversation_id, MAX({KEPT_CONVERSATION}) AS kept, COALESCE(c.last_read_at, c.last_activity) AS read_at,
                SUM({MESSAGE_BYTES}) AS total,
                SUM(CASE WHEN {KEPT_CONVERSATION} OR {KEPT_MESSAGE} THEN 0 ELSE {MESSAGE_BYTES} END) AS removable
         FROM message m JOIN conversation c ON c.id = m.conversation_id
         WHERE m.provider_id != '{LOCAL_PROVIDER}'
         GROUP BY m.provider_id, m.conversation_id
         ORDER BY read_at ASC"
    ))
    .fetch_all(pool)
    .await
    .map_err(|e| format!("Failed to measure the messages: {}", e))?;
    let mut units: Vec<Unit> = rows
        .iter()
        .map(|row| Unit {
            provider_id: row.get("provider_id"),
            conversation_id: row.get("conversation_id"),
            messages_bytes: get_bytes(row, "total"),
            messages_removable: get_bytes(row, "removable"),
            files_bytes: 0,
            files_removable: 0,
            kept: row.get::<i64, _>("kept") != 0,
        })
        .collect();
    let index: HashMap<(String, String), usize> = units.iter().enumerate().map(|(i, u)| ((u.provider_id.clone(), u.conversation_id.clone()), i)).collect();

    let owners = get_owners(pool).await?;
    let root = cache_root(cache);
    let folders = tokio::task::spawn_blocking(move || scan_folders(&root)).await.map_err(|e| format!("Failed to measure the cached files: {}", e))?;
    let mut orphan_bytes = 0;
    for (name, bytes) in folders {
        match get_owner(&name, &owners) {
            None => orphan_bytes += bytes,
            Some(owner) if owner.provider_id == LOCAL_PROVIDER => {}
            Some(owner) => match index.get(&(owner.provider_id.clone(), owner.conversation_id.clone())) {
                Some(i) => {
                    units[*i].files_bytes += bytes;
                    if !owner.kept {
                        units[*i].files_removable += bytes;
                    }
                }
                None => orphan_bytes += bytes,
            },
        }
    }

    let mut seen: HashSet<String> = HashSet::new();
    for preview in get_previews(pool, app_data, None).await? {
        for (relative, bytes) in preview.files {
            if !seen.insert(relative) {
                continue;
            }
            match &preview.owner {
                None => orphan_bytes += bytes,
                Some(owner) if owner.provider_id == LOCAL_PROVIDER => {}
                Some(owner) => match index.get(&(owner.provider_id.clone(), owner.conversation_id.clone())) {
                    Some(i) => {
                        units[*i].files_bytes += bytes;
                        if !owner.kept {
                            units[*i].files_removable += bytes;
                        }
                    }
                    None => orphan_bytes += bytes,
                },
            }
        }
    }

    let names = sqlx::query("SELECT id, name FROM provider ORDER BY name")
        .fetch_all(pool)
        .await
        .map_err(|e| format!("Failed to read the connections: {}", e))?;
    let providers = names
        .iter()
        .map(|row| {
            let provider_id: String = row.get("id");
            let own = units.iter().filter(|u| u.provider_id == provider_id);
            let (messages_bytes, files_bytes) = own.fold((0, 0), |(m, f), u| (m + u.messages_bytes, f + u.files_bytes));
            ProviderSize { provider_id, provider_name: row.get("name"), messages_bytes, files_bytes }
        })
        .collect();
    Ok(Measure { units, providers, orphan_bytes })
}

async fn get_limits(pool: &Pool<Sqlite>) -> Result<Limits, String> {
    let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM provider")
        .fetch_all(pool)
        .await
        .map_err(|e| format!("Failed to read the connections: {}", e))?;
    let mut limits = Limits {
        messages_total: AppSetting::get_cache_limit(pool, CACHE_MESSAGES_MB).await?,
        files_total: AppSetting::get_cache_limit(pool, CACHE_FILES_MB).await?,
        ..Limits::default()
    };
    for id in ids {
        limits.messages.insert(id.clone(), AppSetting::get_cache_limit(pool, &format!("{}{}", CACHE_MESSAGES_MB_PREFIX, id)).await?);
        limits.files.insert(id.clone(), AppSetting::get_cache_limit(pool, &format!("{}{}", CACHE_FILES_MB_PREFIX, id)).await?);
    }
    Ok(limits)
}

pub async fn get_sizes(pool: &Pool<Sqlite>, cache: &Path, app_data: &Path) -> Result<CacheSizes, String> {
    let measure = get_measure(pool, cache, app_data).await?;
    Ok(CacheSizes {
        messages_bytes: measure.units.iter().map(|u| u.messages_bytes).sum(),
        files_bytes: measure.units.iter().map(|u| u.files_bytes).sum::<u64>() + measure.orphan_bytes,
        providers: measure.providers,
        conversations: measure
            .units
            .into_iter()
            .map(|u| ConversationSize { provider_id: u.provider_id, conversation_id: u.conversation_id, messages_bytes: u.messages_bytes, files_bytes: u.files_bytes, kept: u.kept })
            .collect(),
    })
}

pub async fn get_plan(pool: &Pool<Sqlite>, cache: &Path, app_data: &Path) -> Result<Vec<Victim>, String> {
    let limits = get_limits(pool).await?;
    if limits.is_empty() {
        return Ok(Vec::new());
    }
    let measure = get_measure(pool, cache, app_data).await?;
    let count = measure.units.len();
    let provider_ids: Vec<String> = measure.providers.iter().map(|p| p.provider_id.clone()).collect();
    let mut simulation = Simulation {
        files_done: vec![false; count],
        messages_done: vec![false; count],
        provider_files: measure.providers.iter().map(|p| (p.provider_id.clone(), p.files_bytes)).collect(),
        provider_messages: measure.providers.iter().map(|p| (p.provider_id.clone(), p.messages_bytes)).collect(),
        total_files: measure.units.iter().map(|u| u.files_bytes).sum::<u64>() + measure.orphan_bytes,
        total_messages: measure.units.iter().map(|u| u.messages_bytes).sum(),
        units: measure.units,
        plan: Vec::new(),
    };

    let files_exceeded = (limits.files_total > 0 && simulation.total_files > limits.files_total)
        || limits.files.iter().any(|(id, limit)| *limit > 0 && simulation.provider_files.get(id).copied().unwrap_or(0) > *limit);
    if files_exceeded && measure.orphan_bytes > 0 {
        simulation.plan.push(Victim { provider_id: String::new(), conversation_id: String::new(), stage: Stage::Orphans });
        simulation.total_files = simulation.total_files.saturating_sub(measure.orphan_bytes);
    }

    for id in &provider_ids {
        let limit = limits.files.get(id).copied().unwrap_or(0);
        if limit == 0 {
            continue;
        }
        for i in 0..count {
            if simulation.provider_files.get(id).copied().unwrap_or(0) <= limit {
                break;
            }
            if simulation.units[i].provider_id == *id {
                simulation.take_files(i);
            }
        }
    }
    if limits.files_total > 0 {
        for i in 0..count {
            if simulation.total_files <= limits.files_total {
                break;
            }
            simulation.take_files(i);
        }
    }

    for id in &provider_ids {
        let limit = limits.messages.get(id).copied().unwrap_or(0);
        if limit == 0 {
            continue;
        }
        for i in 0..count {
            if simulation.provider_messages.get(id).copied().unwrap_or(0) <= limit {
                break;
            }
            if simulation.units[i].provider_id == *id {
                simulation.take_messages(i);
            }
        }
    }
    if limits.messages_total > 0 {
        for i in 0..count {
            if simulation.total_messages <= limits.messages_total {
                break;
            }
            simulation.take_messages(i);
        }
    }
    Ok(simulation.plan)
}

fn victim_messages() -> String {
    format!(
        "SELECT m.id FROM message m JOIN conversation c ON c.id = m.conversation_id
         WHERE m.provider_id = ?1 AND m.conversation_id = ?2 AND m.provider_id != '{LOCAL_PROVIDER}'
         AND NOT {KEPT_CONVERSATION} AND NOT {KEPT_MESSAGE}"
    )
}

async fn delete_previews(pool: &Pool<Sqlite>, app_data: &Path, previews: Vec<PreviewFiles>) -> Result<u64, String> {
    let mut tx = pool.begin().await.map_err(|e| format!("Failed to start transaction: {}", e))?;
    for preview in &previews {
        sqlx::query("DELETE FROM link_preview WHERE url = ?1")
            .bind(&preview.url)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Failed to remove a link preview: {}", e))?;
    }
    tx.commit().await.map_err(|e| format!("Failed to commit: {}", e))?;
    let mut removed = 0;
    let mut seen: HashSet<String> = HashSet::new();
    for (relative, bytes) in previews.into_iter().flat_map(|p| p.files) {
        if !seen.insert(relative.clone()) {
            continue;
        }
        let shared = sqlx::query("SELECT 1 FROM link_preview WHERE instr(json, ?1) > 0 LIMIT 1")
            .bind(&relative)
            .fetch_optional(pool)
            .await
            .map_err(|e| format!("Failed to check a link image: {}", e))?;
        if shared.is_some() {
            continue;
        }
        match std::fs::remove_file(app_data.join(&relative)) {
            Ok(()) => removed += bytes,
            Err(e) => log::warn!("Could not remove the link image {}: {}", relative, e),
        }
    }
    Ok(removed)
}

pub async fn put_victim(pool: &Pool<Sqlite>, cache: &Path, app_data: &Path, victim: &Victim) -> Result<u64, String> {
    let root = cache_root(cache);
    match victim.stage {
        Stage::Orphans => {
            let owners = get_owners(pool).await?;
            let folders = tokio::task::spawn_blocking(move || remove_folders(&root, &owners, true)).await.map_err(|e| format!("Failed to remove the cached files: {}", e))?;
            let previews = get_previews(pool, app_data, None).await?.into_iter().filter(|p| p.owner.is_none()).collect();
            Ok(folders + delete_previews(pool, app_data, previews).await?)
        }
        Stage::Files => {
            let ids: Vec<String> = sqlx::query_scalar(&format!("{} AND m.has_attachments = 1", victim_messages()))
                .bind(&victim.provider_id)
                .bind(&victim.conversation_id)
                .fetch_all(pool)
                .await
                .map_err(|e| format!("Failed to read the messages with attachments: {}", e))?;
            let owners: HashMap<String, ()> = ids.iter().map(|id| (safe_name(id), ())).collect();
            let folders = tokio::task::spawn_blocking(move || remove_folders(&root, &owners, false)).await.map_err(|e| format!("Failed to remove the cached files: {}", e))?;
            let previews = get_previews(pool, app_data, Some((&victim.provider_id, &victim.conversation_id)))
                .await?
                .into_iter()
                .filter(|p| p.owner.as_ref().is_some_and(|o| !o.kept))
                .collect();
            Ok(folders + delete_previews(pool, app_data, previews).await?)
        }
        Stage::Messages => {
            let set = victim_messages();
            let mut tx = pool.begin().await.map_err(|e| format!("Failed to start transaction: {}", e))?;
            let removed: i64 = sqlx::query_scalar(&format!("SELECT COALESCE(SUM({MESSAGE_BYTES}), 0) FROM message m WHERE m.id IN ({set})"))
                .bind(&victim.provider_id)
                .bind(&victim.conversation_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(|e| format!("Failed to measure the messages: {}", e))?;
            for (what, table, column) in [("attachments", "assets", "message_id"), ("search index", "message_fts", "message_id"), ("search state", "message_fts_state", "message_id"), ("messages", "message", "id")] {
                let result = sqlx::query(&format!("DELETE FROM {table} WHERE {column} IN ({set})"))
                    .bind(&victim.provider_id)
                    .bind(&victim.conversation_id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| format!("Failed to remove {}: {}", what, e))?;
                if table == "message" && result.rows_affected() > 0 {
                    sqlx::query("UPDATE conversation SET evicted_at = ?1 WHERE id = ?2")
                        .bind(Utc::now().to_rfc3339())
                        .bind(&victim.conversation_id)
                        .execute(&mut *tx)
                        .await
                        .map_err(|e| format!("Failed to mark the conversation as removed: {}", e))?;
                }
            }
            tx.commit().await.map_err(|e| format!("Failed to commit: {}", e))?;
            Ok(removed.max(0) as u64)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Attachment;
    use crate::services::attachment_service::cache_path;
    use crate::test_helpers::{test_conversation, test_message, test_pool, test_profile, test_provider};
    use tempfile::TempDir;
    use uuid::Uuid;

    const CHUNK: usize = 600_000;

    struct Fx {
        pool: Pool<Sqlite>,
        profile: String,
        p1: String,
        p2: String,
        cache: TempDir,
        data: TempDir,
    }

    async fn fx() -> Fx {
        let pool = test_pool().await;
        let profile = test_profile(&pool).await;
        let p1 = test_provider(&pool, &profile, "mock").await;
        let p2 = test_provider(&pool, &profile, "mock").await;
        Fx { pool, profile, p1, p2, cache: tempfile::tempdir().unwrap(), data: tempfile::tempdir().unwrap() }
    }

    fn id() -> String {
        Uuid::new_v4().to_string()
    }

    fn attachment(attachment_id: &str, name: &str) -> Attachment {
        Attachment { id: attachment_id.into(), name: name.into(), content_type: "application/octet-stream".into(), size: 0, is_inline: false, content_id: None, url: None }
    }

    impl Fx {
        async fn conv(&self, name: &str, kind: &str, read_at: Option<&str>, activity: &str) -> String {
            let conversation_id = test_conversation(&self.pool, name, kind).await;
            sqlx::query("UPDATE conversation SET last_read_at = ?1, last_activity = ?2 WHERE id = ?3").bind(read_at).bind(activity).bind(&conversation_id).execute(&self.pool).await.unwrap();
            conversation_id
        }

        async fn msg(&self, conversation_id: &str, provider_id: &str, bytes: usize) -> String {
            let message_id = test_message(&self.pool, conversation_id, provider_id, "x").await;
            sqlx::query("UPDATE message SET content = ?1, subject = '', summary = '', recipients = '', cc_recipients = '', bcc_recipients = '', attachments = '', metadata = '', headers = '' WHERE id = ?2")
                .bind("a".repeat(bytes))
                .bind(&message_id)
                .execute(&self.pool)
                .await
                .unwrap();
            message_id
        }

        async fn file(&self, message_id: &str, attachment_id: &str, name: &str, bytes: usize) -> std::path::PathBuf {
            sqlx::query("UPDATE message SET has_attachments = 1 WHERE id = ?1").bind(message_id).execute(&self.pool).await.unwrap();
            let path = cache_path(self.cache.path(), message_id, &attachment(attachment_id, name));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, vec![0u8; bytes]).unwrap();
            path.parent().unwrap().to_path_buf()
        }

        async fn limit(&self, key: &str, megabytes: &str) {
            AppSetting::put(&self.pool, key, megabytes).await.unwrap();
        }

        async fn plan(&self) -> Vec<Victim> {
            get_plan(&self.pool, self.cache.path(), self.data.path()).await.unwrap()
        }

        async fn run(&self) -> Vec<Victim> {
            let plan = self.plan().await;
            for victim in &plan {
                put_victim(&self.pool, self.cache.path(), self.data.path(), victim).await.unwrap();
            }
            plan
        }

        async fn has_message(&self, message_id: &str) -> bool {
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM message WHERE id = ?1").bind(message_id).fetch_one(&self.pool).await.unwrap() == 1
        }

        async fn count(&self, sql: &str, bind: &str) -> i64 {
            sqlx::query_scalar::<_, i64>(sql).bind(bind).fetch_one(&self.pool).await.unwrap()
        }

        fn media(&self, name: &str, bytes: usize) -> String {
            let relative = format!("media/links/{name}");
            let path = self.data.path().join(&relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![1u8; bytes]).unwrap();
            relative
        }

        async fn preview(&self, url: &str, image: Option<&str>, favicon: Option<&str>, status: &str) {
            let preview = LinkPreview { url: url.into(), kind: "link".into(), image: image.map(String::from), favicon: favicon.map(String::from), ..LinkPreview::default() };
            sqlx::query("INSERT INTO link_preview (url, json, fetched_at, status) VALUES (?1, ?2, '2026-01-01T00:00:00+00:00', ?3)")
                .bind(url)
                .bind(serde_json::to_string(&preview).unwrap())
                .bind(status)
                .execute(&self.pool)
                .await
                .unwrap();
        }
    }

    fn victim(conversation_id: &str, stage: Stage, provider_id: &str) -> Victim {
        Victim { provider_id: provider_id.into(), conversation_id: conversation_id.into(), stage }
    }

    #[tokio::test]
    async fn sizes_are_measured_per_provider_and_in_total() {
        let fx = fx().await;
        let conv_a = fx.conv("A", "chat", None, "2026-01-01T00:00:00+00:00").await;
        let conv_b = fx.conv("B", "chat", None, "2026-01-02T00:00:00+00:00").await;
        let conv_local = fx.conv("L", "local", None, "2026-01-03T00:00:00+00:00").await;

        let m1 = test_message(&fx.pool, &conv_a, &fx.p1, "x").await;
        sqlx::query("UPDATE message SET content = ?1, subject = ?2, summary = ?3, recipients = ?4, cc_recipients = ?5, bcc_recipients = ?6, attachments = ?7, metadata = ?8, headers = ?9 WHERE id = ?10")
            .bind("ø".repeat(50))
            .bind("b".repeat(10))
            .bind("c")
            .bind("dd")
            .bind("eee")
            .bind("ffff")
            .bind("ggggg")
            .bind("hhhhhh")
            .bind("iiiiiii")
            .bind(&m1)
            .execute(&fx.pool)
            .await
            .unwrap();
        let m2 = fx.msg(&conv_a, &fx.p1, 200).await;
        let url = "https://example.com/x";
        let m3 = test_message(&fx.pool, &conv_b, &fx.p2, "x").await;
        sqlx::query("UPDATE message SET content = ?1, subject = '', summary = '', recipients = '', cc_recipients = '', bcc_recipients = '', attachments = '', metadata = '', headers = '' WHERE id = ?2")
            .bind(format!("{url}{}", "a".repeat(300 - url.len())))
            .bind(&m3)
            .execute(&fx.pool)
            .await
            .unwrap();
        let local = test_provider(&fx.pool, &fx.profile, "mock").await;
        sqlx::query("UPDATE provider SET id = 'local' WHERE id = ?1").bind(&local).execute(&fx.pool).await.unwrap();
        fx.msg(&conv_local, "local", 999).await;

        fx.file(&m2, "att1", "a.bin", 1000).await;
        fx.file(&m2, "att2", "b.bin", 500).await;
        let orphan = cache_root(fx.cache.path()).join("ghost-1");
        std::fs::create_dir_all(&orphan).unwrap();
        std::fs::write(orphan.join("c.bin"), vec![0u8; 300]).unwrap();

        let image = fx.media("i1.png", 2000);
        let favicon = fx.media("f1.png", 100);
        fx.preview(url, Some(&image), Some(&favicon), "ok").await;
        let lonely = fx.media("o.png", 50);
        fx.preview("https://nowhere.example/", Some(&lonely), None, "ok").await;
        let failed = fx.media("e.png", 77);
        fx.preview("https://failed.example/", Some(&failed), None, "error").await;

        let sizes = get_sizes(&fx.pool, fx.cache.path(), fx.data.path()).await.unwrap();
        let of = |provider_id: &str| sizes.providers.iter().find(|p| p.provider_id == provider_id).unwrap().clone();
        assert_eq!((of(&fx.p1).messages_bytes, of(&fx.p1).files_bytes), (138 + 200, 1500));
        assert_eq!((of(&fx.p2).messages_bytes, of(&fx.p2).files_bytes), (300, 2100));
        assert_eq!(sizes.messages_bytes, 138 + 200 + 300);
        assert_eq!(sizes.files_bytes, 1500 + 2100 + 300 + 50);
        let a = sizes.conversations.iter().find(|c| c.conversation_id == conv_a).unwrap();
        assert_eq!((a.provider_id.as_str(), a.messages_bytes, a.files_bytes), (fx.p1.as_str(), 338, 1500));
        let b = sizes.conversations.iter().find(|c| c.conversation_id == conv_b).unwrap();
        assert_eq!((b.provider_id.as_str(), b.messages_bytes, b.files_bytes), (fx.p2.as_str(), 300, 2100));
        assert!(sizes.conversations.iter().all(|c| c.conversation_id != conv_local));
    }

    #[tokio::test]
    async fn the_least_recently_read_conversation_goes_first_and_the_walk_stops_at_the_limit() {
        let fx = fx().await;
        let read_first = fx.conv("read first", "chat", Some("2026-01-01T00:00:00+00:00"), "2026-05-01T00:00:00+00:00").await;
        let never_read = fx.conv("never read", "chat", None, "2026-02-01T00:00:00+00:00").await;
        let read_last = fx.conv("read last", "chat", Some("2026-06-01T00:00:00+00:00"), "2020-01-01T00:00:00+00:00").await;
        for conversation_id in [&read_last, &never_read, &read_first] {
            fx.msg(conversation_id, &fx.p1, CHUNK).await;
        }
        fx.limit(CACHE_MESSAGES_MB, "1").await;
        assert_eq!(fx.plan().await, vec![victim(&read_first, Stage::Messages, &fx.p1), victim(&never_read, Stage::Messages, &fx.p1)]);
    }

    #[tokio::test]
    async fn images_and_files_are_removed_before_message_text() {
        let fx = fx().await;
        let a = fx.conv("a", "chat", Some("2026-01-01T00:00:00+00:00"), "2026-01-01T00:00:00+00:00").await;
        let b = fx.conv("b", "chat", Some("2026-02-01T00:00:00+00:00"), "2026-02-01T00:00:00+00:00").await;
        let c = fx.conv("c", "chat", Some("2026-03-01T00:00:00+00:00"), "2026-03-01T00:00:00+00:00").await;
        for conversation_id in [&a, &b, &c] {
            let message_id = fx.msg(conversation_id, &fx.p1, CHUNK).await;
            fx.file(&message_id, "att", "f.bin", CHUNK).await;
        }
        fx.limit(CACHE_FILES_MB, "1").await;
        assert_eq!(fx.plan().await, vec![victim(&a, Stage::Files, &fx.p1), victim(&b, Stage::Files, &fx.p1)]);
        fx.limit(CACHE_MESSAGES_MB, "1").await;
        assert_eq!(
            fx.plan().await,
            vec![victim(&a, Stage::Files, &fx.p1), victim(&b, Stage::Files, &fx.p1), victim(&a, Stage::Messages, &fx.p1), victim(&b, Stage::Messages, &fx.p1)]
        );
    }

    #[tokio::test]
    async fn a_messages_limit_takes_the_files_of_a_conversation_before_its_text() {
        let fx = fx().await;
        let a = fx.conv("a", "chat", Some("2026-01-01T00:00:00+00:00"), "2026-01-01T00:00:00+00:00").await;
        let b = fx.conv("b", "chat", Some("2026-02-01T00:00:00+00:00"), "2026-02-01T00:00:00+00:00").await;
        let message_id = fx.msg(&a, &fx.p1, CHUNK).await;
        fx.file(&message_id, "att", "f.bin", 10).await;
        fx.msg(&b, &fx.p1, CHUNK).await;
        fx.limit(CACHE_MESSAGES_MB, "1").await;
        assert_eq!(fx.plan().await, vec![victim(&a, Stage::Files, &fx.p1), victim(&a, Stage::Messages, &fx.p1)]);
    }

    #[tokio::test]
    async fn an_orphan_cache_folder_goes_first_when_a_files_limit_is_exceeded() {
        let fx = fx().await;
        let a = fx.conv("a", "chat", Some("2026-01-01T00:00:00+00:00"), "2026-01-01T00:00:00+00:00").await;
        let message_id = fx.msg(&a, &fx.p1, 10).await;
        fx.file(&message_id, "att", "f.bin", CHUNK).await;
        let orphan = cache_root(fx.cache.path()).join("ghost-1");
        std::fs::create_dir_all(&orphan).unwrap();
        std::fs::write(orphan.join("c.bin"), vec![0u8; CHUNK]).unwrap();
        fx.limit(CACHE_FILES_MB, "1").await;
        let plan = fx.run().await;
        assert_eq!(plan, vec![Victim { provider_id: String::new(), conversation_id: String::new(), stage: Stage::Orphans }]);
        assert!(!orphan.exists());
        assert!(cache_path(fx.cache.path(), &message_id, &attachment("att", "f.bin")).exists());
    }

    async fn mark_message(fx: &Fx, kind: &str, message_id: &str, conversation_id: &str) {
        let now = "2026-01-01T00:00:00+00:00";
        match kind {
            "bookmarked" => {
                sqlx::query("INSERT INTO bookmarked_message (id, message_id, profile_id) VALUES (?1, ?2, ?3)").bind(id()).bind(message_id).bind(&fx.profile).execute(&fx.pool).await.unwrap();
            }
            "pinned" => {
                sqlx::query("INSERT INTO pinned_message (id, conversation_id, message_id) VALUES (?1, ?2, ?3)").bind(id()).bind(conversation_id).bind(message_id).execute(&fx.pool).await.unwrap();
            }
            "reminder" => {
                sqlx::query("INSERT INTO reminder (id, profile_id, message_id, at, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4, ?4)").bind(id()).bind(&fx.profile).bind(message_id).bind(now).execute(&fx.pool).await.unwrap();
            }
            "case_item" => {
                let case_id = id();
                sqlx::query("INSERT INTO case_file (id, profile_id, name, created_at, updated_at) VALUES (?1, ?2, 'c', ?3, ?3)").bind(&case_id).bind(&fx.profile).bind(now).execute(&fx.pool).await.unwrap();
                sqlx::query("INSERT INTO case_item (id, case_id, message_id, added_at) VALUES (?1, ?2, ?3, ?4)").bind(id()).bind(&case_id).bind(message_id).bind(now).execute(&fx.pool).await.unwrap();
            }
            "content_item" => {
                sqlx::query("INSERT INTO content_item (id, profile_id, kind, name, path, mime_type, created_at, source_message_id) VALUES (?1, ?2, 'image', 'n', 'p', 'image/png', ?3, ?4)").bind(id()).bind(&fx.profile).bind(now).bind(message_id).execute(&fx.pool).await.unwrap();
            }
            "draft" => {
                sqlx::query("UPDATE message SET is_draft = 1 WHERE id = ?1").bind(message_id).execute(&fx.pool).await.unwrap();
            }
            other => panic!("unknown kind {other}"),
        }
    }

    async fn assert_message_kept(kind: &str) {
        let fx = fx().await;
        let v = fx.conv("v", "chat", Some("2026-01-01T00:00:00+00:00"), "2026-01-01T00:00:00+00:00").await;
        let keep = fx.msg(&v, &fx.p1, CHUNK).await;
        let keep_folder = fx.file(&keep, "att", "k.bin", CHUNK).await;
        let sibling = fx.msg(&v, &fx.p1, CHUNK).await;
        let sibling_folder = fx.file(&sibling, "att", "s.bin", CHUNK).await;
        mark_message(&fx, kind, &keep, &v).await;
        fx.limit(CACHE_MESSAGES_MB, "1").await;
        fx.limit(CACHE_FILES_MB, "1").await;
        let plan = fx.run().await;
        assert_eq!(plan, vec![victim(&v, Stage::Files, &fx.p1), victim(&v, Stage::Messages, &fx.p1)], "{kind}");
        assert!(fx.has_message(&keep).await, "{kind}: the kept message is gone");
        assert!(keep_folder.exists(), "{kind}: the kept attachment folder is gone");
        assert!(!fx.has_message(&sibling).await, "{kind}: the sibling stays");
        assert!(!sibling_folder.exists(), "{kind}: the sibling folder stays");
    }

    #[tokio::test]
    async fn a_bookmarked_message_survives_while_its_siblings_go() {
        assert_message_kept("bookmarked").await;
    }

    #[tokio::test]
    async fn a_pinned_message_survives_while_its_siblings_go() {
        assert_message_kept("pinned").await;
    }

    #[tokio::test]
    async fn a_message_with_a_pending_reminder_survives_while_its_siblings_go() {
        assert_message_kept("reminder").await;
    }

    #[tokio::test]
    async fn a_message_in_a_case_survives_while_its_siblings_go() {
        assert_message_kept("case_item").await;
    }

    #[tokio::test]
    async fn the_source_message_of_a_content_item_survives_while_its_siblings_go() {
        assert_message_kept("content_item").await;
    }

    #[tokio::test]
    async fn a_draft_message_survives_while_its_siblings_go() {
        assert_message_kept("draft").await;
    }

    async fn mark_conversation(fx: &Fx, kind: &str, conversation_id: &str) {
        let now = "2026-01-01T00:00:00+00:00";
        match kind {
            "is_pinned" => {
                sqlx::query("UPDATE conversation SET is_pinned = 1 WHERE id = ?1").bind(conversation_id).execute(&fx.pool).await.unwrap();
            }
            "favourite" => {
                sqlx::query("UPDATE conversation SET favourite_position = 1 WHERE id = ?1").bind(conversation_id).execute(&fx.pool).await.unwrap();
            }
            "local" => {
                sqlx::query("UPDATE conversation SET type = 'local' WHERE id = ?1").bind(conversation_id).execute(&fx.pool).await.unwrap();
            }
            "reminder" => {
                sqlx::query("INSERT INTO reminder (id, profile_id, conversation_id, at, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4, ?4)").bind(id()).bind(&fx.profile).bind(conversation_id).bind(now).execute(&fx.pool).await.unwrap();
            }
            "reminder_done" => {
                sqlx::query("INSERT INTO reminder (id, profile_id, conversation_id, at, status, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, 'done', ?4, ?4)").bind(id()).bind(&fx.profile).bind(conversation_id).bind(now).execute(&fx.pool).await.unwrap();
            }
            "case_item" => {
                let case_id = id();
                sqlx::query("INSERT INTO case_file (id, profile_id, name, created_at, updated_at) VALUES (?1, ?2, 'c', ?3, ?3)").bind(&case_id).bind(&fx.profile).bind(now).execute(&fx.pool).await.unwrap();
                sqlx::query("INSERT INTO case_item (id, case_id, conversation_id, added_at) VALUES (?1, ?2, ?3, ?4)").bind(id()).bind(&case_id).bind(conversation_id).bind(now).execute(&fx.pool).await.unwrap();
            }
            "content_item" => {
                sqlx::query("INSERT INTO content_item (id, profile_id, kind, name, path, mime_type, created_at, source_conversation_id) VALUES (?1, ?2, 'image', 'n', 'p', 'image/png', ?3, ?4)").bind(id()).bind(&fx.profile).bind(now).bind(conversation_id).execute(&fx.pool).await.unwrap();
            }
            "current" => {
                sqlx::query("UPDATE profile SET last_id = ?1 WHERE id = ?2").bind(conversation_id).bind(&fx.profile).execute(&fx.pool).await.unwrap();
            }
            "draft" => {
                sqlx::query("INSERT INTO draft (id, profile_id, conversation_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)").bind(id()).bind(&fx.profile).bind(conversation_id).bind(now).execute(&fx.pool).await.unwrap();
            }
            "schedule" => {
                sqlx::query("INSERT INTO message_schedule (id, profile_id, conversation_id, content, created_at, updated_at) VALUES (?1, ?2, ?3, 'hi', ?4, ?4)").bind(id()).bind(&fx.profile).bind(conversation_id).bind(now).execute(&fx.pool).await.unwrap();
            }
            "schedule_sent" => {
                sqlx::query("INSERT INTO message_schedule (id, profile_id, conversation_id, content, status, created_at, updated_at) VALUES (?1, ?2, ?3, 'hi', 'sent', ?4, ?4)").bind(id()).bind(&fx.profile).bind(conversation_id).bind(now).execute(&fx.pool).await.unwrap();
            }
            "hold" => {
                sqlx::query("INSERT INTO outbound_hold (id, surface, conversation_id, payload, due_at, created_at, updated_at) VALUES (?1, 'mail', ?2, '{}', ?3, ?3, ?3)").bind(id()).bind(conversation_id).bind(now).execute(&fx.pool).await.unwrap();
            }
            other => panic!("unknown kind {other}"),
        }
    }

    async fn conversation_outcome(kind: &str) -> (bool, Vec<Victim>, i64, bool, String) {
        let fx = fx().await;
        let v = fx.conv("v", "chat", Some("2026-01-01T00:00:00+00:00"), "2026-01-01T00:00:00+00:00").await;
        let w = fx.conv("w", "chat", Some("2026-02-01T00:00:00+00:00"), "2026-02-01T00:00:00+00:00").await;
        let v1 = fx.msg(&v, &fx.p1, CHUNK).await;
        let folder = fx.file(&v1, "att", "k.bin", CHUNK).await;
        fx.msg(&v, &fx.p1, CHUNK).await;
        let w1 = fx.msg(&w, &fx.p1, CHUNK).await;
        fx.file(&w1, "att", "w.bin", CHUNK).await;
        mark_conversation(&fx, kind, &v).await;
        fx.limit(CACHE_MESSAGES_MB, "1").await;
        fx.limit(CACHE_FILES_MB, "1").await;
        let plan = fx.run().await;
        let messages = fx.count("SELECT COUNT(*) FROM message WHERE conversation_id = ?1", &v).await;
        let evicted: Option<String> = sqlx::query_scalar("SELECT evicted_at FROM conversation WHERE id = ?1").bind(&v).fetch_one(&fx.pool).await.unwrap();
        (folder.exists(), plan, messages, evicted.is_some(), v)
    }

    async fn assert_conversation_kept(kind: &str) {
        let (folder, plan, messages, evicted, v) = conversation_outcome(kind).await;
        assert!(plan.iter().all(|p| p.conversation_id != v), "{kind}: the kept conversation is in the plan");
        assert_eq!(plan.len(), 2, "{kind}: the other conversation is not planned");
        assert_eq!(messages, 2, "{kind}: messages were removed");
        assert!(folder, "{kind}: the attachment folder was removed");
        assert!(!evicted, "{kind}: marked evicted");
    }

    #[tokio::test]
    async fn a_pinned_conversation_is_kept() {
        assert_conversation_kept("is_pinned").await;
    }

    #[tokio::test]
    async fn a_favourite_conversation_is_kept() {
        assert_conversation_kept("favourite").await;
    }

    #[tokio::test]
    async fn a_local_conversation_is_kept() {
        assert_conversation_kept("local").await;
    }

    #[tokio::test]
    async fn a_conversation_with_a_pending_reminder_is_kept() {
        assert_conversation_kept("reminder").await;
    }

    #[tokio::test]
    async fn a_conversation_in_a_case_is_kept() {
        assert_conversation_kept("case_item").await;
    }

    #[tokio::test]
    async fn the_source_conversation_of_a_content_item_is_kept() {
        assert_conversation_kept("content_item").await;
    }

    #[tokio::test]
    async fn the_current_conversation_of_the_profile_is_kept() {
        assert_conversation_kept("current").await;
    }

    #[tokio::test]
    async fn a_conversation_with_a_draft_is_kept() {
        assert_conversation_kept("draft").await;
    }

    #[tokio::test]
    async fn a_conversation_with_a_pending_scheduled_message_is_kept() {
        assert_conversation_kept("schedule").await;
    }

    #[tokio::test]
    async fn a_conversation_with_a_pending_outbound_hold_is_kept() {
        assert_conversation_kept("hold").await;
    }

    #[tokio::test]
    async fn a_finished_reminder_does_not_keep_its_conversation() {
        let (_, plan, messages, evicted, v) = conversation_outcome("reminder_done").await;
        assert!(plan.iter().any(|p| p.conversation_id == v && p.stage == Stage::Messages));
        assert_eq!(messages, 0);
        assert!(evicted);
    }

    #[tokio::test]
    async fn a_sent_scheduled_message_does_not_keep_its_conversation() {
        let (_, plan, messages, _, v) = conversation_outcome("schedule_sent").await;
        assert!(plan.iter().any(|p| p.conversation_id == v && p.stage == Stage::Messages));
        assert_eq!(messages, 0);
    }

    #[tokio::test]
    async fn removing_messages_clears_text_index_assets_and_reactions_and_keeps_the_conversation() {
        let fx = fx().await;
        let v = fx.conv("v", "chat", Some("2026-01-01T00:00:00+00:00"), "2026-01-01T00:00:00+00:00").await;
        let other = fx.conv("other", "chat", Some("2026-01-01T00:00:00+00:00"), "2026-01-01T00:00:00+00:00").await;
        let m1 = fx.msg(&v, &fx.p1, 100).await;
        let m2 = fx.msg(&v, &fx.p1, 200).await;
        let kept = fx.msg(&v, &fx.p1, 50).await;
        let outside = fx.msg(&other, &fx.p1, 70).await;
        mark_message(&fx, "bookmarked", &kept, &v).await;
        for message_id in [&m1, &m2, &kept, &outside] {
            sqlx::query("INSERT INTO message_fts (message_id, subject, body) VALUES (?1, 's', 'b')").bind(message_id).execute(&fx.pool).await.unwrap();
            sqlx::query("INSERT INTO message_fts_state (message_id, stamp) VALUES (?1, 'x')").bind(message_id).execute(&fx.pool).await.unwrap();
            sqlx::query("INSERT INTO assets (id, profile_id, message_id, name, type, mime_type) VALUES (?1, ?2, ?3, 'n', 'file', 'text/plain')").bind(id()).bind(&fx.profile).bind(message_id).execute(&fx.pool).await.unwrap();
            sqlx::query("INSERT INTO message_reactions (id, message_id, user_id, external_id, reaction_type, reaction_value) VALUES (?1, ?2, 'u', 'e', 'emoji', ':+1:')").bind(id()).bind(message_id).execute(&fx.pool).await.unwrap();
        }

        let removed = put_victim(&fx.pool, fx.cache.path(), fx.data.path(), &victim(&v, Stage::Messages, &fx.p1)).await.unwrap();
        assert_eq!(removed, 300);
        for gone in [&m1, &m2] {
            assert!(!fx.has_message(gone).await);
            assert_eq!(fx.count("SELECT COUNT(*) FROM message_fts WHERE message_id = ?1", gone).await, 0);
            assert_eq!(fx.count("SELECT COUNT(*) FROM message_fts_state WHERE message_id = ?1", gone).await, 0);
            assert_eq!(fx.count("SELECT COUNT(*) FROM assets WHERE message_id = ?1", gone).await, 0);
            assert_eq!(fx.count("SELECT COUNT(*) FROM message_reactions WHERE message_id = ?1", gone).await, 0);
        }
        for stays in [&kept, &outside] {
            assert!(fx.has_message(stays).await);
            assert_eq!(fx.count("SELECT COUNT(*) FROM message_fts WHERE message_id = ?1", stays).await, 1);
            assert_eq!(fx.count("SELECT COUNT(*) FROM message_fts_state WHERE message_id = ?1", stays).await, 1);
            assert_eq!(fx.count("SELECT COUNT(*) FROM assets WHERE message_id = ?1", stays).await, 1);
            assert_eq!(fx.count("SELECT COUNT(*) FROM message_reactions WHERE message_id = ?1", stays).await, 1);
        }
        assert_eq!(fx.count("SELECT COUNT(*) FROM conversation WHERE id = ?1", &v).await, 1);
        let evicted: Option<String> = sqlx::query_scalar("SELECT evicted_at FROM conversation WHERE id = ?1").bind(&v).fetch_one(&fx.pool).await.unwrap();
        assert!(evicted.is_some());
        let untouched: Option<String> = sqlx::query_scalar("SELECT evicted_at FROM conversation WHERE id = ?1").bind(&other).fetch_one(&fx.pool).await.unwrap();
        assert!(untouched.is_none());
    }

    #[tokio::test]
    async fn removing_files_deletes_the_link_images_of_the_conversation_and_keeps_shared_ones() {
        let fx = fx().await;
        let v = fx.conv("v", "chat", Some("2026-01-01T00:00:00+00:00"), "2026-01-01T00:00:00+00:00").await;
        let url = "https://example.com/own";
        let message_id = test_message(&fx.pool, &v, &fx.p1, url).await;
        let own = fx.media("own.png", 400);
        let shared = fx.media("shared.png", 300);
        fx.preview(url, Some(&own), Some(&shared), "ok").await;
        let other_url = "https://example.com/other";
        let other = fx.conv("o", "chat", Some("2026-01-01T00:00:00+00:00"), "2026-01-01T00:00:00+00:00").await;
        test_message(&fx.pool, &other, &fx.p2, other_url).await;
        fx.preview(other_url, Some(&shared), None, "ok").await;
        assert!(fx.has_message(&message_id).await);

        let removed = put_victim(&fx.pool, fx.cache.path(), fx.data.path(), &victim(&v, Stage::Files, &fx.p1)).await.unwrap();
        assert_eq!(removed, 400);
        assert!(!fx.data.path().join(&own).exists());
        assert!(fx.data.path().join(&shared).exists());
        assert_eq!(fx.count("SELECT COUNT(*) FROM link_preview WHERE url = ?1", url).await, 0);
        assert_eq!(fx.count("SELECT COUNT(*) FROM link_preview WHERE url = ?1", other_url).await, 1);
    }

    #[tokio::test]
    async fn a_limit_of_zero_or_empty_or_none_removes_nothing() {
        let fx = fx().await;
        let a = fx.conv("a", "chat", None, "2026-01-01T00:00:00+00:00").await;
        let message_id = fx.msg(&a, &fx.p1, CHUNK * 3).await;
        fx.file(&message_id, "att", "f.bin", CHUNK * 3).await;
        assert!(fx.plan().await.is_empty());
        for key in [CACHE_MESSAGES_MB.to_string(), CACHE_FILES_MB.to_string(), format!("{CACHE_MESSAGES_MB_PREFIX}{}", fx.p1), format!("{CACHE_FILES_MB_PREFIX}{}", fx.p1)] {
            fx.limit(&key, "0").await;
            assert!(fx.plan().await.is_empty(), "{key} = 0");
            fx.limit(&key, "").await;
            assert!(fx.plan().await.is_empty(), "{key} empty");
        }
        fx.limit(CACHE_MESSAGES_MB, "1").await;
        assert_eq!(fx.plan().await.len(), 2);
    }

    #[tokio::test]
    async fn a_provider_limit_evicts_only_that_providers_conversations() {
        let fx = fx().await;
        let a_old = fx.conv("a old", "chat", Some("2026-01-01T00:00:00+00:00"), "2026-01-01T00:00:00+00:00").await;
        let b_old = fx.conv("b old", "chat", Some("2026-01-02T00:00:00+00:00"), "2026-01-02T00:00:00+00:00").await;
        let a_new = fx.conv("a new", "chat", Some("2026-01-03T00:00:00+00:00"), "2026-01-03T00:00:00+00:00").await;
        let b_new = fx.conv("b new", "chat", Some("2026-01-04T00:00:00+00:00"), "2026-01-04T00:00:00+00:00").await;
        fx.msg(&a_old, &fx.p1, CHUNK).await;
        fx.msg(&b_old, &fx.p2, CHUNK).await;
        fx.msg(&a_new, &fx.p1, CHUNK).await;
        fx.msg(&b_new, &fx.p2, CHUNK).await;
        fx.limit(&format!("{CACHE_MESSAGES_MB_PREFIX}{}", fx.p1), "1").await;
        assert_eq!(fx.plan().await, vec![victim(&a_old, Stage::Messages, &fx.p1)]);
        fx.limit(CACHE_MESSAGES_MB, "1").await;
        let plan = fx.plan().await;
        assert_eq!(plan, vec![victim(&a_old, Stage::Messages, &fx.p1), victim(&b_old, Stage::Messages, &fx.p2), victim(&a_new, Stage::Messages, &fx.p1)]);
    }

    #[tokio::test]
    async fn a_total_limit_spreads_over_all_providers() {
        let fx = fx().await;
        let a_old = fx.conv("a old", "chat", Some("2026-01-01T00:00:00+00:00"), "2026-01-01T00:00:00+00:00").await;
        let b_old = fx.conv("b old", "chat", Some("2026-01-02T00:00:00+00:00"), "2026-01-02T00:00:00+00:00").await;
        let a_new = fx.conv("a new", "chat", Some("2026-01-03T00:00:00+00:00"), "2026-01-03T00:00:00+00:00").await;
        let b_new = fx.conv("b new", "chat", Some("2026-01-04T00:00:00+00:00"), "2026-01-04T00:00:00+00:00").await;
        fx.msg(&a_old, &fx.p1, CHUNK).await;
        fx.msg(&b_old, &fx.p2, CHUNK).await;
        fx.msg(&a_new, &fx.p1, CHUNK).await;
        fx.msg(&b_new, &fx.p2, CHUNK).await;
        fx.limit(CACHE_MESSAGES_MB, "1").await;
        assert_eq!(fx.plan().await, vec![victim(&a_old, Stage::Messages, &fx.p1), victim(&b_old, Stage::Messages, &fx.p2), victim(&a_new, Stage::Messages, &fx.p1)]);
    }
}
