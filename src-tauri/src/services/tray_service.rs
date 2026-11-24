use crate::models::{app_setting, AppSetting};
use crate::ChatnipService;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub const ID: &str = "chatnip";
const ICON: &[u8] = include_bytes!("../../icons/tray@2x.png");
const OPEN: &str = "open";
const SYNC: &str = "sync";
const QUIT: &str = "quit";

pub async fn apply(app: &AppHandle) -> Result<(), String> {
    let pool = app.state::<ChatnipService>().db().clone();
    if AppSetting::get_bool(&pool, app_setting::TRAY_ENABLED).await? {
        put(app)
    } else {
        delete(app);
        Ok(())
    }
}

pub fn put(app: &AppHandle) -> Result<(), String> {
    if app.tray_by_id(ID).is_some() {
        return Ok(());
    }
    let open = MenuItem::with_id(app, OPEN, "Open Chatnip", true, None::<&str>).map_err(|e| e.to_string())?;
    let sync = MenuItem::with_id(app, SYNC, "Sync now", true, None::<&str>).map_err(|e| e.to_string())?;
    let quit = MenuItem::with_id(app, QUIT, "Quit Chatnip", true, None::<&str>).map_err(|e| e.to_string())?;
    let menu = Menu::with_items(app, &[&open, &sync, &quit]).map_err(|e| e.to_string())?;
    TrayIconBuilder::with_id(ID)
        .icon(tauri::image::Image::from_bytes(ICON).map_err(|e| e.to_string())?)
        .icon_as_template(true)
        .tooltip("Chatnip")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => show_window(app),
            SYNC => sync_now(app.clone()),
            QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_window(tray.app_handle());
            }
        })
        .build(app)
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete(app: &AppHandle) {
    let _ = app.remove_tray_by_id(ID);
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        window.unminimize().ok();
        window.show().ok();
        window.set_focus().ok();
    }
}

pub async fn close_to_tray(app: &AppHandle) -> bool {
    let Some(service) = app.try_state::<ChatnipService>() else { return false };
    app.tray_by_id(ID).is_some() && AppSetting::get_bool(service.db(), app_setting::TRAY_CLOSE_TO_TRAY).await.unwrap_or(true)
}

fn sync_now(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let pool = app.state::<ChatnipService>().db().clone();
        let ids: Vec<String> = match sqlx::query_scalar("SELECT id FROM provider WHERE is_enabled = 1 AND access_token IS NOT NULL AND profile_id = (SELECT id FROM profile WHERE active = 1 LIMIT 1)").fetch_all(&pool).await {
            Ok(ids) => ids,
            Err(e) => {
                log::warn!("Sync now could not list connections: {}", e);
                return;
            }
        };
        for id in ids {
            if let Err(e) = crate::services::connection_service::sync_provider(&app, &pool, &id).await {
                log::warn!("Sync of {} failed: {}", id, e);
            }
        }
    });
}
