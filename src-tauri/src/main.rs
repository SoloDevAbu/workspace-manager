#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod detection;
use tauri::Manager;
use workspace_manager::{
    database,
    platform::{Native, Platform},
};

fn smoke_mode() -> bool {
    cfg!(debug_assertions) && std::env::args_os().any(|arg| arg == "--smoke")
}

use rusqlite::Connection;
use std::sync::Mutex;
use workspace_manager::workspace::{self, Change, Dashboard, Preferences, Result, Workspace};
type Store = Mutex<Option<Connection>>;

async fn with_db<T: Send + 'static>(
    window: tauri::WebviewWindow,
    work: impl FnOnce(&mut Connection) -> Result<T> + Send + 'static,
) -> Result<T> {
    if window.label() != "main" {
        return Err("Unknown window");
    }
    tauri::async_runtime::spawn_blocking(move || {
        let store = window.state::<Store>();
        let mut slot = store.lock().map_err(|_| "Storage unavailable")?;
        if slot.is_none() {
            let path = if smoke_mode() {
                std::env::var_os("WM_SMOKE_DIR")
                    .map(std::path::PathBuf::from)
                    .ok_or("Missing isolated smoke directory")?
                    .join("smoke.sqlite")
            } else {
                let dir = window
                    .path()
                    .app_local_data_dir()
                    .map_err(|_| "Storage unavailable")?;
                std::fs::create_dir_all(&dir).map_err(|_| "Storage unavailable")?;
                dir.join("local.sqlite")
            };
            *slot = Some(database::initialize(&path).map_err(|_| "Database unavailable")?);
        }
        work(slot.as_mut().ok_or("Storage unavailable")?)
    })
    .await
    .map_err(|_| "Operation interrupted")?
}

#[tauri::command]
async fn health(window: tauri::WebviewWindow) -> Result<(&'static str, bool, Dashboard)> {
    with_db(window, |db| {
        Ok((Native.name(), smoke_mode(), workspace::load(db)?))
    })
    .await
}
#[tauri::command]
async fn change_workspace(
    window: tauri::WebviewWindow,
    change: Change,
) -> Result<Option<Workspace>> {
    with_db(window, move |db| workspace::apply(db, change)).await
}
#[tauri::command]
async fn save_preferences(window: tauri::WebviewWindow, prefs: Preferences) -> Result<()> {
    with_db(window, move |db| prefs.save(db)).await
}
#[tauri::command]
fn smoke_complete(window: tauri::WebviewWindow) {
    if smoke_mode() && window.label() == "main" {
        println!("WORKSPACE_SMOKE_OK");
        window.app_handle().exit(0);
    }
}

fn main() {
    tauri::Builder::default()
        .manage(Store::default())
        .invoke_handler(tauri::generate_handler![
            health,
            detection::detect_running,
            detection::restore_layout,
            detection::cancel_restore,
            detection::begin_capture,
            detection::cancel_capture,
            detection::save_capture,
            detection::load_layout,
            detection::clear_layout,
            detection::request_accessibility,
            change_workspace,
            save_preferences,
            smoke_complete
        ])
        .run(tauri::generate_context!())
        .expect("Unable to start Workspace Manager");
}
