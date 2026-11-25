use crate::services::cache_service::{self, CacheSizes, Stage};
use crate::ChatnipService;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize)]
pub struct CacheCleanup {
    pub removed_messages_bytes: u64,
    pub removed_files_bytes: u64,
    pub conversations: usize,
}

fn get_folders(app: &AppHandle) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let cache = app.path().app_cache_dir().map_err(|e| format!("Failed to find the app cache folder: {}", e))?;
    let app_data = app.path().app_data_dir().map_err(|e| format!("Failed to find the app data folder: {}", e))?;
    Ok((cache, app_data))
}

pub(crate) async fn post_cleanup(service: &ChatnipService, app: &AppHandle) -> Result<CacheCleanup, String> {
    let (cache, app_data) = get_folders(app)?;
    let plan = cache_service::get_plan(service.db(), &cache, &app_data).await?;
    let mut cleanup = CacheCleanup { removed_messages_bytes: 0, removed_files_bytes: 0, conversations: 0 };
    let mut touched = std::collections::HashSet::new();
    for victim in plan {
        let removed = {
            let (cache, app_data, victim) = (cache.clone(), app_data.clone(), victim.clone());
            service
                .with_write_lock(move |pool| async move { cache_service::put_victim(&pool, &cache, &app_data, &victim).await })
                .await
        };
        match removed {
            Ok(bytes) => {
                match victim.stage {
                    Stage::Messages => cleanup.removed_messages_bytes += bytes,
                    Stage::Files | Stage::Orphans => cleanup.removed_files_bytes += bytes,
                }
                if victim.stage != Stage::Orphans {
                    touched.insert((victim.provider_id, victim.conversation_id));
                }
            }
            Err(e) => log::warn!("Cache cleanup of {} failed: {}", victim.conversation_id, e),
        }
    }
    cleanup.conversations = touched.len();
    Ok(cleanup)
}

#[tauri::command]
pub async fn get_cache_sizes(service: State<'_, ChatnipService>, app: AppHandle) -> Result<CacheSizes, String> {
    let (cache, app_data) = get_folders(&app)?;
    cache_service::get_sizes(service.db(), &cache, &app_data).await
}

#[tauri::command]
pub async fn post_cache_cleanup(service: State<'_, ChatnipService>, app: AppHandle) -> Result<CacheCleanup, String> {
    let cleanup = post_cleanup(&service, &app).await?;
    let conversations = crate::commands::get_conversations(service.clone()).await?;
    app.emit("conversations-updated", &crate::models::ConversationsResponse { data: conversations.data, is_loading: false })
        .map_err(|e| format!("Failed to emit conversations update: {}", e))?;
    Ok(cleanup)
}
