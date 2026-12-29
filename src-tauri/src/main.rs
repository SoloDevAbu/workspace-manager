#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod access;
mod automation;
mod detection;
mod navigation;
mod protection;
use tauri::Manager;
use workspace_manager::{
    database,
    platform::{Native, Platform},
};

use std::{sync::OnceLock, time::Instant};
static BOOT: OnceLock<Instant> = OnceLock::new();
fn smoke_mode() -> bool {
    static MODE: OnceLock<bool> = OnceLock::new();
    cfg!(debug_assertions) && *MODE.get_or_init(|| std::env::args_os().any(|arg| arg == "--smoke"))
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
                database::local_path(&dir).map_err(|_| "Storage unavailable")?
            };
            let start = Instant::now();
            *slot = Some(database::initialize(&path).map_err(|_| "Database unavailable")?);
            if smoke_mode() {
                println!("AUDIT_SQL {}", start.elapsed().as_micros())
            }
        }
        work(slot.as_mut().ok_or("Storage unavailable")?)
    })
    .await
    .map_err(|_| "Operation interrupted")?
}

#[tauri::command]
async fn health(window: tauri::WebviewWindow) -> Result<(&'static str, bool, Dashboard, bool)> {
    if let Some(t) = BOOT.get() {
        println!("AUDIT_HEALTH {}", t.elapsed().as_micros())
    }
    let app = window.app_handle().clone();
    with_db(window, move |db| {
        let start = Instant::now();
        let dashboard = workspace::load(db)?;
        if smoke_mode() {
            println!("AUDIT_LOAD {}", start.elapsed().as_micros())
        }
        access::seed(&app, &dashboard.items, &dashboard.prefs.theme);
        Ok((Native.name(), smoke_mode(), dashboard, access::probe()))
    })
    .await
}
#[tauri::command]
async fn change_workspace(
    window: tauri::WebviewWindow,
    change: Change,
) -> Result<Option<Workspace>> {
    let app = window.app_handle().clone();
    let deleted = if let Change::Delete { id } = &change {
        Some(*id)
    } else {
        None
    };
    with_db(window, move |db| {
        let item = workspace::apply(db, change)?;
        access::changed(&app, db, item.as_ref(), deleted);
        Ok(item)
    })
    .await
}
#[tauri::command]
async fn save_preferences(window: tauri::WebviewWindow, prefs: Preferences) -> Result<()> {
    let app = window.app_handle().clone();
    with_db(window, move |db| {
        prefs.save(db)?;
        access::theme(&app, prefs.theme);
        protection::changed();
        Ok(())
    })
    .await
}
#[tauri::command]
fn smoke_complete(window: tauri::WebviewWindow, render: u64) {
    if smoke_mode() && window.label() == "main" {
        println!("AUDIT_RENDER {render}");
        println!("WORKSPACE_SMOKE_OK");
        if access::probe() {
            access::exercise(window.app_handle().clone())
        } else {
            window.app_handle().exit(0);
        }
    }
}

fn main() {
    if smoke_mode() {
        let _ = BOOT.set(Instant::now());
    }
    let mut context = tauri::generate_context!();
    if smoke_mode() {
        context.config_mut().identifier.push_str(".probe")
    }
    let builder = access::builder();
    if let Some(t) = BOOT.get() {
        println!("AUDIT_BUILDER {}", t.elapsed().as_micros());
    }
    builder
        .plugin(navigation::guard())
        .manage(Store::default())
        .setup(|_| {
            if let Some(t) = BOOT.get() {
                println!("AUDIT_WEBVIEW {}", t.elapsed().as_micros())
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            health,
            protection::protect,
            access::access_connect,
            access::dismiss_guide,
            automation::automation,
            automation::scheduled_restore,
            access::access_save,
            access::recording,
            access::quick_list,
            access::quick_action,
            get_resources,
            save_resources,
            choose_resource,
            detection::detect_running,
            detection::restore_layout,
            detection::cancel_restore,
            detection::begin_capture,
            detection::cancel_capture,
            detection::save_capture,
            detection::load_layout,
            detection::layout_previews,
            detection::clear_layout,
            detection::edit_layout,
            access::layout_draft,
            detection::request_accessibility,
            change_workspace,
            save_preferences,
            smoke_complete
        ])
        .build(context)
        .expect("Unable to start Workspace Manager")
        .run(access::lifecycle);
}

use workspace_manager::resources::{self, Kind, Resource};
#[tauri::command]
async fn get_resources(
    window: tauri::WebviewWindow,
    id: uuid::Uuid,
) -> Result<(Vec<Resource>, Vec<usize>)> {
    let items = with_db(window, move |db| resources::read(db, id)).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let missing = items
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.available().err().map(|_| i))
            .collect();
        (items, missing)
    })
    .await
    .map_err(|_| "Unable to check resources")
}
#[tauri::command]
async fn save_resources(
    window: tauri::WebviewWindow,
    id: uuid::Uuid,
    items: Vec<Resource>,
) -> Result<Workspace> {
    let app = window.app_handle().clone();
    with_db(window, move |db| {
        let item = resources::save(db, id, &items)?;
        access::changed(&app, db, Some(&item), None);
        Ok(item)
    })
    .await
}
#[tauri::command]
async fn choose_resource(window: tauri::WebviewWindow, kind: Kind) -> Result<Option<String>> {
    if window.label() != "main" || smoke_mode() {
        return Err("Picker unavailable");
    }
    tauri::async_runtime::spawn_blocking(move || resources::choose(kind))
        .await
        .map_err(|_| "Picker unavailable")?
}
