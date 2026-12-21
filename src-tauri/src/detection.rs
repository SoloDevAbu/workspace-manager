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
    let seed = prepare(&window)?;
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

use uuid::Uuid;
use workspace_manager::{
    capture::{self, Selection, Session, Target},
    workspace::Workspace,
};
static PREVIEW: Mutex<Option<Session>> = Mutex::new(None);

#[tauri::command]
pub async fn begin_capture(window: tauri::WebviewWindow) -> Result<(Uuid, Report)> {
    if window.label() != "main" {
        return Err("Unknown window");
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut slot = PREVIEW.try_lock().map_err(|_| "Capture busy")?;
        *slot = None;
        let report = inspect(window)?;
        #[cfg(debug_assertions)]
        let report = if super::smoke_mode() {
            let pid = std::env::var("WM_PROBE_PID")
                .ok()
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or("Missing fixture")?;
            let mut isolated = report;
            isolated.apps.retain(|a| a.pids.contains(&pid));
            for a in &mut isolated.apps {
                a.windows.retain(|w| w.pid == pid);
                a.pids.retain(|p| *p == pid);
            }
            // Persist only geometry referenced by the controlled windows.
            let mut screens = Vec::new();
            for w in isolated.apps.iter_mut().flat_map(|a| &mut a.windows) {
                if let Some(index) = w.display {
                    let local = screens.iter().position(|i| *i == index).unwrap_or_else(|| {
                        screens.push(index);
                        screens.len() - 1
                    });
                    w.display = Some(local);
                }
            }
            isolated.displays = screens
                .into_iter()
                .map(|i| isolated.displays[i].clone())
                .collect();
            isolated.issues.clear();
            isolated
        } else {
            report
        };
        let session = Session::new(report.clone())?;
        let token = session.token;
        *slot = Some(session);
        Ok((token, report))
    })
    .await
    .map_err(|_| "Capture interrupted")?
}
#[tauri::command]
pub async fn cancel_capture(window: tauri::WebviewWindow, token: Uuid) -> Result<()> {
    if window.label() != "main" {
        return Err("Unknown window");
    }
    let mut slot = PREVIEW.try_lock().map_err(|_| "Capture busy")?;
    if slot.as_ref().is_some_and(|s| s.token == token) {
        *slot = None
    }
    Ok(())
}
#[tauri::command]
pub async fn save_capture(
    window: tauri::WebviewWindow,
    token: Uuid,
    selection: Vec<Selection>,
    target: Target,
) -> Result<Workspace> {
    super::with_db(window, move |db| {
        let mut slot = PREVIEW.try_lock().map_err(|_| "Capture busy")?;
        let item = slot
            .as_mut()
            .ok_or("Scan again")?
            .save(db, token, &selection, target)?;
        *slot = None;
        Ok(item)
    })
    .await
}
#[tauri::command]
pub async fn load_layout(window: tauri::WebviewWindow, key: Uuid) -> Result<capture::Layout> {
    super::with_db(window, move |db| capture::load(db, key)).await
}
#[tauri::command]
pub async fn clear_layout(window: tauri::WebviewWindow, id: Uuid, key: Uuid) -> Result<Workspace> {
    super::with_db(window, move |db| capture::clear(db, id, key)).await
}

fn prepare(window: &tauri::WebviewWindow) -> Result<workspace_manager::platform::Scan> {
    let (send, receive) = mpsc::sync_channel(1);
    window
        .run_on_main_thread(move || {
            let _ = send.send(Native.prepare());
        })
        .map_err(|_| "Desktop unavailable")?;
    receive
        .recv_timeout(Duration::from_secs(2))
        .map_err(|_| "Desktop busy")?
}

use std::sync::atomic::{AtomicBool, Ordering};
use workspace_manager::capture::restore::{self, Outcome};
static BUSY: AtomicBool = AtomicBool::new(false);
static STOP: AtomicBool = AtomicBool::new(false);
struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release)
    }
}
#[tauri::command]
pub async fn cancel_restore(window: tauri::WebviewWindow) -> Result<()> {
    if window.label() != "main" {
        return Err("Unknown window");
    }
    STOP.store(true, Ordering::Release);
    Ok(())
}
#[tauri::command]
pub async fn restore_layout(
    window: tauri::WebviewWindow,
    key: Uuid,
    allow: Option<Uuid>,
) -> Result<Outcome> {
    if window.label() != "main" {
        return Err("Unknown window");
    }
    if BUSY.swap(true, Ordering::AcqRel) {
        return Err("Restore already running");
    }
    let guard = Guard;
    STOP.store(false, Ordering::Release);
    let snapshot = super::with_db(window.clone(), move |db| restore::read(db, key)).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let _scan = ACTIVE
            .try_lock()
            .map_err(|_| "Scan in progress. Retry shortly.")?;
        let seed = prepare(&window)?;
        let fixture = if super::smoke_mode() {
            Some(std::env::var("WM_RESTORE_FIXTURE").map_err(|_| "Missing test fixture")?)
        } else {
            None
        };
        let start = std::time::Instant::now();
        let stop = || STOP.load(Ordering::Acquire) || start.elapsed() > Duration::from_secs(45);
        let result = restore::execute(snapshot, seed, allow, fixture.as_deref(), &stop);
        if super::smoke_mode() {
            match &result {
                Ok(out) => println!(
                    "RESTORE_RESULT {} {} {} {} {}",
                    out.restored,
                    out.launched,
                    out.failed,
                    out.placement.as_micros(),
                    start.elapsed().as_millis()
                ),
                Err(_) => println!("RESTORE_ERROR"),
            }
        }
        result
    })
    .await
    .map_err(|_| "Restore interrupted")?
}
