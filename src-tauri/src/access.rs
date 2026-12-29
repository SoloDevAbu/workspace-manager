//! Desktop-only activation. Never hold the index lock across a native call.
use rusqlite::Connection;
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use tauri::{
    ipc::Channel,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use uuid::Uuid;
use workspace_manager::capture::switching::{Policies, View};
use workspace_manager::{
    activation::{Config, Preferences},
    workspace::{Result, Workspace},
};

const BAD: &str = "Desktop access unavailable";
const CONFLICT: &str = "Shortcut reserved or in use. Try another combination.";
const TRAY: &str = "workspace";
#[derive(Clone, Serialize)]
struct Entry {
    id: Uuid,
    name: String,
    icon: String,
    color: String,
    favorite: bool,
    ready: bool,
}
impl From<&Workspace> for Entry {
    fn from(w: &Workspace) -> Self {
        Self {
            id: w.id,
            name: w.data.name.clone(),
            icon: w.data.icon.clone(),
            color: w.data.color.clone(),
            favorite: w.data.favorite,
            ready: w.layout.is_some() || w.resources > 0,
        }
    }
}
#[derive(Default)]
struct Index {
    paused: Option<bool>,
    request: bool,
    session: View,
    items: Vec<Entry>,
    theme: String,
    prefs: Preferences,
    failed: Vec<String>,
    actions: Option<Channel<String>>,
    quick: Option<Channel<Catalog>>,
    registered: HashMap<u32, String>,
    pressed: HashSet<u32>,
}
#[derive(Default)]
pub struct Access {
    index: Mutex<Index>,
    opening: AtomicBool,
    tray: AtomicBool,
    quitting: AtomicBool,
    draft: AtomicBool,
    recording: AtomicBool,
    paint: AtomicBool,
    reviewed: AtomicBool,
}
#[derive(Serialize)]
pub struct Settings {
    recent: Vec<Uuid>,
    recovery: bool,
    session: View,
    config: Config,
    failed: Vec<String>,
    tray_available: bool,
}
#[derive(Serialize)]
pub struct Catalog {
    session: View,
    probe: bool,
    items: Vec<Entry>,
    theme: String,
    recent: Vec<Uuid>,
    keys: std::collections::BTreeMap<String, String>,
}
impl Index {
    fn ids(&self) -> HashSet<Uuid> {
        self.items.iter().map(|w| w.id).collect()
    }
    fn key_event(&mut self, id: u32, pressed: bool) -> Option<String> {
        if !pressed {
            self.pressed.remove(&id);
            return None;
        }
        let action = self.registered.get(&id)?;
        self.pressed.insert(id).then(|| action.clone())
    }
    fn menu(&self) -> Vec<(String, String)> {
        let mut rows = vec![
            (
                "show".into(),
                if self.request {
                    "Review automation request"
                } else {
                    "Open Workspace Manager"
                }
                .into(),
            ),
            ("switch".into(), "Quick switcher".into()),
        ];
        let mut favorites: Vec<_> = self
            .items
            .iter()
            .filter(|w| w.favorite && w.ready)
            .collect();
        favorites.sort_by_key(|w| w.name.to_lowercase());
        for w in favorites.into_iter().take(5) {
            rows.push((w.id.to_string(), format!("★  {}", w.name)))
        }
        for id in &self.prefs.recent {
            if let Some(w) = self.items.iter().find(|w| w.id == *id && w.ready) {
                let label = if self.session.active == Some(*id) {
                    if self.session.partial {
                        "Partial"
                    } else {
                        "Active"
                    }
                } else {
                    "Recent"
                };
                rows.push((format!("recent:{id}"), format!("{label} · {}", w.name)))
            }
        }
        if self.session.previous.is_some() {
            rows.push(("previous".into(), "Switch to Previous Workspace".into()))
        }
        if self.session.undo {
            rows.push(("undo".into(), "Undo Last Switch".into()))
        }
        if let Some(paused) = self.paused {
            rows.push((
                "pause".into(),
                if paused {
                    "Resume automation"
                } else {
                    "Pause automation"
                }
                .into(),
            ))
        }
        for (id, name) in [
            ("capture", "Capture current desktop"),
            ("settings", "Settings"),
            ("quit", "Quit Workspace Manager"),
        ] {
            rows.push((id.into(), name.into()))
        }
        rows
    }
}
fn enabled() -> bool {
    cfg!(any(windows, target_os = "macos")) && (!super::smoke_mode() || probe())
}
pub fn probe() -> bool {
    super::smoke_mode() && std::env::var_os("WM_ACCESS_PROBE").is_some()
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    let rows = app.state::<Access>().index.lock().unwrap().menu();
    let menu = Menu::new(app)?;
    for (action, title) in rows {
        let item = MenuItem::with_id(
            app,
            format!("wm:{action}"),
            title.replace('&', "&&"),
            true,
            None::<&str>,
        )?;
        menu.append(&item)?;
    }
    if let Some(icon) = app.tray_by_id(TRAY) {
        icon.set_menu(Some(menu))?
    } else if let Some(icon) = app.default_window_icon() {
        TrayIconBuilder::with_id(TRAY)
            .tooltip("Workspace Manager")
            .icon(icon.clone())
            .menu(&menu)
            .on_menu_event(|app, event| {
                if let Some(action) = event.id().as_ref().strip_prefix("wm:") {
                    let action = action.strip_prefix("recent:").unwrap_or(action);
                    if action == "pause" {
                        crate::automation::toggle(app)
                    } else if action == "quit" {
                        quit(app)
                    } else {
                        dispatch(app, action)
                    }
                }
            })
            .build(app)?;
        app.state::<Access>().tray.store(true, Ordering::Release);
    }
    Ok(())
}
fn settings(app: &AppHandle) -> Settings {
    let access = app.state::<Access>();
    let i = access.index.lock().unwrap();
    Settings {
        recent: i.prefs.recent.clone(),
        recovery: crate::protection::holding(),
        session: i.session.clone(),
        config: i.prefs.config.clone(),
        failed: i.failed.clone(),
        tray_available: access.tray.load(Ordering::Acquire),
    }
}
fn registrations(config: &Config) -> Result<HashMap<u32, (Shortcut, String)>> {
    config
        .keys
        .iter()
        .map(|(action, chord)| {
            let key = chord.parse::<Shortcut>().map_err(|_| CONFLICT)?;
            Ok((key.id(), (key, action.clone())))
        })
        .collect()
}
// Register additions first. A failed edit leaves the old shortcuts live.
fn apply(
    app: &AppHandle,
    db: &Connection,
    mut prefs: Preferences,
    startup: bool,
) -> Result<Settings> {
    let state = app.state::<Access>();
    let (ids, old, unavailable) = {
        let i = state.index.lock().unwrap();
        (
            i.ids(),
            i.registered.clone(),
            i.failed
                .iter()
                .filter_map(|a| i.prefs.config.keys.get(a).map(|k| (a.clone(), k.clone())))
                .collect::<HashMap<_, _>>(),
        )
    };
    if startup {
        prefs.prune(&ids)
    }
    prefs.config.validate(&ids)?;
    let next = registrations(&prefs.config)?;
    let global = app.global_shortcut();
    let mut added = vec![];
    let mut failed = vec![];
    let mut registered = HashMap::new();
    for (&id, (key, action)) in &next {
        if !old.contains_key(&id) {
            if global.register(*key).is_err() {
                if startup || unavailable.get(action) == prefs.config.keys.get(action) {
                    failed.push(action.clone());
                    continue;
                }
                for k in added {
                    let _ = global.unregister(k);
                }
                return Err(CONFLICT);
            }
            added.push(*key);
        }
        registered.insert(id, action.clone());
    }
    if !startup {
        if let Err(e) = prefs.save(db) {
            for k in added {
                let _ = global.unregister(k);
            }
            return Err(e);
        }
    }
    let previous = {
        let mut i = state.index.lock().unwrap();
        i.pressed.retain(|k| registered.contains_key(k));
        i.registered = registered;
        i.failed = failed;
        std::mem::replace(&mut i.prefs, prefs)
    };
    for (id, (key, _)) in registrations(&previous.config)? {
        if old.contains_key(&id) && !next.contains_key(&id) {
            let _ = global.unregister(key);
        }
    }
    Ok(settings(app))
}
pub fn seed(app: &AppHandle, items: &[Workspace], theme: &str) {
    if !enabled() {
        return;
    }
    let state = app.state::<Access>();
    let mut i = state.index.lock().unwrap();
    i.items = items.iter().map(Entry::from).collect();
    i.theme = theme.into();
}
pub fn theme(app: &AppHandle, value: String) {
    app.state::<Access>().index.lock().unwrap().theme = value
}
pub fn changed(app: &AppHandle, db: &Connection, item: Option<&Workspace>, deleted: Option<Uuid>) {
    if !enabled() {
        return;
    }
    crate::protection::changed();
    if deleted.is_some() {
        let _ = crate::automation::reload(app, db);
    }
    let state = app.state::<Access>();
    let (pruned, rebuild) = {
        let mut i = state.index.lock().unwrap();
        let before = i.menu();
        if let Some(w) = item {
            let entry = Entry::from(w);
            if let Some(row) = i.items.iter_mut().find(|r| r.id == w.id) {
                *row = entry
            } else {
                i.items.push(entry)
            }
        }
        let mut pruned = None;
        if let Some(id) = deleted {
            i.items.retain(|r| r.id != id);
            let mut prefs = i.prefs.clone();
            prefs.recent.retain(|v| *v != id);
            prefs.config.switching.overrides.remove(&id);
            i.session.forget(id);
            super::detection::forget(id);
            prefs.config.keys.remove(&id.to_string());
            pruned = Some(prefs);
        }
        (pruned, before != i.menu())
    };
    if let Some(prefs) = pruned {
        // Deletion must never be blocked by an unrelated failed registration.
        let mut i = state.index.lock().unwrap();
        let obsolete = i
            .prefs
            .config
            .keys
            .iter()
            .find(|(a, _)| !prefs.config.keys.contains_key(*a))
            .and_then(|(_, k)| k.parse::<Shortcut>().ok());
        i.failed.retain(|a| prefs.config.keys.contains_key(a));
        i.prefs = prefs.clone();
        if let Some(k) = obsolete {
            i.registered.remove(&k.id());
            i.pressed.remove(&k.id());
        }
        drop(i);
        if let Some(k) = obsolete {
            let _ = app.global_shortcut().unregister(k);
        }
        let _ = prefs.save(db);
    }
    if rebuild {
        let _ = tray(app);
    }
}
pub fn policies(app: &AppHandle) -> Policies {
    app.state::<Access>()
        .index
        .lock()
        .unwrap()
        .prefs
        .config
        .switching
        .clone()
}
pub fn used(app: &AppHandle, db: &Connection, view: View, recent: bool) {
    if recent && !view.partial {
        if let Some(id) = view.active {
            let _ = workspace_manager::capture::protection::recovery::remember(db, id);
        }
    }
    let state = app.state::<Access>();
    let prefs = {
        let mut i = state.index.lock().unwrap();
        let before = i.menu();
        i.session = view;
        let mut changed = None;
        if let Some(id) = i.session.active.filter(|id| {
            recent && i.prefs.recent.first() != Some(id) && i.items.iter().any(|w| w.id == *id)
        }) {
            i.prefs.used(id);
            changed = Some(i.prefs.clone());
        }
        if before == i.menu() && changed.is_none() {
            return;
        }
        changed
    };
    if let Some(prefs) = prefs {
        let _ = prefs.save(db);
    }
    let _ = tray(app);
}
#[tauri::command]
pub async fn access_connect(window: WebviewWindow, events: Channel<String>) -> Result<Settings> {
    if !enabled() {
        return Err(BAD);
    }
    let app = window.app_handle().clone();
    super::with_db(window, move |db| {
        let prefs = Preferences::load(db)?;
        app.state::<Access>().index.lock().unwrap().actions = Some(events);
        crate::protection::start(&app, db)?;
        let result = apply(&app, db, prefs, true)?;
        if crate::automation::reload(&app, db).is_err() {
            notify(&app, "events-failed")
        }
        if app.tray_by_id(TRAY).is_none() {
            let _ = tray(&app);
        }
        Ok(Settings {
            tray_available: app.state::<Access>().tray.load(Ordering::Acquire),
            ..result
        })
    })
    .await
}
#[tauri::command]
pub async fn access_save(window: WebviewWindow, config: Option<Config>) -> Result<Settings> {
    if !enabled() {
        return Err(BAD);
    }
    let app = window.app_handle().clone();
    super::with_db(window, move |db| {
        let mut prefs = app.state::<Access>().index.lock().unwrap().prefs.clone();
        prefs.config.keys = Config::default().keys;
        if let Some(c) = config {
            prefs.config = c
        }
        let result = apply(&app, db, prefs, false)?;
        crate::protection::changed();
        Ok(result)
    })
    .await
}
#[tauri::command]
pub fn quick_list(window: WebviewWindow, events: Channel<Catalog>) -> Result<Catalog> {
    if window.label() != "quick" {
        return Err(BAD);
    }
    let state = window.state::<Access>();
    let mut i = state.index.lock().unwrap();
    i.quick = Some(events);
    Ok(catalog(&i))
}
fn catalog(i: &Index) -> Catalog {
    Catalog {
        session: i.session.clone(),
        probe: probe(),
        items: i.items.clone(),
        recent: i.prefs.recent.clone(),
        theme: i.theme.clone(),
        keys: i
            .prefs
            .config
            .keys
            .iter()
            .filter(|(a, _)| !i.failed.contains(a))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    }
}
#[tauri::command]
pub fn quick_action(window: WebviewWindow, action: String) -> Result<()> {
    let app = window.app_handle();
    match window.label() {
        "main" if probe() && action == "reviewed" => {
            app.state::<Access>()
                .reviewed
                .store(true, Ordering::Release);
            return Ok(());
        }
        "main" if action == "switch" => {}
        "quick" => {
            if action == "paint" && probe() {
                app.state::<Access>().paint.store(true, Ordering::Release);
                return Ok(());
            }
            if !matches!(
                action.as_str(),
                "dismiss" | "undo" | "previous" | "create" | "settings" | "running" | "capture"
            ) {
                let id = Uuid::parse_str(action.strip_prefix("edit:").unwrap_or(&action))
                    .map_err(|_| BAD)?;
                if !app
                    .state::<Access>()
                    .index
                    .lock()
                    .unwrap()
                    .items
                    .iter()
                    .any(|w| w.id == id)
                {
                    return Err("Workspace removed");
                }
            }
            window.hide().map_err(|_| BAD)?;
            if action == "dismiss" {
                return Ok(());
            }
        }
        _ => return Err(BAD),
    }
    dispatch(app, &action);
    Ok(())
}

pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}
fn dispatch(app: &AppHandle, action: &str) {
    let access = app.state::<Access>();
    if access.quitting.load(Ordering::Acquire) {
        return;
    }
    if action == "switch" {
        if access.opening.swap(true, Ordering::AcqRel) {
            return;
        }
        let handle = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            if open(&handle).is_err() {
                show(&handle);
                notify(&handle, "unavailable")
            }
            handle
                .state::<Access>()
                .opening
                .store(false, Ordering::Release);
        });
        return;
    }
    if let Some(w) = app.get_webview_window("quick") {
        let _ = w.hide();
    }
    if action == "toggle" && access.tray.load(Ordering::Acquire) {
        if let Some(w) = app.get_webview_window("main") {
            if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(true) {
                let _ = w.hide();
                return;
            }
        }
    }
    show(app);
    if !matches!(action, "show" | "toggle") {
        notify(app, action)
    }
}
pub(crate) fn notify(app: &AppHandle, action: &str) {
    let channel = app.state::<Access>().index.lock().unwrap().actions.clone();
    if let Some(ch) = channel {
        let _ = ch.send(action.to_string());
    }
}
fn open(app: &AppHandle) -> tauri::Result<()> {
    let start = probe().then(std::time::Instant::now);
    let Some(main) = app.get_webview_window("main") else {
        return Ok(());
    };
    let refresh = {
        let access = app.state::<Access>();
        let i = access.index.lock().unwrap();
        i.quick.clone().map(|ch| (ch, catalog(&i)))
    };
    let w = match app.get_webview_window("quick") {
        Some(w) => w,
        None => WebviewWindowBuilder::new(app, "quick", WebviewUrl::App("quick.html".into()))
            .title("Quick switcher")
            .visible(false)
            .decorations(false)
            .inner_size(560., 440.)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .build()?,
    };
    place(&main, &w)?;
    w.show()?;
    w.set_focus()?;
    if let Some(t) = start {
        println!("ACCESS_SHOW {}", t.elapsed().as_micros());
    }
    if let Some((ch, data)) = refresh {
        ch.send(data)?
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn place(main: &WebviewWindow, w: &WebviewWindow) -> tauri::Result<()> {
    let monitor = main
        .cursor_position()
        .ok()
        .and_then(|p| main.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| main.current_monitor().ok().flatten());
    if let Some(m) = monitor {
        let a = m.work_area();
        let (x, y, width, height) = position(
            a.position.x,
            a.position.y,
            a.size.width,
            a.size.height,
            m.scale_factor(),
        );
        w.set_position(tauri::PhysicalPosition::new(x, y))?;
        w.set_size(tauri::PhysicalSize::new(width, height))?;
    } else {
        w.center()?
    }

    Ok(())
}

// AppKit's mouse location and visibleFrame share a bottom-left point space.
// Use logical positions so the old monitor's backing factor cannot be applied
// to a physical coordinate from a different screen.
#[cfg(target_os = "macos")]
fn place(main: &WebviewWindow, w: &WebviewWindow) -> tauri::Result<()> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSEvent, NSScreen};
    let target = super::detection::on_main(main, || {
        let mtm = MainThreadMarker::new().ok_or(BAD)?;
        let screens = NSScreen::screens(mtm);
        let p = NSEvent::mouseLocation();
        for i in 0..screens.len() {
            let screen = screens.objectAtIndex(i);
            let r = screen.frame();
            if p.x >= r.origin.x
                && p.x < r.origin.x + r.size.width
                && p.y >= r.origin.y
                && p.y < r.origin.y + r.size.height
            {
                let a = screen.visibleFrame();
                let top = screens.objectAtIndex(0).frame().size.height;
                return Ok(position(
                    a.origin.x.round() as i32,
                    (top - a.origin.y - a.size.height).round() as i32,
                    a.size.width as u32,
                    a.size.height as u32,
                    1.0,
                ));
            }
        }
        Err(BAD)
    });
    if let Ok((x, y, width, height)) = target {
        w.set_size(tauri::LogicalSize::new(width, height))?;
        w.set_position(tauri::LogicalPosition::new(x, y))
    } else {
        w.center()
    }
}
fn position(x: i32, y: i32, width: u32, height: u32, scale: f64) -> (i32, i32, u32, u32) {
    let w = width.min((560. * scale).round() as u32);
    let h = height.min((440. * scale).round() as u32);
    (
        x + ((width - w) / 2) as i32,
        y + ((height - h) / 3) as i32,
        w,
        h,
    )
}
#[tauri::command]
pub fn layout_draft(window: WebviewWindow, active: bool) -> Result<()> {
    if window.label() != "main" {
        return Err(BAD);
    }
    window
        .state::<Access>()
        .draft
        .store(active, Ordering::Release);
    Ok(())
}
fn protect_draft(app: &AppHandle) -> bool {
    if !app.state::<Access>().draft.load(Ordering::Acquire) {
        return false;
    }
    show(app);
    notify(app, "close-editor");
    true
}
fn quit(app: &AppHandle) {
    if protect_draft(app) {
        return;
    }

    let state = app.state::<Access>();
    if state.quitting.swap(true, Ordering::AcqRel) {
        return;
    }
    super::detection::shutdown();
    app.exit(0)
}
pub fn builder() -> tauri::Builder<tauri::Wry> {
    let mut builder = tauri::Builder::default().manage(Access::default());
    if enabled() {
        builder = builder
            .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
            .plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(|app, key, event| {
                        let action = app
                            .state::<Access>()
                            .index
                            .lock()
                            .unwrap()
                            .key_event(key.id(), event.state == ShortcutState::Pressed);
                        if let Some(action) = action {
                            if app.state::<Access>().recording.load(Ordering::Acquire) {
                                notify(app, "conflict")
                            } else {
                                dispatch(app, &action)
                            }
                        }
                    })
                    .build(),
            );
    }
    builder.on_window_event(|w, event| {
        let app = w.app_handle();
        let access = app.state::<Access>();
        if !enabled() || access.quitting.load(Ordering::Acquire) {
            return;
        }
        match (w.label(), event) {
            ("main", WindowEvent::Focused(false)) => {
                access.recording.store(false, Ordering::Release)
            }
            ("quick", WindowEvent::Focused(false)) => {
                let _ = w.hide();
            }
            ("quick", WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                let _ = w.hide();
            }
            ("main", WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                if access.tray.load(Ordering::Acquire)
                    && access.index.lock().unwrap().prefs.config.tray
                {
                    let _ = w.hide();
                } else {
                    quit(app)
                }
            }
            _ => (),
        }
    })
}
pub fn lifecycle(app: &AppHandle, event: tauri::RunEvent) {
    if !enabled() {
        return;
    }
    #[cfg(target_os = "macos")]
    if matches!(event, tauri::RunEvent::Reopen { .. }) {
        show(app)
    }
    if let tauri::RunEvent::ExitRequested { ref api, .. } = event {
        if protect_draft(app) {
            api.prevent_exit();
        }
    }
    if matches!(event, tauri::RunEvent::Exit) {
        crate::protection::stop(app);
        crate::automation::shutdown(app);
        super::detection::shutdown();
        let _ = app.global_shortcut().unregister_all();
        app.remove_tray_by_id(TRAY);
    }
}

#[tauri::command]
pub fn recording(window: WebviewWindow, active: bool) -> Result<()> {
    if window.label() != "main" {
        return Err(BAD);
    }
    window
        .state::<Access>()
        .recording
        .store(active, Ordering::Release);
    Ok(())
}

// Debug smoke only. The independent database holds a single synthetic workspace.
pub fn exercise(app: AppHandle) {
    tauri::async_runtime::spawn_blocking(move || {
        if probe_windows(&app).is_ok() {
            println!("ACCESS_OK")
        } else {
            println!("ACCESS_FAILED")
        }
        quit(&app)
    });
}
fn probe_windows(app: &AppHandle) -> Result<()> {
    use std::{
        thread::sleep,
        time::{Duration, Instant},
    };
    let wait = |test: &dyn Fn() -> bool| {
        let start = Instant::now();
        while !test() {
            if start.elapsed() > Duration::from_secs(5) {
                return Err(BAD);
            }
            sleep(Duration::from_millis(2))
        }
        Ok(())
    };
    let state = app.state::<Access>();
    let global = app.global_shortcut();
    // Both bindings and close behavior must have come through startup IPC and SQLite.
    let main = app.get_webview_window("main").ok_or(BAD)?;
    let key = "Ctrl+Alt+Shift+9".parse::<Shortcut>().map_err(|_| BAD)?;
    let direct = "Ctrl+Alt+Shift+8".parse::<Shortcut>().map_err(|_| BAD)?;
    if app.tray_by_id(TRAY).is_none() || !global.is_registered(key) || !global.is_registered(direct)
    {
        return Err(BAD);
    }
    let press = |key: Shortcut| -> Result<()> {
        let action = state
            .index
            .lock()
            .unwrap()
            .key_event(key.id(), true)
            .ok_or(BAD)?;
        dispatch(app, &action);
        state.index.lock().unwrap().key_event(key.id(), false);
        Ok(())
    };
    main.close().map_err(|_| BAD)?;
    wait(&|| !main.is_visible().unwrap_or(true))?;
    println!("ACCESS_HIDDEN");
    wait(&|| main.is_visible().unwrap_or(false))?;
    dispatch(app, "toggle");
    wait(&|| !main.is_visible().unwrap_or(true))?;
    for _ in 0..21 {
        state.paint.store(false, Ordering::Release);
        let start = Instant::now();
        press(key)?;
        wait(&|| state.paint.load(Ordering::Acquire) && !state.opening.load(Ordering::Acquire))?;
        println!("ACCESS_READY {}", start.elapsed().as_micros());
        let quick = app.get_webview_window("quick").ok_or(BAD)?;
        quick_action(quick.clone(), "dismiss".into())?;
        wait(&|| !quick.is_visible().unwrap_or(true))?;
        sleep(Duration::from_millis(40))
    }
    if main.is_visible().unwrap_or(true) {
        return Err(BAD);
    }
    if let Some(secs) = std::env::var("WM_TRAY_SOAK_SECONDS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|s| *s > 0)
    {
        println!("ACCESS_IDLE");
        sleep(Duration::from_secs(secs.min(3600)));
        println!("ACCESS_IDLE");
    }
    crate::automation::probe(&main)?;
    press(direct)?;
    wait(&|| main.is_visible().unwrap_or(false) && state.reviewed.load(Ordering::Acquire))?;
    println!("ACCESS_REVIEW_OK");
    global.unregister(key).map_err(|_| BAD)?;
    if global.is_registered(key) {
        return Err(BAD);
    }
    Ok(())
}

pub fn pending(app: &AppHandle, request: bool) {
    let state = app.state::<Access>();
    let mut i = state.index.lock().unwrap();
    if i.request != request {
        i.request = request;
        drop(i);
        let _ = tray(app);
    }
}
pub fn automation_menu(app: &AppHandle, paused: Option<bool>) {
    let state = app.state::<Access>();
    let mut i = state.index.lock().unwrap();
    if i.paused != paused {
        i.paused = paused;
        drop(i);
        let _ = tray(app);
    }
}
pub fn occupied(app: &AppHandle) -> bool {
    let a = app.state::<Access>();
    a.quitting.load(Ordering::Acquire)
        || a.draft.load(Ordering::Acquire)
        || a.recording.load(Ordering::Acquire)
        || a.opening.load(Ordering::Acquire)
        || app
            .get_webview_window("quick")
            .is_some_and(|w| w.is_visible().unwrap_or(true))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_required_before_repeating_and_removal_silences_events() {
        let mut i = Index::default();
        i.registered.insert(5, "switch".into());
        assert_eq!(i.key_event(5, true).as_deref(), Some("switch"));
        assert!(i.key_event(5, true).is_none());
        assert!(i.key_event(5, false).is_none());
        i.registered.insert(5, "capture".into());
        assert_eq!(i.key_event(5, true).as_deref(), Some("capture"));
        i.registered.clear();
        assert!(i.key_event(5, true).is_none());
    }
    #[test]
    fn menu_requires_ready_workspace_and_catalog_omits_failed_keys() {
        let mut i = Index::default();
        let id = Uuid::new_v4();
        i.items.push(Entry {
            id,
            name: "Studio".into(),
            icon: "Folder".into(),
            color: "Teal".into(),
            favorite: true,
            ready: false,
        });
        i.prefs.used(id);
        i.failed.push("toggle".into());
        assert_eq!(i.menu().len(), 5);
        i.items[0].ready = true;
        assert_eq!(i.menu()[2].0, id.to_string());
        assert_eq!(i.menu()[3].0, format!("recent:{id}"));
        assert!(!catalog(&i).keys.contains_key("toggle"));
        assert_eq!(registrations(&i.prefs.config).unwrap().len(), 3);
    }
    #[test]
    fn switching_actions_follow_session_availability() {
        let mut i = Index::default();
        assert!(!i.menu().iter().any(|(k, _)| k == "undo" || k == "previous"));
        i.session.undo = true;
        i.session.previous = Some(Uuid::new_v4());
        for key in ["undo", "previous"] {
            assert!(i.menu().iter().any(|(k, _)| k == key));
            i.registered.insert(42, key.into());
            assert_eq!(i.key_event(42, true).as_deref(), Some(key));
            assert!(i.key_event(42, true).is_none());
            i.key_event(42, false);
        }
        assert!(catalog(&i).session.undo);
    }
    #[test]
    fn mixed_dpi_stays_inside_active_work_area() {
        assert_eq!(
            position(-1920, -100, 1920, 1050, 1.5),
            (-1380, 30, 840, 660)
        );
        assert_eq!(position(0, 0, 800, 600, 2.), (0, 0, 800, 600))
    }
}

#[tauri::command]
pub async fn dismiss_guide(window: WebviewWindow) -> Result<()> {
    super::with_db(window, |db| workspace_manager::workspace::dismiss_guide(db)).await
}
