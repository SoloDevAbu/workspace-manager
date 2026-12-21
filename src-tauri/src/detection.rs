use std::{
    sync::{mpsc, Mutex},
    time::Duration,
};
use workspace_manager::platform::{Native, Platform, Report, Result};

// A worker owns this lock until all native calls finish, including after a
// webview is closed. A second client cannot queue an overlapping scan.
static ACTIVE: Mutex<()> = Mutex::new(());

fn inspect(window: tauri::WebviewWindow) -> Result<Report> {
    let _guard = ACTIVE.try_lock().map_err(|_| "Scan already running")?;
    let (send, receive) = mpsc::sync_channel(1);
    window
        .run_on_main_thread(move || {
            let _ = send.send(Native.prepare());
        })
        .map_err(|_| "Desktop unavailable")?;
    let seed = receive
        .recv_timeout(Duration::from_secs(2))
        .map_err(|_| "Desktop busy")??;
    let report = Native.detect(seed)?;
    #[cfg(debug_assertions)]
    if super::smoke_mode() {
        if let Ok(pid) = std::env::var("WM_PROBE_PID") {
            let pid = pid.parse::<u32>().map_err(|_| "Invalid test PID")?;
            verify_probe(&report, pid)?;
        }
    }
    Ok(report)
}

#[cfg(debug_assertions)]
fn verify_probe(report: &Report, pid: u32) -> Result<()> {
    use workspace_manager::platform::Access;
    // Emit only fixed test markers. Never write metadata from the desktop.
    let Some(app) = report.apps.iter().find(|a| a.pids.contains(&pid)) else {
        println!("PROBE_APP_MISSING");
        return Err("Fixture missing");
    };
    if report
        .apps
        .iter()
        .any(|a| a.pids.contains(&std::process::id()))
        || app.identity.is_none()
    {
        println!("PROBE_IDENTITY_FAILED");
        return Err("Identity check failed");
    }
    let windows: Vec<_> = app.windows.iter().filter(|w| w.pid == pid).collect();
    if windows.len() != 2
        || windows
            .iter()
            .any(|w| w.bounds.is_none() || w.display.is_none())
    {
        println!("PROBE_GEOMETRY_FAILED");
        return Err("Geometry check failed");
    }
    if report.access == Access::Standard
        && (!windows.iter().any(|w| w.title.is_none())
            || !windows
                .iter()
                .any(|w| w.title.as_deref() == Some("Detection fixture"))
            || windows.iter().any(|w| w.state.is_none() || w.dpi.is_none()))
    {
        println!("PROBE_STATE_FAILED");
        return Err("State check failed");
    }
    if report.access == Access::Limited {
        println!("PROBE_LIMITED")
    }
    println!("PROBE_NATIVE_OK");
    Ok(())
}

#[tauri::command]
pub async fn detect_running(window: tauri::WebviewWindow) -> Result<Report> {
    if window.label() != "main" {
        return Err("Unknown window");
    }
    tauri::async_runtime::spawn_blocking(move || inspect(window))
        .await
        .map_err(|_| "Detection interrupted")?
}

#[tauri::command]
pub async fn request_accessibility(window: tauri::WebviewWindow) -> Result<()> {
    if window.label() != "main" || super::smoke_mode() {
        return Err("Request unavailable");
    }
    tauri::async_runtime::spawn_blocking(|| Native.request_access())
        .await
        .map_err(|_| "Request interrupted")?
}
