mod native;
use crate::{access, detection, Store};
use chrono::Local;
pub use native::available;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        mpsc::{self, Sender},
        Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, WebviewWindow};
use uuid::Uuid;
use workspace_manager::{
    capture::restore::Outcome,
    platform::{Display, Result},
    schedule::{self, Rule, Spec, Trigger::*},
};

#[derive(Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Action {
    List,
    Save {
        id: Option<Uuid>,
        owner: Uuid,
        spec: Spec,
    },
    Remove {
        id: Uuid,
    },
    Pause,
    Login {
        value: bool,
    },
    Test {
        id: Uuid,
    },
    Skip {
        ticket: Uuid,
    },
}
#[derive(Serialize)]
pub struct View {
    rules: Vec<Rule>,
    paused: bool,
    login: bool,
}

#[derive(Clone, Copy)]
struct Offer {
    ticket: Uuid,
    rule: Uuid,
    owner: Uuid,
    until: Instant,
}
#[derive(Default)]
struct Engine {
    generation: u64,
    started: bool,
    offer: Option<Offer>,
    recent: Option<Instant>,
    rules: Vec<Rule>,
    running: Option<Uuid>,
    review: Option<(Uuid, Offer)>,
}
static ENGINE: Mutex<Engine> = Mutex::new(Engine {
    generation: 0,
    started: false,
    offer: None,
    recent: None,
    rules: vec![],
    running: None,
    review: None,
});
static CHANNEL: Mutex<Option<Sender<i32>>> = Mutex::new(None);
const BAD: &str = "Automation unavailable";
const SKIP: &str = "Skipped · busy";
const STALE: &str = "Request expired";
const QUIET: Duration = Duration::from_secs(10);
const TTL: Duration = Duration::from_secs(90);
fn now() -> i64 {
    Local::now().timestamp()
}

#[cfg(any(windows, target_os = "macos"))]
extern "C" fn signal(code: i32) {
    if let Ok(tx) = CHANNEL.lock() {
        if let Some(tx) = tx.as_ref() {
            let _ = tx.send(code);
        }
    }
}
fn notice(app: &AppHandle) {
    access::notify(app, "rules")
}
fn dismiss(app: &AppHandle, ticket: Uuid) {
    access::pending(app, false);
    access::notify(app, &format!("clear:{ticket}"))
}

impl Engine {
    // A held start consumes startup and login just like a paused start.
    // Resolving recovery later may arm events, never replay this launch.
    fn arm(&mut self, rules: Vec<Rule>, blocked: bool) -> bool {
        let startup = !self.started;
        self.started = true;
        self.rules = rules
            .into_iter()
            .filter(|r| r.spec.enabled && !blocked)
            .collect();
        startup && !blocked
    }

    fn clear(&mut self, db: &Connection, reason: &str) -> Result<Option<Uuid>> {
        if let Some(p) = self.offer.take() {
            schedule::mark(db, p.rule, None, reason, now())?;
            return Ok(Some(p.ticket));
        }
        Ok(None)
    }
    fn busy(&self) -> bool {
        self.running.is_some()
            || self.offer.is_some()
            || self.recent.is_some_and(|at| at.elapsed() < QUIET)
    }
    fn claim(
        &mut self,
        db: &Connection,
        events: &Events,
        available: bool,
    ) -> Result<Option<(Offer, bool)>> {
        let time = Local::now();
        let mut winner = None;
        let mut busy = self.busy();
        for r in &mut self.rules {
            let due = r.plan(&time);
            if due.is_none() && !events.matches(r, db) {
                continue;
            }
            let status = if due.is_some_and(|d| d.expired) {
                "Missed"
            } else if !available {
                "Skipped · session unavailable"
            } else if busy {
                SKIP
            } else {
                "Requested"
            };
            if schedule::mark(db, r.id, due.map(|d| d.day), status, time.timestamp())?
                && status == "Requested"
            {
                let p = Offer {
                    ticket: Uuid::new_v4(),
                    rule: r.id,
                    owner: r.owner,
                    until: Instant::now() + TTL,
                };
                winner = Some((p, r.spec.automatic));
                busy = true;
            }
            if let Some(d) = due {
                r.acknowledge(d)
            }
        }
        self.offer = winner.map(|w| w.0).or(self.offer);
        Ok(winner)
    }
    fn take(&mut self, ticket: Uuid, at: Instant) -> Result<Offer> {
        let p = self
            .offer
            .filter(|p| p.ticket == ticket && p.until > at)
            .ok_or(STALE)?;
        self.offer = None;
        self.running = Some(ticket);
        Ok(p)
    }
}

#[derive(Default)]
struct Events<'a> {
    startup: bool,
    login: bool,
    wake: bool,
    change: Option<(&'a [Display], &'a [Display])>,
}
impl Events<'_> {
    fn matches(&self, r: &Rule, db: &Connection) -> bool {
        if !r.spec.enabled {
            return false;
        }
        match r.spec.trigger {
            Startup => self.startup,
            Login => self.login,
            Wake => self.wake,
            trigger => self.change.is_some_and(|(old, new)| match trigger {
                Connected => new.len() > old.len() || added(old, new),
                Disconnected => new.len() < old.len() || added(new, old),
                Layout => {
                    schedule::matches_layout(db, r.owner, new)
                        && !schedule::matches_layout(db, r.owner, old)
                }
                _ => false,
            }),
        }
    }
}
fn added(old: &[Display], new: &[Display]) -> bool {
    old.len() == new.len()
        && old.iter().all(|d| d.hint.is_some())
        && new
            .iter()
            .any(|d| d.hint.is_some() && !old.iter().any(|a| a.hint == d.hint))
}

fn deliver(app: &AppHandle, p: Offer, auto: bool) {
    if !auto {
        access::pending(app, true)
    }
    access::notify(
        app,
        &format!("offer:{}:{}:{}", p.ticket, p.owner, u8::from(auto)),
    );
}
fn listen(app: &AppHandle, enabled: bool) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(main) = handle.get_webview_window("main") {
            if !native::watch(&main, enabled) && enabled {
                access::notify(&handle, "events-failed")
            }
        }
    });
}
// Called with the store lock. All configuration changes supersede the old
// channel, including any delayed timer/message already queued on that worker.
pub fn reload(app: &AppHandle, db: &Connection) -> Result<()> {
    if crate::smoke_mode() {
        return Ok(());
    }
    let paused = schedule::paused(db)?;
    let rules = schedule::load(db)?;
    let menu = (!rules.is_empty()).then_some(paused);
    let mut engine = ENGINE.lock().map_err(|_| BAD)?;
    let cleared = engine.clear(db, "Skipped · configuration changed")?;
    engine.review = None;
    engine.generation += 1;
    let generation = engine.generation;
    let startup = engine.arm(rules, paused || crate::protection::holding());
    let display = engine.rules.iter().any(|r| r.spec.display());
    let enabled = !engine.rules.is_empty();
    drop(engine);
    if let Some(ticket) = cleared {
        dismiss(app, ticket)
    }
    access::automation_menu(app, menu);
    let mut channel = CHANNEL.lock().map_err(|_| BAD)?;
    let previous = channel.take().is_some();
    if enabled {
        let (tx, rx) = mpsc::channel();
        *channel = Some(tx);
        let handle = app.clone();
        std::thread::Builder::new()
            .name("automation".into())
            .spawn(move || {
                if worker(&handle, rx, generation, startup, display).is_err() {
                    access::notify(&handle, "events-failed")
                }
            })
            .map_err(|_| BAD)?;
    }
    drop(channel);
    if previous != enabled {
        listen(app, enabled)
    }
    Ok(())
}
fn screens(app: &AppHandle) -> Option<Vec<Display>> {
    detection::inventory(&app.get_webview_window("main")?)
        .ok()
        .filter(|d| !d.is_empty())
        .map(schedule::normalized)
}
#[derive(Default)]
struct Dock {
    baseline: Option<Vec<Display>>,
    sample: Option<Vec<Display>>,
    at: Option<Instant>,
    tries: u8,
}
impl Dock {
    fn changed(&mut self, at: Instant) {
        self.at = Some(at + Duration::from_millis(1500));
        self.tries = 0;
        self.sample = None
    }
    fn check(&mut self, at: Instant, live: Option<Vec<Display>>) -> Option<Vec<Display>> {
        if live.is_some() && self.sample == live {
            self.at = None;
            self.sample = None;
            if live != self.baseline {
                return std::mem::replace(&mut self.baseline, live);
            }
        } else {
            self.sample = live;
            self.tries += 1;
            self.at = (self.tries < 5).then_some(at + Duration::from_millis(500));
        }
        None
    }
}
fn worker(
    app: &AppHandle,
    rx: mpsc::Receiver<i32>,
    generation: u64,
    mut startup: bool,
    display: bool,
) -> Result<()> {
    let mut dock = Dock::default();
    if display {
        dock.baseline = screens(app)
    }
    let mut wake = false;
    let mut tick = true;
    let mut alarm = None;
    let mut zone = None;
    let mut last_wake = None::<Instant>;
    loop {
        let at = Instant::now();
        let old = if dock.at.is_some_and(|t| at >= t) {
            dock.check(at, screens(app))
        } else {
            None
        };
        if dock.at.is_none()
            && (tick
                || old.is_some()
                || alarm.is_some_and(|t| at >= t)
                || zone.is_some_and(|t| at >= t))
        {
            if zone.is_some_and(|t| at >= t) {
                zone = None
            }
            let events = Events {
                startup,
                login: startup
                    && std::env::args_os().any(|v| v == "--login")
                    && native::login(-1) == Ok(true),
                wake,
                change: old.as_deref().zip(dock.baseline.as_deref()),
            };
            let available = native::available() && !access::occupied(app);
            let store = app.state::<Store>();
            let guard = store.lock().map_err(|_| BAD)?;
            let db = guard.as_ref().ok_or(BAD)?;
            let mut engine = ENGINE.lock().map_err(|_| BAD)?;
            if generation != engine.generation {
                return Ok(());
            }
            let expired = if engine.offer.is_some_and(|p| p.until <= at) {
                engine.clear(db, STALE)?
            } else {
                None
            };
            let offer = engine.claim(db, &events, available)?;
            let timestamp = Local::now().timestamp_millis();
            alarm = engine.rules.iter().filter_map(|r| r.next).min().map(|t| {
                Instant::now() + Duration::from_millis((t * 1000 - timestamp).max(1) as u64)
            });
            alarm = alarm.into_iter().chain(engine.offer.map(|p| p.until)).min();
            drop(engine);
            drop(guard);
            if let Some(ticket) = expired {
                dismiss(app, ticket)
            }
            if let Some((p, auto)) = offer {
                deliver(app, p, auto)
            }
            notice(app);
            startup = false;
            wake = false;
            tick = false;
        }
        let until = dock
            .at
            .or_else(|| [alarm, zone].into_iter().flatten().min());
        let Some(code) = wait(&rx, until) else { break };
        match code {
            1 if display => dock.changed(Instant::now()),
            2 => {
                wake |= last_wake.is_none_or(|t| t.elapsed() >= QUIET);
                last_wake = Some(Instant::now());
                tick = true;
                if display {
                    dock.changed(Instant::now())
                }
            }
            // Coalesce settings bursts and allow the OS timezone cache to expire.
            3 => zone = Some(Instant::now() + Duration::from_millis(1200)),
            4 => tick = true,
            _ => {}
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn automation(window: WebviewWindow, action: Action) -> Result<View> {
    let app = window.app_handle().clone();
    crate::with_db(window, move |db| {
        let mut changed = false;
        let mut login = None;
        match action {
            Action::List => {}
            Action::Save { id, owner, spec } => {
                schedule::save(db, id, owner, &spec, now())?;
                changed = true;
            }
            Action::Remove { id } => {
                schedule::remove(db, id)?;
                changed = true;
            }
            Action::Pause => {
                schedule::pause(db, !schedule::paused(db)?, now())?;
                changed = true;
            }
            Action::Login { value } => {
                login = Some(native::login(i32::from(value))?);
            }
            Action::Skip { ticket } => {
                let mut e = ENGINE.lock().map_err(|_| BAD)?;
                if e.offer.is_some_and(|p| p.ticket == ticket) {
                    e.clear(db, "Skipped")?;
                    e.recent = Some(Instant::now());
                    drop(e);
                    dismiss(&app, ticket);
                    notice(&app)
                }
            }
            Action::Test { id } => {
                let mut e = ENGINE.lock().map_err(|_| BAD)?;
                if e.running.is_some() || e.offer.is_some() || !native::available() {
                    return Err("Automation is busy or unavailable");
                }
                let r = e
                    .rules
                    .iter()
                    .find(|r| r.id == id)
                    .ok_or("Enable this rule and resume automation first")?;
                let p = Offer {
                    ticket: Uuid::new_v4(),
                    owner: r.owner,
                    rule: id,
                    until: Instant::now() + TTL,
                };
                schedule::mark(db, id, None, "Test requested", now())?;
                e.offer = Some(p);
                drop(e);
                if let Some(tx) = CHANNEL.lock().map_err(|_| BAD)?.as_ref() {
                    let _ = tx.send(4);
                }
                deliver(&app, p, false)
            }
        }
        if changed {
            crate::protection::changed();
            reload(&app, db)?;
        }
        let mut rules = schedule::load(db)?;
        let time = Local::now();
        let paused = schedule::paused(db)?;
        if !paused {
            for r in &mut rules {
                r.plan(&time);
            }
        }
        Ok(View {
            rules,
            paused,
            login: login.unwrap_or_else(|| native::login(-1).unwrap_or(false)),
        })
    })
    .await
}
pub fn toggle(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        tauri::async_runtime::spawn(async move {
            let result = automation(main.clone(), Action::Pause).await;
            if result.is_ok() {
                notice(main.app_handle())
            } else {
                access::notify(main.app_handle(), "events-failed")
            }
        });
    }
}
pub fn shutdown(app: &AppHandle) {
    if let Ok(mut channel) = CHANNEL.lock() {
        channel.take();
    }
    if let Some(main) = app.get_webview_window("main") {
        native::watch(&main, false);
    }
}
pub fn manual(app: &AppHandle, run: Uuid) {
    let mut e = ENGINE.lock().unwrap();
    if e.running == Some(run) {
        return;
    }
    e.recent = Some(Instant::now());
    if let Some(p) = e.offer.take() {
        drop(e);
        dismiss(app, p.ticket);
        if let Some(w) = app.get_webview_window("main") {
            tauri::async_runtime::spawn(async move {
                let _ = automation_status(w, p, SKIP).await;
            });
        }
    }
}
async fn automation_status(w: WebviewWindow, p: Offer, status: &'static str) -> Result<()> {
    let app = w.app_handle().clone();
    crate::with_db(w, move |db| {
        schedule::mark(db, p.rule, None, status, now())?;
        notice(&app);
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn scheduled_restore(window: WebviewWindow, run: Uuid) -> Result<Outcome> {
    if window.label() != "main" {
        return Err(BAD);
    }
    let (p, generation) = {
        let mut e = ENGINE.lock().map_err(|_| BAD)?;
        (e.take(run, Instant::now())?, e.generation)
    };
    access::pending(window.app_handle(), false);
    let result = async {
        let key: Option<String> = crate::with_db(window.clone(), move |db| {
            if schedule::paused(db)? || ENGINE.lock().map_err(|_|BAD)?.generation!=generation {return Err(STALE)}
            db.query_row(
                "SELECT s.snapshot FROM automation a LEFT JOIN snapshots s ON a.owner=s.workspace
                 WHERE a.id=? AND a.owner=? AND json_extract(spec,'$.enabled')=1 AND
                 (s.snapshot IS NOT NULL OR EXISTS(SELECT 1 FROM resource_lists WHERE owner=a.owner))",
                [p.rule.to_string(),p.owner.to_string()],
                |r|r.get(0),
            ).map_err(|_|STALE)
        }).await?;
        if !native::available() || access::occupied(window.app_handle()) {
            return Err("Session unavailable")
        }
        let key=key.map(|s|s.parse().map_err(|_|BAD)).transpose()?;
        // No approval or mapping can be supplied by a trigger. A review
        // continues only from the ordinary user-operated Restore dialog.
        detection::restore_layout(window.clone(),key,Some(p.owner),None,None,None,run).await
    }.await;
    let status = match &result {
        Err(_) => "Failed or cancelled",
        Ok(o) => review_status(o.confirm, o.failed),
    };
    {
        let mut e = ENGINE.lock().map_err(|_| BAD)?;
        e.running = None;
        if e.generation != generation {
            return result;
        }
        e.review = result
            .as_ref()
            .ok()
            .and_then(|o| o.confirm)
            .map(|token| (token, p));
        e.recent = Some(Instant::now());
    }
    let _ = automation_status(window, p, status).await;
    result
}

fn review_status(next: Option<Uuid>, failed: usize) -> &'static str {
    if next.is_some() {
        "Needs approval"
    } else if failed > 0 {
        "Incomplete"
    } else {
        "Completed"
    }
}

impl Engine {
    fn follow_review(&mut self, token: Uuid, next: Option<Uuid>) -> Option<Offer> {
        let (_, request) = self.review.filter(|(key, _)| *key == token)?;
        self.review = next.map(|id| (id, request));
        Some(request)
    }
}

// Only scalar status data crosses this await. Outcome can own native macOS
// Accessibility references which cannot be shared between threads. Restoration
// independently consumes and validates the real approval.
pub async fn approved(window: &WebviewWindow, token: Uuid, next: Option<Uuid>, failed: usize) {
    let request = ENGINE.lock().unwrap().follow_review(token, next);
    if let Some(request) = request {
        let _ = automation_status(window.clone(), request, review_status(next, failed)).await;
    }
}

fn wait(rx: &mpsc::Receiver<i32>, until: Option<Instant>) -> Option<i32> {
    let code = if let Some(t) = until {
        match rx.recv_timeout(t.saturating_duration_since(Instant::now())) {
            Ok(c) => c,
            Err(mpsc::RecvTimeoutError::Timeout) => return Some(0),
            Err(_) => return None,
        }
    } else {
        match rx.recv() {
            Ok(c) => c,
            Err(_) => return None,
        }
    };
    Some(code)
}

// Exercised only by the existing isolated, review-only desktop fixture.
pub fn probe(main: &WebviewWindow) -> Result<()> {
    if !access::probe() {
        return Err(BAD);
    }
    let w = main.clone();
    let (tx, rx) = mpsc::channel();
    main.run_on_main_thread(move || {
        let ok = native::watch(&w, true) && native::watch(&w, false);
        let _ = tx.send(ok);
    })
    .map_err(|_| BAD)?;
    if rx.recv_timeout(Duration::from_secs(3)) != Ok(true) {
        return Err(BAD);
    }
    println!("AUTOMATION_LISTENER_OK");
    if !native::available() {
        println!("AUTOMATION_SESSION_SKIPPED");
        return Ok(());
    }
    let run = tauri::async_runtime::block_on(crate::with_db(main.clone(), |db| {
        let mut engine = ENGINE.lock().map_err(|_| BAD)?;
        engine.rules = schedule::load(db)?;
        let (p, true) = engine
            .claim(
                db,
                &Events {
                    startup: true,
                    ..Default::default()
                },
                true,
            )?
            .ok_or(BAD)?
        else {
            return Err(BAD);
        };
        Ok(p.ticket)
    }))?;
    let result = tauri::async_runtime::block_on(scheduled_restore(main.clone(), run))?;
    if !result.review || result.confirm.is_none() || result.launched != 0 {
        return Err(BAD);
    }
    println!("AUTOMATION_REVIEW_OK");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use workspace_manager::{database, platform::Rect, schedule::Trigger};
    fn fixture(triggers: &[Trigger]) -> (Connection, Engine) {
        let db = database::initialize(":memory:".as_ref()).unwrap();
        let id = Uuid::new_v4();
        db.execute(
            "INSERT INTO workspaces VALUES(?,'Desk','desk','','Code','Blue',0,1,1)",
            [id.to_string()],
        )
        .unwrap();
        for trigger in triggers {
            schedule::save(
                &db,
                None,
                id,
                &Spec {
                    trigger: *trigger,
                    time: "09:00".into(),
                    days: 31,
                    date: String::new(),
                    enabled: true,
                    automatic: false,
                    catchup: false,
                },
                0,
            )
            .unwrap()
        }
        let rules = schedule::load(&db).unwrap();
        (
            db,
            Engine {
                rules,
                ..Default::default()
            },
        )
    }
    #[test]
    fn review_continuations_are_single_use_and_keep_the_original_rule() {
        let (db, mut e) = fixture(&[Startup]);
        let events = Events {
            startup: true,
            ..Default::default()
        };
        let (offer, _) = e.claim(&db, &events, true).unwrap().unwrap();
        let first = Uuid::new_v4();
        let next = Uuid::new_v4();
        e.review = Some((first, offer));
        assert!(e.follow_review(next, None).is_none());
        assert_eq!(e.follow_review(first, Some(next)).unwrap().rule, offer.rule);
        assert!(e.follow_review(first, None).is_none());
        assert_eq!(e.follow_review(next, None).unwrap().rule, offer.rule);
        assert!(e.review.is_none());
        assert_eq!(review_status(Some(next), 1), "Needs approval");
        assert_eq!(review_status(None, 1), "Incomplete");
        assert_eq!(review_status(None, 0), "Completed");
    }

    #[test]
    fn recovery_holds_rules_and_consumes_login_and_startup() {
        let (db, mut e) = fixture(&[Startup, Login, Wake]);
        assert!(!e.arm(schedule::load(&db).unwrap(), true));
        assert!(e.rules.is_empty());
        assert!(!e.arm(schedule::load(&db).unwrap(), false));
        assert_eq!(e.rules.len(), 3);
    }

    #[test]
    fn conflict_lock_manual_priority_expiry_and_replay() {
        let (db, mut e) = fixture(&[Startup, Login, Wake]);
        let start = Events {
            startup: true,
            login: true,
            ..Default::default()
        };
        let wake = Events {
            wake: true,
            ..Default::default()
        };
        assert!(e.claim(&db, &start, false).unwrap().is_none());
        e.recent = Some(Instant::now());
        assert!(e.claim(&db, &start, true).unwrap().is_none());
        e.recent = None;
        let (offer, auto) = e.claim(&db, &start, true).unwrap().unwrap();
        assert!(!auto);
        assert_eq!(offer.rule, e.rules[0].id);
        assert_eq!(schedule::load(&db).unwrap()[1].status, SKIP);
        assert!(e.claim(&db, &wake, true).unwrap().is_none());
        assert!(e.take(Uuid::new_v4(), Instant::now()).is_err());
        assert!(e.take(offer.ticket, offer.until).is_err());
        assert!(e.take(offer.ticket, Instant::now()).is_ok());
        assert!(e.take(offer.ticket, Instant::now()).is_err());
        assert!(e.claim(&db, &wake, true).unwrap().is_none());
        e.running = None;
        let (p, _) = e.claim(&db, &wake, true).unwrap().unwrap();
        e.clear(&db, STALE).unwrap();
        assert!(e.take(p.ticket, Instant::now()).is_err());
        schedule::remove(&db, p.rule).unwrap();
        assert!(e.claim(&db, &wake, true).unwrap().is_none());
    }
    fn screen(x: f64) -> Display {
        Display {
            hint: Some(x.to_string()),
            id: None,
            primary: x == 0.,
            bounds: Rect {
                x,
                y: 0.,
                width: 100.,
                height: 100.,
            },
            work: None,
            scale: Some(1.),
        }
    }
    #[test]
    fn docking_bursts_require_a_stable_new_configuration() {
        let (db, e) = fixture(&[Connected, Disconnected, Layout]);
        let old = vec![screen(0.)];
        let live = vec![screen(-100.), screen(0.)];
        let mut dock = Dock {
            baseline: Some(old.clone()),
            ..Default::default()
        };
        let at = Instant::now();
        dock.changed(at);
        assert!(dock.check(at, Some(live.clone())).is_none());
        dock.changed(at);
        assert!(dock.check(at, None).is_none());
        assert!(dock.check(at, Some(live.clone())).is_none());
        assert_eq!(dock.check(at, Some(live.clone())), Some(old.clone()));
        let mut reversed = live.clone();
        reversed.reverse();
        reversed[0].id = Some("different".into());
        assert_eq!(schedule::normalized(reversed), live);
        let owner = e.rules[0].owner.to_string();
        db.execute("INSERT INTO snapshots VALUES(?,'fixture',0,1,1)", [owner])
            .unwrap();
        let body = serde_json::json!({"apps":[{}],"displays":live});
        db.execute(
            "INSERT INTO layouts VALUES('fixture',1,?,'{}')",
            [body.to_string()],
        )
        .unwrap();
        let connected = Events {
            change: Some((&old, &live)),
            ..Default::default()
        };
        assert!(connected.matches(&e.rules[0], &db));
        assert!(!connected.matches(&e.rules[1], &db));
        assert!(connected.matches(&e.rules[2], &db));
        let unplug = Events {
            change: Some((&live, &old)),
            ..Default::default()
        };
        assert!(unplug.matches(&e.rules[1], &db));
        assert!(!unplug.matches(&e.rules[2], &db));
    }
    #[test]
    fn timer_rearms_and_disconnect_releases_worker() {
        let (tx, rx) = mpsc::channel();
        tx.send(3).unwrap();
        assert_eq!(wait(&rx, Some(Instant::now() + TTL)), Some(3));
        assert_eq!(wait(&rx, Some(Instant::now())), Some(0));
        drop(tx);
        assert_eq!(wait(&rx, None), None)
    }
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "isolated Linux process sampling only"]
    fn scheduler_idle() {
        fn counters() -> (u64, u64) {
            let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
            let values = stat
                .rsplit_once(')')
                .unwrap()
                .1
                .split_whitespace()
                .collect::<Vec<_>>();
            let kb = std::fs::read_to_string("/proc/self/status")
                .unwrap()
                .lines()
                .find(|l| l.starts_with("VmRSS:"))
                .unwrap()
                .split_whitespace()
                .nth(1)
                .unwrap()
                .parse()
                .unwrap();
            (
                values[11].parse::<u64>().unwrap() + values[12].parse::<u64>().unwrap(),
                kb,
            )
        }
        for n in [0, 1000] {
            let (tx, rx) = mpsc::channel();
            let (ready, gate) = mpsc::channel();
            let worker = (n != 0).then(|| {
                std::thread::spawn(move || {
                    let (db, mut e) = fixture(&vec![Daily; n]);
                    let now = Local::now();
                    for r in &mut e.rules {
                        r.plan(&now);
                    }
                    drop(db);
                    ready.send(()).unwrap();
                    assert_eq!(wait(&rx, Some(Instant::now() + TTL)), None);
                    std::hint::black_box(e);
                })
            });
            if worker.is_some() {
                gate.recv().unwrap()
            }
            let (cpu, start) = counters();
            std::thread::sleep(Duration::from_secs(5));
            let (end, rss) = counters();
            println!("rules {n} cpu ticks {} rss KiB {start} -> {rss}", end - cpu);
            drop(tx);
            if let Some(h) = worker {
                h.join().unwrap()
            }
        }
    }
}
