use std::{
    sync::{mpsc, Mutex},
    time::Duration,
};
use tauri::Manager;
use workspace_manager::platform::{Native, Platform, Report, Result};
use workspace_manager::{capture::monitors, platform::Display};

// A worker owns this lock until all native calls finish, including after a
// webview is closed. A second client cannot queue an overlapping scan.
static ACTIVE: Mutex<()> = Mutex::new(());

pub fn busy() -> bool {
    RUNS.lock().map_or(true, |s| s.active.is_some())
}
pub fn inspect(window: tauri::WebviewWindow) -> Result<Report> {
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
        let start = std::time::Instant::now();
        let report = inspect(window)?;
        if super::smoke_mode() {
            println!("AUDIT_SCAN {}", start.elapsed().as_micros())
        }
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
    let app = window.app_handle().clone();
    super::with_db(window, move |db| {
        let mut slot = PREVIEW.try_lock().map_err(|_| "Capture busy")?;
        let start = std::time::Instant::now();
        let item = slot
            .as_mut()
            .ok_or("Scan again")?
            .save(db, token, &selection, target)?;
        *slot = None;
        if super::smoke_mode() {
            println!("AUDIT_SAVE {}", start.elapsed().as_micros());
            #[cfg(debug_assertions)]
            {
                static VERIFIED: std::sync::OnceLock<Result<()>> = std::sync::OnceLock::new();
                (*VERIFIED.get_or_init(|| {
                    capture::protection::fixture_roundtrip(db, item.id)?;
                    println!("RECOVERY_FIXTURE_OK");
                    Ok(())
                }))?;
            }
        }
        super::access::changed(&app, db, Some(&item), None);
        Ok(item)
    })
    .await
}
#[tauri::command]
pub async fn layout_previews(
    window: tauri::WebviewWindow,
    keys: Vec<Uuid>,
) -> Result<Vec<Option<capture::preview::Drawing>>> {
    let batch = super::with_db(window, move |db| capture::preview::read(db, &keys)).await?;
    tauri::async_runtime::spawn_blocking(move || batch.draw())
        .await
        .map_err(|_| "Preview unavailable")
}
#[tauri::command]
pub async fn load_layout(window: tauri::WebviewWindow, key: Uuid) -> Result<monitors::Details> {
    let layout = super::with_db(window.clone(), move |db| capture::load(db, key)).await?;
    tauri::async_runtime::spawn_blocking(move || {
        monitors::details(layout, key, inventory(&window).unwrap_or_default())
    })
    .await
    .map_err(|_| "Displays unavailable")?
}
#[tauri::command]
pub async fn clear_layout(window: tauri::WebviewWindow, id: Uuid, key: Uuid) -> Result<Workspace> {
    let app = window.app_handle().clone();
    super::with_db(window, move |db| {
        let item = capture::clear(db, id, key)?;
        super::access::changed(&app, db, Some(&item), None);
        Ok(item)
    })
    .await
}

fn prepare(window: &tauri::WebviewWindow) -> Result<workspace_manager::platform::Scan> {
    on_main(window, || Native.prepare())
}
pub(crate) fn inventory(_window: &tauri::WebviewWindow) -> Result<Vec<Display>> {
    #[cfg(target_os = "macos")]
    return on_main(_window, || Native.screens());
    #[cfg(not(target_os = "macos"))]
    Native.screens()
}
pub(super) fn on_main<T: Send + 'static>(
    window: &tauri::WebviewWindow,
    task: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    let (send, receive) = mpsc::sync_channel(1);
    window
        .run_on_main_thread(move || {
            let _ = send.send(task());
        })
        .map_err(|_| "Desktop unavailable")?;
    receive
        .recv_timeout(Duration::from_secs(2))
        .map_err(|_| "Desktop busy")?
}

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use workspace_manager::capture::restore::{self, Outcome};

// Install the run ID and stop flag together. A delayed cancellation must
// never affect a later retry or be cleared by startup of the same operation.
#[derive(Default)]
struct Restores {
    active: Option<(Uuid, Arc<AtomicBool>)>,
    early: Option<Uuid>,
}
impl Restores {
    fn begin(&mut self, id: Uuid) -> Result<Arc<AtomicBool>> {
        if self.active.is_some() {
            return Err("Restore already running");
        }
        if self.early.take() == Some(id) {
            return Err("Cancelled");
        }
        let flag = Arc::new(AtomicBool::new(false));
        self.active = Some((id, flag.clone()));
        Ok(flag)
    }
    fn cancel(&mut self, id: Uuid) {
        if let Some((current, flag)) = &self.active {
            if *current == id {
                flag.store(true, Ordering::Release)
            }
        } else {
            self.early = Some(id)
        }
    }
}
static RUNS: Mutex<Restores> = Mutex::new(Restores {
    active: None,
    early: None,
});
struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        if let Ok(mut state) = RUNS.lock() {
            state.active = None
        }
    }
}
#[tauri::command]
pub async fn cancel_restore(window: tauri::WebviewWindow, run: Uuid) -> Result<()> {
    if window.label() != "main" {
        return Err("Unknown window");
    }
    RUNS.lock().map_err(|_| "Restore interrupted")?.cancel(run);
    Ok(())
}
#[test]
fn cancellation_belongs_to_one_operation() {
    let mut runs = Restores::default();
    let a = Uuid::new_v4();
    let b = Uuid::new_v4();
    runs.cancel(a);
    assert!(runs.begin(a).is_err());
    let flag = runs.begin(b).unwrap();
    assert!(runs.begin(a).is_err());
    runs.cancel(a);
    assert!(!flag.load(Ordering::Acquire));
    runs.cancel(b);
    assert!(flag.load(Ordering::Acquire));
}
use std::{collections::HashSet, time::Instant};
use workspace_manager::{
    capture::switching::{Context, Mode, Session as SwitchSession},
    platform::{Desktop, Operations},
};
use workspace_manager::{platform, resources};
static SESSION: std::sync::LazyLock<Mutex<SwitchSession>> =
    std::sync::LazyLock::new(Default::default);
pub fn forget(id: Uuid) {
    if let Ok(mut s) = SESSION.try_lock() {
        s.forget(id)
    }
}
fn resource_key(r: &resources::Resource) -> Option<String> {
    (r.kind != resources::Kind::Application && !r.new_window).then(|| {
        platform::fingerprint(
            &serde_json::to_string(&(r.kind, &r.target, r.code)).expect("resource identity"),
        )
    })
}
struct Consent {
    token: Uuid,
    digest: String,
    created: Instant,
    completed: Option<(Outcome, HashSet<String>)>,
}
static CONSENT: Mutex<Option<Consent>> = Mutex::new(None);
fn remember(
    token: Uuid,
    digest: String,
    completed: Option<(Outcome, HashSet<String>)>,
) -> Result<()> {
    *CONSENT.lock().map_err(|_| "Restore interrupted")? = Some(Consent {
        token,
        digest,
        created: Instant::now(),
        completed,
    });
    Ok(())
}
fn consume(allow: Option<Uuid>, digest: &str, review: &str) -> Result<Option<Consent>> {
    Ok(CONSENT
        .lock()
        .map_err(|_| "Restore interrupted")?
        .take()
        .filter(|c| {
            Some(c.token) == allow
                && c.digest
                    == if c.completed.is_some() {
                        digest
                    } else {
                        review
                    }
                && c.created.elapsed() < Duration::from_secs(120)
        }))
}
#[test]
fn resource_approval_is_single_use_and_bound_to_config() {
    let id = Uuid::new_v4();
    remember(id, "a".into(), None).unwrap();
    assert!(consume(Some(id), "b", "b").unwrap().is_none());
    assert!(consume(Some(id), "a", "a").unwrap().is_none());
    remember(id, "a".into(), Some((Outcome::default(), HashSet::new()))).unwrap();
    assert!(consume(Some(id), "a", "a")
        .unwrap()
        .unwrap()
        .completed
        .is_some());
    assert!(consume(Some(id), "a", "a").unwrap().is_none());
}
#[tauri::command]
pub async fn restore_layout(
    window: tauri::WebviewWindow,
    key: Option<Uuid>,
    workspace: Option<Uuid>,
    allow: Option<Uuid>,
    mapping: Option<monitors::Overrides>,
    undo: Option<bool>,
    run: Uuid,
) -> Result<Outcome> {
    if window.label() != "main" {
        return Err("Unknown window");
    }
    let undo = undo.unwrap_or(false);
    if undo && (workspace.is_some() || key.is_some() || mapping.is_some() || allow.is_some()) {
        return Err("Invalid undo");
    }
    let flag = RUNS.lock().map_err(|_| "Restore interrupted")?.begin(run)?;
    crate::automation::manual(window.app_handle(), run);
    let guard = Arc::new(Guard);
    let worker_guard = guard.clone();
    let deadline = Instant::now() + Duration::from_secs(45);
    let (mut snapshot, list) = if undo {
        (None, vec![])
    } else {
        super::with_db(window.clone(), move |db| {
            let snapshot = key.map(|k| restore::read(db, k)).transpose()?;
            let list = if let Some(id) = workspace {
                if snapshot.as_ref().is_some_and(|s| s.owner != id) {
                    return Err("Layout changed");
                }
                resources::read(db, id)?
            } else {
                vec![]
            };
            Ok((snapshot, list))
        })
        .await?
    };
    let owner = workspace.or_else(|| snapshot.as_ref().map(|s| s.owner));
    let owner_window = window.clone();
    let prefs = super::access::policies(window.app_handle());
    let result = tauri::async_runtime::spawn_blocking(move || {
        let _guard = worker_guard;
        let _scan = ACTIVE
            .try_lock()
            .map_err(|_| "Scan in progress. Retry shortly.")?;
        let fixture = if super::smoke_mode() {
            Some(std::env::var("WM_RESTORE_FIXTURE").map_err(|_| "Missing test fixture")?)
        } else {
            None
        };
        let start = Instant::now();
        let stop = || flag.load(Ordering::Acquire) || Instant::now() >= deadline;
        if stop() {
            return Err(platform::CANCELLED);
        }
        let mut session = SESSION.try_lock().map_err(|_| "Switch busy")?;
        let inventory_now = || inventory(&window);
        if undo {
            let desktop = Desktop::start(prepare(&window)?)?;
            *CONSENT.lock().map_err(|_| "Restore interrupted")? = None;
            restore::discard_approval()?;
            let reversed = session.undo(Context {
                desktop: &desktop,
                inventory: &inventory_now,
                stop: &stop,
                fixture: fixture.as_deref(),
            });
            if super::smoke_mode() {
                if let Ok(v) = &reversed {
                    println!("SWITCH_STAGE undo {} {}", v.restored, v.failed)
                }
            }
            return reversed;
        }
        let id = owner.ok_or("Workspace unavailable")?;
        let policy = prefs.policy(id);
        let mut items = resources::plan(&list);
        let mut opened = HashSet::new();
        let mut keys = HashSet::new();
        let mut opaque = false;
        for r in &items {
            if let Some(key) = platform::app_key(r) {
                keys.insert(key);
            } else {
                opaque = true
            }
        }
        let continuing = session.continuing(allow);
        if !policy.repeat {
            items.retain(|r| {
                if let Some(hash) = resource_key(r).filter(|h| session.opened.contains(h)) {
                    opened.insert(hash);
                    return continuing;
                }
                true
            });
        }
        let reused = opened.len();
        let mut manual = Outcome::default();
        let mut requested = HashSet::new();
        let mut fingerprint = None;
        if reused > 0 || !items.is_empty() {
            fingerprint = Some(platform::fingerprint(
                &serde_json::to_string(&(workspace, key, &list, policy))
                    .map_err(|_| "Configuration unavailable")?,
            ));
        }
        if !items.is_empty() {
            let digest = fingerprint.as_deref().ok_or("Review unavailable")?;
            // Bind an initial review to the exact dispatch subset. A second
            // review only authorizes missing snapshot apps, never more resources.
            let review_digest = platform::fingerprint(
                &serde_json::to_string(&(&digest, &items)).map_err(|_| "Review unavailable")?,
            );
            let consent = consume(allow, digest, &review_digest)?;
            let Some(consent) = consent else {
                let preview = resources::review(&items);
                remember(
                    preview.confirm.ok_or("Review unavailable")?,
                    review_digest,
                    None,
                )?;
                return Ok(preview);
            };

            if let Some(previous) = consent.completed {
                if continuing {
                    opened.clone_from(&session.opened);
                }
                (manual, requested) = previous
            } else {
                if let Some(choices) = &mapping {
                    snapshot
                        .as_ref()
                        .ok_or("Layout changed")?
                        .check_mapping(choices, &inventory(&window)?)?;
                }
                manual = resources::execute(&items, &stop, |r| {
                    if fixture.as_ref().is_some_and(|path| {
                        r.kind != resources::Kind::Application || path != &r.target
                    }) {
                        return Err(platform::BLOCKED);
                    }
                    let app = platform::app_key(r);
                    if app.as_ref().is_some_and(|id| requested.contains(id))
                        && r.kind == resources::Kind::Application
                        && r.directory.is_empty()
                        && !r.new_window
                    {
                        return Ok("Already requested");
                    }
                    let message = platform::open_resource(r, fixture.as_deref(), &stop)?;
                    if let Some(hash) = resource_key(r) {
                        opened.insert(hash);
                    }
                    if let Some(id) = app {
                        requested.insert(id);
                    }
                    Ok(message)
                });
            }
        }
        if reused > 0 && !continuing {
            manual
                .rows
                .push(format!("{} shared resources already opened", reused));
            manual.activated = true;
        }
        // The fixture supplies its route only on the initial move. Keep
        // reapplication and the final no-op free of test-only mutations.
        #[cfg(debug_assertions)]
        let verify_switch = super::smoke_mode()
            && mapping.is_some()
            && std::env::var_os("WM_SWITCH_TEST").is_some();
        let mut desktop = None;
        let mut result = if stop() || snapshot.is_none() {
            if stop() && manual.failed == 0 {
                manual.issue("Restore", platform::CANCELLED)
            }
            if manual.rows.is_empty() {
                manual.rows.push("No enabled resources".into())
            }
            if !stop() && manual.activated && policy.mode != Mode::Leave && !opaque {
                match prepare(&window).and_then(Desktop::start) {
                    Ok(d) => desktop = Some(d),
                    Err(e) => manual.issue("Minimize", e),
                }
            }
            Ok(manual)
        } else {
            let mut layout = snapshot.take().ok_or("Layout unavailable")?;
            layout.requested = requested;
            if policy.keep {
                layout.keep = session.shared(id, allow)
            }
            let requested = layout.requested.clone();
            let result = prepare(&window).and_then(Desktop::start).and_then(|d| {
                restore::execute(
                    layout,
                    desktop.insert(d),
                    allow,
                    fixture.as_deref(),
                    &stop,
                    mapping,
                    &inventory_now,
                )
            });
            if fingerprint.is_some() {
                match result {
                    Ok(mut out) => {
                        out.rows.splice(0..0, manual.rows.iter().cloned());
                        out.activated |= manual.activated;
                        out.failed += manual.failed;
                        out.launched += manual.launched;
                        if let (Some(token), Some(digest)) = (out.confirm, fingerprint) {
                            remember(token, digest, Some((manual, requested)))?
                        }
                        Ok(out)
                    }
                    Err(e) => {
                        manual.issue("Layout", e);
                        Ok(manual)
                    }
                }
            } else {
                result
            }
        };
        if let Ok(out) = &mut result {
            out.trace.keys.extend(keys);
            let context = desktop.as_ref().map(|d| Context {
                desktop: d,
                inventory: &inventory_now,
                stop: &stop,
                fixture: fixture.as_deref(),
            });
            session.finish(id, &prefs, context, allow, opened, opaque, out);
            if super::smoke_mode() {
                println!(
                    "SWITCH_STAGE applied {} {} {}",
                    out.restored,
                    out.failed,
                    u8::from(out.session.undo)
                )
            }
            #[cfg(debug_assertions)]
            if verify_switch && out.session.undo {
                let d = desktop.as_ref().ok_or(platform::BLOCKED)?;
                session.probe(Context {
                    desktop: d,
                    inventory: &inventory_now,
                    stop: &stop,
                    fixture: fixture.as_deref(),
                })?;
                println!("SWITCH_VERIFIED");
            }
        }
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
    .map_err(|_| "Restore interrupted")??;
    if let Some(token) = allow {
        crate::automation::approved(&owner_window, token, result.confirm, result.failed).await;
    }
    if !super::smoke_mode() && result.confirm.is_some() {
        super::access::show(owner_window.app_handle())
    }
    if !super::smoke_mode() && !result.review {
        let app = owner_window.app_handle().clone();
        let view = result.session.clone();
        let recent = !undo && (result.activated || result.restored > 0 || result.launched > 0);
        let _ = super::with_db(owner_window, move |db| {
            super::access::used(&app, db, view, recent);
            Ok(())
        })
        .await;
    }
    drop(guard);
    Ok(result)
}
pub fn shutdown() {
    if let Ok(state) = RUNS.lock() {
        if let Some((_, flag)) = &state.active {
            flag.store(true, Ordering::Release)
        }
    }
}

#[tauri::command]
pub async fn edit_layout(
    window: tauri::WebviewWindow,
    id: Uuid,
    key: Uuid,
    edits: Vec<capture::editor::Edit>,
    name: Option<String>,
) -> Result<Workspace> {
    let app = window.app_handle().clone();
    super::with_db(window, move |db| {
        let state = RUNS.lock().map_err(|_| "Restore interrupted")?;
        if state.active.is_some() {
            return Err("Finish restoration before saving");
        }
        let item = capture::editor::save(db, id, key, edits, name)?;
        drop(state);
        super::access::changed(&app, db, Some(&item), None);
        Ok(item)
    })
    .await
}

#[test]
fn shared_resources_are_exact_and_new_windows_are_never_suppressed() {
    use resources::{Kind, Resource};
    let mut r = Resource {
        kind: Kind::Website,
        target: "https://example.invalid/".into(),
        name: String::new(),
        enabled: true,
        delay: 0,
        skip: false,
        code: false,
        new_window: false,
        directory: String::new(),
    };
    let hash = resource_key(&r).unwrap();
    assert!(!hash.contains("example"));
    r.name = "custom".into();
    r.delay = 3;
    assert_eq!(resource_key(&r).unwrap(), hash);
    r.target.push('a');
    assert_ne!(resource_key(&r).unwrap(), hash);
    r.kind = Kind::Application;
    assert!(resource_key(&r).is_none());
    r.kind = Kind::Project;
    r.new_window = true;
    assert!(resource_key(&r).is_none());
}
