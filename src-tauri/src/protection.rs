//! Desktop boundary. File locations originate exclusively in native pickers.
use crate::{access, automation, detection, Store};
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, SyncSender},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, WebviewWindow};
use uuid::Uuid;
use workspace_manager::{
    capture::protection::{
        self as store,
        archive::{self, Archive, Choice, Summary},
        recovery, Options,
    },
    platform::{Native, Platform},
    workspace::Result,
};

const BAD: &str = "Protection unavailable";
const STALE: &str = "Open the backup again";
// Dropping a channel does not revoke a scan or encode already in flight.
static GENERATION: AtomicU64 = AtomicU64::new(0);
static BACKUP: Mutex<()> = Mutex::new(());
fn current(id: u64) -> bool {
    GENERATION.load(Ordering::Acquire) == id
}
static STARTED: AtomicBool = AtomicBool::new(false);
static HOLD: AtomicBool = AtomicBool::new(false);
static FAILURE: Mutex<Option<&'static str>> = Mutex::new(None);
struct Worker {
    sender: SyncSender<()>,
    backups: bool,
}
static WORKER: Mutex<Option<Worker>> = Mutex::new(None);
static IMPORT: Mutex<Option<Pending>> = Mutex::new(None);
struct Pending {
    token: Uuid,
    at: Instant,
    file: Archive,
    summary: Summary,
}
fn take_preview(slot: &mut Option<Pending>, token: Uuid) -> Result<Pending> {
    if slot
        .as_ref()
        .is_some_and(|p| p.at.elapsed() >= Duration::from_secs(600))
    {
        slot.take();
    }
    slot.take_if(|p| p.token == token).ok_or(STALE)
}

#[test]
fn stale_import_cannot_consume_another_preview() {
    let db = workspace_manager::database::initialize(":memory:".as_ref()).unwrap();
    let file = Archive::parse(&archive::export(&db, None).unwrap()).unwrap();
    let token = Uuid::new_v4();
    let mut slot = Some(Pending {
        summary: file.summary(&db).unwrap(),
        token,
        at: Instant::now(),
        file,
    });
    assert!(take_preview(&mut slot, Uuid::new_v4()).is_err());
    let mut entry = take_preview(&mut slot, token).unwrap();
    assert!(take_preview(&mut slot, token).is_err());
    entry.at -= Duration::from_secs(601);
    slot = Some(entry);
    assert!(take_preview(&mut slot, token).is_err());
    assert!(slot.is_none());
}
pub fn holding() -> bool {
    HOLD.load(Ordering::Acquire)
}
pub fn start(app: &AppHandle, db: &mut Connection) -> Result<()> {
    if crate::smoke_mode() || STARTED.load(Ordering::Acquire) {
        return Ok(());
    }
    let prompt = recovery::begin(db)?;
    HOLD.store(prompt, Ordering::Release);
    configure(app, db)?;
    STARTED.store(true, Ordering::Release);
    Ok(())
}
fn configure(app: &AppHandle, db: &Connection) -> Result<()> {
    let opts = Options::read(db)?;
    let mut slot = WORKER.lock().map_err(|_| BAD)?;
    let generation = GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
    slot.take();
    let interval = (!holding() && opts.recovery && opts.minutes > 0)
        .then(|| Duration::from_secs(u64::from(opts.minutes) * 60));
    if interval.is_some() || opts.backups {
        let (tx, rx) = mpsc::sync_channel(1);
        let handle = app.clone();
        std::thread::Builder::new()
            .name("local-protection".into())
            .spawn(move || worker(handle, rx, interval, opts.backups, generation))
            .map_err(|_| BAD)?;
        *slot = Some(Worker {
            sender: tx,
            backups: opts.backups,
        })
    }
    Ok(())
}
pub fn changed() {
    if let Ok(slot) = WORKER.lock() {
        if let Some(worker) = slot.as_ref().filter(|w| w.backups) {
            let _ = worker.sender.try_send(());
        }
    }
}
pub fn stop(app: &AppHandle) {
    if !STARTED.load(Ordering::Acquire) {
        return;
    }
    if let Ok(mut w) = WORKER.lock() {
        GENERATION.fetch_add(1, Ordering::AcqRel);
        w.take();
    }
    // Avoid a main-thread wait on a worker awaiting AppKit. A missed clean
    // marker can cause a harmless extra prompt, never unattended recovery.
    let state = app.state::<Store>();
    if let Ok(mut guard) = state.try_lock() {
        if let Some(db) = guard.as_mut() {
            let _ = recovery::clean(db);
        }
    };
}
fn database<T>(app: &AppHandle, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    let state = app.state::<Store>();
    let slot = state.lock().map_err(|_| BAD)?;
    f(slot.as_ref().ok_or(BAD)?)
}
fn backup(app: &AppHandle, generation: u64) -> Result<()> {
    let _guard = BACKUP.lock().map_err(|_| BAD)?;
    if !current(generation) {
        return Ok(());
    }
    let Some(plan) = database(app, archive::Plan::prepare)? else {
        return Ok(());
    };
    if let Some(job) = plan.encode()? {
        if !current(generation) {
            return Ok(());
        }
        let job = job.publish()?;
        if !current(generation) {
            return Ok(());
        }
        database(app, |db| job.register(db))?;
    }
    if !current(generation) {
        return Ok(());
    }
    for record in database(app, archive::expired)? {
        if !current(generation) {
            return Ok(());
        }
        let id = record.remove()?;
        database(app, |db| {
            db.execute("DELETE FROM local_backups WHERE id=?", [id])
                .map_err(|_| BAD)
        })?;
    }
    Ok(())
}
fn checkpoint(app: &AppHandle, generation: u64) -> Result<()> {
    if !current(generation)
        || !Native.authorized()
        || holding()
        || !automation::available()
        || access::occupied(app)
        || detection::busy()
    {
        return Ok(());
    }
    let report = detection::inspect(app.get_webview_window("main").ok_or(BAD)?)?;
    let image = recovery::project(report)?;
    if !holding() && automation::available() && !access::occupied(app) && !detection::busy() {
        database(app, |db| {
            if current(generation) && Native.authorized() {
                recovery::record(db, image)
            } else {
                Ok(false)
            }
        })?;
    }
    Ok(())
}
fn worker(
    app: AppHandle,
    rx: mpsc::Receiver<()>,
    interval: Option<Duration>,
    backups: bool,
    generation: u64,
) {
    timer(rx, interval, backups, |scan| {
        if scan {
            checkpoint(&app, generation)
        } else {
            backup(&app, generation)
        }
    })
}
fn timer(
    rx: mpsc::Receiver<()>,
    interval: Option<Duration>,
    backups: bool,
    mut run: impl FnMut(bool) -> Result<()>,
) {
    let mut scan = interval.map(|d| Instant::now() + d);
    let mut save = backups.then(|| Instant::now() + Duration::from_secs(5));
    loop {
        let deadline = scan.into_iter().chain(save).min();
        let event = match deadline {
            Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
        };
        match event {
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Ok(()) if backups => save = Some(Instant::now() + Duration::from_secs(5)),
            _ => {}
        }
        if scan.is_some_and(|t| Instant::now() >= t) {
            if let Err(e) = run(true) {
                *FAILURE.lock().unwrap() = Some(e)
            }
            scan = interval.map(|d| Instant::now() + d);
        }
        if save.is_some_and(|t| Instant::now() >= t) {
            if let Err(e) = run(false) {
                *FAILURE.lock().unwrap() = Some(e)
            }
            save = None;
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Action {
    Overview,
    Options {
        value: Options,
    },
    Folder,
    Export {
        ids: Option<Vec<Uuid>>,
    },
    Open,
    Inspect {
        token: Uuid,
        index: usize,
    },
    Import {
        token: Uuid,
        choices: Vec<Choice>,
        settings: bool,
    },
    Cancel {
        token: Uuid,
    },
    History {
        id: Uuid,
    },
    Point {
        id: Uuid,
        label: String,
    },
    Release {
        id: Uuid,
        key: Uuid,
    },
    Preview {
        id: Uuid,
        key: Uuid,
    },
    Revert {
        id: Uuid,
        key: Uuid,
        current: String,
        name: Option<String>,
    },
    Checkpoint {
        key: Uuid,
    },
    Recover {
        key: Uuid,
        selection: Vec<Uuid>,
        name: String,
    },
    Resolve {
        discard: bool,
    },
}
#[cfg(any(windows, target_os = "macos"))]
fn pick(a: &Action) -> Result<PathBuf> {
    let dialog = rfd::FileDialog::new();
    match a {
        Action::Folder => dialog.pick_folder(),
        Action::Export { .. } => dialog
            .add_filter("Workspace backup", &["wmb"])
            .set_file_name("Workspaces.wmb")
            .save_file(),
        _ => dialog.add_filter("Workspace backup", &["wmb"]).pick_file(),
    }
    .ok_or("Cancelled")
}
#[cfg(not(any(windows, target_os = "macos")))]
fn pick(_: &Action) -> Result<PathBuf> {
    Err(BAD)
}

fn overview(db: &Connection) -> Result<Value> {
    let (history,backups,latest,checkpoints):(i64,i64,Option<i64>,i64)=db.query_row(
      "SELECT (SELECT coalesce(sum(bytes),0) FROM revisions),(SELECT coalesce(sum(bytes),0) FROM local_backups),
      (SELECT max(stamp) FROM local_backups),(SELECT coalesce(sum(length(CAST(body AS BLOB))),0) FROM checkpoints)",
      [],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).map_err(|_|BAD)?;
    Ok(
        json!({"options":Options::read(db)?,"folder":store::folder(db)?,"history":history,"backups":backups,"latest":latest,"checkpoints":checkpoints,
        "session":recovery::state(db)?,"hold":holding(),"error":*FAILURE.lock().unwrap()}),
    )
}
fn resume(app: &AppHandle, db: &Connection) -> Result<()> {
    if !HOLD.swap(false, Ordering::AcqRel) {
        return Ok(());
    }
    configure(app, db)?;
    automation::reload(app, db)
}
#[tauri::command]
pub async fn protect(window: WebviewWindow, action: Action) -> Result<Value> {
    if window.label() != "main" || crate::smoke_mode() {
        return Err(BAD);
    }
    tauri::async_runtime::spawn_blocking(move || execute(window, action))
        .await
        .map_err(|_| BAD)?
}
fn execute(window: WebviewWindow, action: Action) -> Result<Value> {
    use Action::*;
    let app = window.app_handle();
    let path = if matches!(action, Folder | Export { .. } | Open) {
        Some(pick(&action)?)
    } else {
        None
    };
    if matches!(action, Folder) {
        archive::validate_folder(path.as_deref().ok_or(BAD)?)?;
    }
    // Acquire only after the native picker returns and before any database lock.
    // Two near-limit archives should never be encoded/decoded concurrently.
    let _archive_guard = if matches!(action, Export { .. } | Open | Import { .. }) {
        Some(
            BACKUP
                .try_lock()
                .map_err(|_| "Backup in progress. Try again shortly.")?,
        )
    } else {
        None
    };
    if let Export { ids } = action {
        database(app, |db| archive::Batch::collect(db, ids))?.save(&path.ok_or(BAD)?)?;
        return Ok(Value::Null);
    }
    if let Inspect { token, index } = action {
        let pending = IMPORT.lock().map_err(|_| BAD)?;
        let file = pending
            .as_ref()
            .filter(|p| p.token == token && p.at.elapsed() < Duration::from_secs(600))
            .ok_or(STALE)?;
        return Ok(json!(file.file.resources(index)?));
    }
    if matches!(action, Open) {
        IMPORT.lock().map_err(|_| BAD)?.take();
        let file = archive::open(&path.ok_or(BAD)?)?;
        let summary = database(app, |db| file.summary(db))?;
        let token = Uuid::new_v4();
        let out = json!({"token":token,"summary":summary});
        *IMPORT.lock().map_err(|_| BAD)? = Some(Pending {
            token,
            at: Instant::now(),
            file,
            summary,
        });
        return Ok(out);
    }
    let state = app.state::<Store>();
    let mut slot = state.lock().map_err(|_| BAD)?;
    let db = slot.as_mut().ok_or(BAD)?;
    if detection::busy() && matches!(action, Revert { .. } | Import { .. } | Recover { .. }) {
        return Err("Finish switching first");
    }
    match action {
        Overview => {}
        Folder => {
            let folder = path.ok_or(BAD)?;
            db.execute(
                "INSERT OR REPLACE INTO preferences VALUES('backupFolder',?)",
                [folder.to_str().ok_or(BAD)?],
            )
            .map_err(|_| BAD)?;
            configure(app, db)?;
        }
        Options { value } => {
            value.save(db)?;
            *FAILURE.lock().unwrap() = None;
            if holding()
                && (!value.recovery || value.minutes == 0 && recovery::state(db)?.active.is_none())
            {
                recovery::resolve(db, false, true)?;
                resume(app, db)?
            } else {
                configure(app, db)?
            }
        }
        History { id } => return Ok(json!(store::list(db, id)?)),
        Point { id, label } => {
            store::point(db, id, label)?;
            return Ok(json!(store::list(db, id)?));
        }
        Release { id, key } => {
            store::release(db, id, key)?;
            return Ok(json!(store::list(db, id)?));
        }
        Preview { id, key } => return Ok(json!(store::preview(db, id, key)?)),
        Revert {
            id,
            key,
            current,
            name,
        } => {
            let w = store::revert(db, id, key, current, name)?;
            access::changed(app, db, Some(&w), None);
            automation::reload(app, db)?;
            return Ok(json!(w));
        }
        Checkpoint { key } => return Ok(json!(recovery::preview(db, key)?)),
        Recover {
            key,
            selection,
            name,
        } => {
            let w = recovery::recover(db, key, selection, name, holding())?;
            access::changed(app, db, Some(&w), None);
            resume(app, db)?;
            return Ok(json!(w));
        }
        Resolve { discard } => {
            let tx = db.transaction().map_err(|_| BAD)?;
            recovery::resolve(&tx, discard, holding())?;
            tx.commit().map_err(|_| BAD)?;
            resume(app, db)?;
        }
        Cancel { token } => {
            let mut pending = IMPORT.lock().map_err(|_| BAD)?;
            if pending.as_ref().is_some_and(|p| p.token == token) {
                pending.take();
            }
            return Ok(Value::Null);
        }
        Import {
            token,
            choices,
            settings,
        } => {
            let p = take_preview(&mut *IMPORT.lock().map_err(|_| BAD)?, token)?;
            let count = p.file.import(db, &p.summary, choices, settings)?;
            automation::reload(app, db)?;
            changed();
            return Ok(json!(count));
        }
        Export { .. } | Open | Inspect { .. } => unreachable!(),
    }
    overview(db)
}

#[cfg(all(test, target_os = "linux"))]
#[test]
#[ignore = "isolated idle measurement"]
fn protection_idle() {
    fn resources() -> (u64, u64, u64) {
        fn measure(file: &str, key: &str) -> u64 {
            std::fs::read_to_string(file)
                .unwrap()
                .lines()
                .find(|l| l.starts_with(key))
                .unwrap()
                .split_whitespace()
                .nth(1)
                .unwrap()
                .parse()
                .unwrap()
        }
        let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
        let ticks = stat
            .rsplit_once(')')
            .unwrap()
            .1
            .split_whitespace()
            .skip(11)
            .take(2)
            .map(|v| v.parse::<u64>().unwrap())
            .sum();
        (
            ticks,
            measure("/proc/self/status", "VmRSS:"),
            measure("/proc/self/io", "write_bytes:"),
        )
    }
    for enabled in [false, true] {
        let (tx, rx) = mpsc::sync_channel(1);
        let start = resources();
        let thread = enabled.then(|| {
            std::thread::spawn(move || {
                timer(rx, Some(Duration::from_secs(300)), false, |_| {
                    panic!("unexpected work")
                })
            })
        });
        std::thread::sleep(Duration::from_secs(5));
        let end = resources();
        drop(tx);
        if let Some(t) = thread {
            t.join().unwrap();
        }
        println!(
            "checkpoint {enabled} CPU ticks {}, RSS KiB {} -> {}, writes {} B",
            end.0 - start.0,
            start.1,
            end.1,
            end.2 - start.2
        );
    }
}

#[test]
fn only_scoped_import_choices_are_accepted() {
    let mut payload = json!({"kind":"Import","token":Uuid::new_v4(),
        "choices":[{"decision":"Copy","edits":{"0": null,"1":"/Users/Fixture"}}],"settings":false});
    assert!(serde_json::from_value::<Action>(payload.clone()).is_ok());
    payload["choices"][0]["approve"] = true.into();
    assert!(serde_json::from_value::<Action>(payload).is_err());
}
