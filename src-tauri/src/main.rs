#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;
use workspace_manager::{
    database,
    platform::{Native, Platform},
};

fn smoke_mode() -> bool {
    cfg!(debug_assertions) && std::env::args_os().any(|arg| arg == "--smoke")
}

#[tauri::command]
async fn health(window: tauri::WebviewWindow) -> Result<(&'static str, bool), &'static str> {
    if window.label() != "main" {
        return Err("Unknown window");
    }
    let dir = window
        .path()
        .app_local_data_dir()
        .map_err(|_| "Storage unavailable")?;
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::create_dir_all(&dir).map_err(|_| "Storage unavailable")?;
        database::initialize(&dir.join("local.sqlite")).map_err(|_| "Database unavailable")?;
        Ok((Native.name(), smoke_mode()))
    })
    .await
    .map_err(|_| "Startup interrupted")?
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
        .invoke_handler(tauri::generate_handler![health, smoke_complete])
        .run(tauri::generate_context!())
        .expect("Unable to start Workspace Manager");
}
