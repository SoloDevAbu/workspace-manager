//! A restore owns one immutable snapshot and one worker-local platform session.
use super::*;
use crate::platform::{
    close, reached, Display, Live, Operations, Window, BLOCKED, CANCELLED, DENIED, TIMEOUT,
    UNSUPPORTED,
};
use std::sync::Mutex;
const INVALID_LAYOUT: &str = "Invalid or incompatible saved layout";
const AMBIGUOUS: &str = "No unique window match";
const MISSING: &str = "Running without an accessible window";
const LIMIT: usize = 4096;
type Paths = HashMap<Uuid, String>;
pub struct Snapshot {
    pub owner: Uuid,
    key: Uuid,
    pub(super) layout: Layout,
    paths: Paths,
    pub keep: HashSet<String>,
    // Transient ownership of launches submitted before snapshot placement.
    pub requested: HashSet<String>,
}

impl Snapshot {
    // A manual route is conditional on the exact preview. Reject stale
    // requests before any resource side effects, then check again at placement.
    pub fn check_mapping(&self, mapping: &monitors::Overrides, now: &[Display]) -> Result<()> {
        mapping.validate(self.key, self.layout.displays.len(), now)
    }
}
fn valid_rect(b: Rect) -> bool {
    b.valid().is_some()
        && b.width <= 100000.
        && b.height <= 100000.
        && b.x.abs() <= 1000000.
        && b.y.abs() <= 1000000.
}
pub(super) fn validate(l: &Layout, os: &str, paths: &Paths) -> Result<()> {
    let win = os == "Windows";
    if l.os != os
        || l.units != if win { "px" } else { "pt" }
        || win != (l.access == Access::Standard)
        || l.apps.is_empty()
        || l.apps.len() > LIMIT
        || l.displays.len() > 128
    {
        return Err(INVALID_LAYOUT);
    }
    let mut ids = HashSet::new();
    let mut owners = HashMap::new();
    for d in &l.displays {
        if !ids.insert(d.id)
            || d.hint
                .as_ref()
                .is_some_and(|h| h.len() != 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()))
            || !valid_rect(d.bounds)
            || d.work.is_some_and(|b| !valid_rect(b))
            || d.scale.is_some_and(|s| !(0.1..=16.).contains(&s))
        {
            return Err(INVALID_LAYOUT);
        }
    }
    let screens = ids.clone();
    let mut keys = HashSet::new();
    let mut count = 0;
    for a in &l.apps {
        count += a.windows.len();
        if count > LIMIT
            || !ids.insert(a.id)
            || a.name
                .iter()
                .chain(a.identity.iter())
                .any(|v| v.len() > 1024 || v.chars().any(char::is_control))
        {
            return Err(INVALID_LAYOUT);
        }
        match a.kind {
            Kind::Executable if win => {
                let key = paths.get(&a.id).ok_or(INVALID_LAYOUT)?;
                if !windows_key(key, a.identity.as_deref()) || !keys.insert(key) {
                    return Err(INVALID_LAYOUT);
                }
            }
            Kind::Bundle if !win => {
                let key = a.identity.as_ref().ok_or(INVALID_LAYOUT)?;
                if !key.contains('.')
                    || key.split('.').any(|s| {
                        s.is_empty() || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    })
                    || !keys.insert(key)
                {
                    return Err(INVALID_LAYOUT);
                }
            }
            Kind::Unavailable | Kind::Ambiguous => {}
            _ => return Err(INVALID_LAYOUT),
        }
        for w in &a.windows {
            if !ids.insert(w.id)
                || *owners.entry(w.instance).or_insert(a.id) != a.id
                || w.display.is_some_and(|d| !screens.contains(&d))
                || w.bounds.is_some_and(|b| !valid_rect(b))
            {
                return Err(INVALID_LAYOUT);
            }
        }
    }
    if ids.iter().any(Uuid::is_nil)
        || owners.keys().any(|k| k.is_nil() || ids.contains(k))
        || paths.len()
            != l.apps
                .iter()
                .filter(|a| matches!(a.kind, Kind::Executable))
                .count()
    {
        return Err(INVALID_LAYOUT);
    }
    Ok(())
}
fn windows_key(path: &str, file: Option<&str>) -> bool {
    let bytes = path.as_bytes();
    if !(7..=32767).contains(&bytes.len())
        || !bytes[0].is_ascii_alphabetic()
        || &bytes[1..3] != b":\\"
    {
        return false;
    }
    let tail = &path[3..];
    !tail
        .chars()
        .any(|c| crate::platform::obscures_target(c) || "/:\"<>|?*".contains(c))
        && tail
            .split('\\')
            .all(|s| !s.is_empty() && !s.ends_with([' ', '.']))
        && tail.rsplit('\\').next() == file
        && tail.to_ascii_lowercase().ends_with(".exe")
}
pub fn read(db: &Connection, key: Uuid) -> Result<Snapshot> {
    read_for(db, key, Native.name()).map(|(snapshot, _)| snapshot)
}
pub(super) fn read_for(db: &Connection, key: Uuid, os: &str) -> Result<(Snapshot, String)> {
    // The editor preserves this exact private JSON within its transaction.
    // Ordinary restores discard the raw string immediately after validation.
    let (body, private, apps, windows, owner): (String, String, usize, usize, String) = db
        .query_row(
            "SELECT body, locators, apps, windows, workspace
             FROM layouts JOIN snapshots USING(snapshot)
             WHERE snapshot=? AND version=1
             AND length(CAST(body AS BLOB))<=16777216
             AND length(CAST(locators AS BLOB))<=4194304",
            [key.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .map_err(|_| INVALID_LAYOUT)?;
    let layout: Layout = serde_json::from_str(&body).map_err(|_| INVALID_LAYOUT)?;
    let paths = serde_json::from_str(&private).map_err(|_| INVALID_LAYOUT)?;
    validate(&layout, os, &paths)?;
    if apps != layout.apps.len()
        || windows != layout.apps.iter().map(|a| a.windows.len()).sum::<usize>()
    {
        return Err(INVALID_LAYOUT);
    }
    Ok((
        Snapshot {
            owner: Uuid::parse_str(&owner).map_err(|_| INVALID_LAYOUT)?,
            key,
            layout,
            paths,
            requested: HashSet::new(),
            keep: HashSet::new(),
        },
        private,
    ))
}

#[derive(Default, Clone)]
struct Best {
    score: u8,
    index: Option<usize>,
}
impl Best {
    fn consider(&mut self, score: u8, index: usize) {
        if score > self.score {
            self.score = score;
            self.index = Some(index)
        } else if score == self.score {
            self.index = None
        }
    }
}
// Require reciprocal unique choices. Exact placements anchor process groups.
// Neither enumeration order nor the numeric PID is a tie breaker.
fn matches(saved: &[Placement], live: &[&Window]) -> Vec<Option<usize>> {
    if saved.len() >= 16 && !live.is_empty() {
        // Identical evidence ties every row on the first pass. No instance
        // anchor can arise, even when these windows span multiple processes.
        if live.len() > 1
            && live
                .iter()
                .all(|w| w.bounds == live[0].bounds && w.state == live[0].state)
        {
            return vec![None; saved.len()];
        }
        if let Some(plan) = unique_geometry(saved, live) {
            return plan;
        }
    }
    ranked(saved, live)
}

// A complete bijection of unique close rectangles always beats every
// non-close edge, regardless of state. Fall back on any doubt, including
// crowded columns, to bound the index overhead on dense layouts.
fn unique_geometry(saved: &[Placement], live: &[&Window]) -> Option<Vec<Option<usize>>> {
    if saved.len() != live.len() {
        return None;
    }
    let mut sorted = live
        .iter()
        .enumerate()
        .map(|(j, w)| Some((w.bounds?, j)))
        .collect::<Option<Vec<_>>>()?;
    sorted.sort_unstable_by(|a, b| a.0.x.total_cmp(&b.0.x));
    let mut plan = Vec::with_capacity(saved.len());
    let mut used = vec![false; live.len()];
    let mut groups = HashMap::new();
    let mut reverse = HashMap::new();
    for s in saved {
        let b = s.bounds?;
        let lo = sorted.partition_point(|(r, _)| b.x - r.x > 4.);
        let hi = sorted.partition_point(|(r, _)| r.x - b.x <= 4.);
        if hi - lo > 32 {
            return None;
        }
        let mut nearby = sorted[lo..hi].iter().filter(|(r, _)| close(*r, b));
        let j = nearby.next()?.1;
        let pid = live[j].pid;
        if nearby.next().is_some()
            || used[j]
            || *groups.entry(s.instance).or_insert(pid) != pid
            || *reverse.entry(pid).or_insert(s.instance) != s.instance
        {
            return None;
        }
        used[j] = true;
        plan.push(Some(j))
    }
    Some(plan)
}

fn ranked(saved: &[Placement], live: &[&Window]) -> Vec<Option<usize>> {
    let mut result = vec![None; saved.len()];
    let mut used = vec![false; live.len()];
    let mut groups = HashMap::new();
    let mut reverse = HashMap::new();
    for _ in 0..2 {
        let mut left = vec![Best::default(); saved.len()];
        let mut right = vec![Best::default(); live.len()];
        for (i, s) in saved.iter().enumerate() {
            if result[i].is_some() {
                continue;
            }
            for (j, w) in live.iter().enumerate() {
                if used[j]
                    || groups.get(&s.instance).is_some_and(|p| *p != w.pid)
                    || reverse.get(&w.pid).is_some_and(|k| *k != s.instance)
                {
                    continue;
                }
                let pair = s.bounds.zip(w.bounds);
                let exact = pair.is_some_and(|(a, b)| close(a, b));
                if saved.len() != live.len() && !exact {
                    continue;
                }
                let size = pair.is_some_and(|(a, b)| {
                    (a.width - b.width).abs() <= 4. && (a.height - b.height).abs() <= 4.
                });
                let same = s.state.is_some() && s.state == w.state;
                let score = 1 + 8 * exact as u8 + 4 * size as u8 + 2 * same as u8;
                left[i].consider(score, j);
                right[j].consider(score, i);
            }
        }
        let mut candidates: Vec<_> = left
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                b.index
                    .filter(|&j| right[j].index == Some(i))
                    .map(|j| (i, j))
            })
            .collect();
        // Conflicting instance evidence cannot be resolved by row order.
        let mut links = HashSet::new();
        for &(i, j) in &candidates {
            links.insert((saved[i].instance, live[j].pid));
        }
        candidates.retain(|&(i, j)| {
            !links
                .iter()
                .any(|&(k, p)| k == saved[i].instance && p != live[j].pid)
                && !links
                    .iter()
                    .any(|&(k, p)| p == live[j].pid && k != saved[i].instance)
        });
        if candidates.is_empty() {
            break;
        }
        for (i, j) in candidates {
            result[i] = Some(j);
            used[j] = true;
            groups.insert(saved[i].instance, live[j].pid);
            reverse.insert(live[j].pid, saved[i].instance);
        }
    }
    result
}

#[derive(Serialize, Default)]
pub struct Outcome {
    #[serde(skip)]
    pub trace: switching::Trace,
    pub session: switching::View,
    #[serde(skip)]
    pub activated: bool,
    #[serde(skip)]
    pub placement: Duration,
    pub rows: Vec<String>,
    pub failed: usize,
    pub restored: usize,
    pub launched: usize,
    pub confirm: Option<Uuid>,
    pub review: bool,
}
impl Outcome {
    pub fn issue(&mut self, name: &str, reason: &str) {
        self.failed += 1;
        self.rows.push(format!("{name} · {reason}"))
    }
}
struct Approval {
    token: Uuid,
    key: Uuid,
    created: Instant,
    targets: HashSet<String>,
}
static APPROVAL: Mutex<Option<Approval>> = Mutex::new(None);

pub fn discard_approval() -> Result<()> {
    *APPROVAL.lock().map_err(|_| BLOCKED)? = None;
    Ok(())
}

pub fn execute(
    snapshot: Snapshot,
    desktop: &impl Operations,
    allow: Option<Uuid>,
    fixture: Option<&str>,
    stop: &dyn Fn() -> bool,
    mapping: Option<monitors::Overrides>,
    inventory: &dyn Fn() -> Result<Vec<Display>>,
) -> Result<Outcome> {
    let prior = APPROVAL.lock().map_err(|_| BLOCKED)?.take().filter(|a| {
        Some(a.token) == allow
            && a.key == snapshot.key
            && a.created.elapsed() < Duration::from_secs(120)
    });
    let mut out = Outcome::default();
    let screens = monitors::Plan::new(&snapshot.layout, snapshot.key, desktop.displays(), mapping)?;
    let mut guard = monitors::Guard::default();
    if screens.adjusted() {
        out.rows.push(
            "Adjusted to current work areas. Shared displays tile normal windows by source screen."
                .into(),
        )
    }
    let mut pending = HashSet::new();

    for a in &snapshot.layout.apps {
        if stop() {
            out.issue("Restore", CANCELLED);
            break;
        }
        let name = a.identity.as_deref().unwrap_or("Unknown app");
        let key = match a.kind {
            Kind::Executable => &snapshot.paths[&a.id],
            Kind::Bundle => name,
            _ => {
                out.issue("Unknown app", "Identity ambiguous or unavailable");
                continue;
            }
        };
        if let Some(test) = fixture {
            if snapshot.layout.apps.len() != 1
                || if snapshot.layout.os == "Windows" {
                    key != test
                } else {
                    key != "org.example.detectionfixture"
                }
            {
                return Err(BLOCKED);
            }
        }
        out.trace.keys.insert(key.to_string());
        let allowed = prior.as_ref().is_some_and(|p| p.targets.contains(key));
        let pids = match desktop.running(key) {
            Ok(v) => v,
            Err(e) => {
                out.issue(name, e);
                continue;
            }
        };
        let missing = pids.is_empty();
        if !missing && snapshot.keep.contains(key) {
            out.activated = true;
            out.rows.push(format!("{name} · Shared app kept in place"));
            continue;
        }
        let requested = snapshot.requested.contains(key);
        if missing && !allowed && !requested {
            pending.insert(key.to_string());
            out.issue(name, "Launch requires approval");
            continue;
        }
        let live = if requested && (missing || !a.windows.is_empty()) {
            // An asynchronous resource open already owns this launch. Never
            // start a second instance while its windows are appearing.
            let current = if missing {
                Vec::new()
            } else {
                match desktop.windows(&pids) {
                    Ok(w) => w,
                    Err(DENIED) => {
                        out.issue(name, DENIED);
                        continue;
                    }
                    Err(_) => vec![],
                }
            };
            if current.is_empty() {
                desktop.refresh_inventory();
                wait_for(
                    desktop,
                    key,
                    a.windows.is_empty(),
                    stop,
                    Duration::from_secs(5),
                )
            } else {
                Ok(current)
            }
        } else if missing {
            if stop() {
                out.issue(name, CANCELLED);
                break;
            }
            desktop.launch(key, fixture, stop).and_then(|_| {
                wait_for(
                    desktop,
                    key,
                    a.windows.is_empty(),
                    stop,
                    Duration::from_secs(5),
                )
            })
        } else {
            desktop.windows(&pids)
        };
        let live = match live {
            Ok(v) => v,
            Err(e) => {
                out.issue(name, e);
                continue;
            }
        };
        if missing && !requested {
            out.launched += 1;
            out.rows.push(format!("{name} · Launched"))
        }
        if a.windows.is_empty() {
            if !missing {
                out.activated = true;
                out.rows.push(format!("{name} · Already running"))
            }
            continue;
        }
        if fixture.is_some_and(|path| {
            live.iter()
                .any(|l| !desktop.fixture_owner(l.window.pid, path))
        }) {
            return Err(BLOCKED);
        }
        let windows: Vec<_> = live.iter().map(|l| &l.window).collect();
        let targets: Vec<_> = a.windows.iter().map(|w| screens.target(w)).collect();
        let mut adapted = std::borrow::Cow::Borrowed(a.windows.as_slice());
        for (i, t) in targets.iter().enumerate() {
            if let Ok(Some(b)) = t {
                if Some(*b) != a.windows[i].bounds {
                    adapted.to_mut()[i].bounds = Some(*b)
                }
            }
        }
        let plan = matches(&adapted, &windows);
        for (i, w) in a.windows.iter().enumerate() {
            if stop() {
                out.issue(name, CANCELLED);
                break;
            }
            let label = format!("{name} #{}", i + 1);
            let Some(j) = plan[i] else {
                out.issue(&label, if live.is_empty() { MISSING } else { AMBIGUOUS });
                continue;
            };
            let actual = &live[j];

            let result = targets[i].and_then(|b| {
                if actual.window.state == Some(State::Fullscreen) {
                    return Err(UNSUPPORTED);
                }
                let same = reached(&actual.window, b, &w.state);
                let start = Instant::now();
                if !same {
                    guard.check(desktop.displays(), inventory)?;
                    if stop() {
                        return Err(CANCELLED);
                    }
                }
                let ticket = desktop.ticket(actual);
                let placed = desktop.place(key, actual, b, &w.state, stop);
                out.placement += start.elapsed();
                placed?;
                if !out
                    .trace
                    .record(desktop, key, actual, ticket, b, &w.state, same)
                    && !same
                {
                    out.rows.push(format!("{label} · Undo unavailable"));
                }
                Ok(if same { "Already in place" } else { "Restored" })
            });
            match result {
                Ok(message) => {
                    out.restored += 1;
                    out.rows.push(format!("{label} · {message}"))
                }
                Err(e) => out.issue(&label, e),
            }
        }
    }
    if !pending.is_empty() && !stop() {
        let token = Uuid::new_v4();
        out.confirm = Some(token);
        *APPROVAL.lock().map_err(|_| BLOCKED)? = Some(Approval {
            token,
            key: snapshot.key,
            created: Instant::now(),
            targets: pending,
        });
    }
    Ok(out)
}
fn wait_for(
    desktop: &impl Operations,
    key: &str,
    app_only: bool,
    stop: &dyn Fn() -> bool,
    timeout: Duration,
) -> Result<Vec<Live>> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if stop() {
            return Err(CANCELLED);
        }
        std::thread::sleep(Duration::from_millis(150).min(timeout.saturating_sub(start.elapsed())));
        if stop() {
            return Err(CANCELLED);
        }
        if start.elapsed() >= timeout {
            break;
        }
        let pids = match desktop.running(key) {
            Ok(pids) => pids,
            Err(DENIED) => return Err(DENIED),
            Err(_) => continue,
        };
        if stop() {
            return Err(CANCELLED);
        }
        if pids.is_empty() {
            continue;
        }
        if app_only {
            return Ok(vec![]);
        }
        match desktop.windows(&pids) {
            Ok(w) if !w.is_empty() => return Ok(w),
            Err(DENIED) => return Err(DENIED),
            _ => {}
        }
    }
    Err(TIMEOUT)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rect(x: f64) -> Rect {
        Rect {
            x,
            y: 0.,
            width: 300.,
            height: 200.,
        }
    }
    fn data(n: usize) -> (Vec<Placement>, Vec<Window>) {
        let group = Uuid::new_v4();
        let mut saved = vec![];
        let mut live = vec![];
        for i in 0..n {
            let bounds = Some(rect(i as f64 * 8. - 800.));
            saved.push(Placement {
                id: Uuid::new_v4(),
                instance: group,
                display: None,
                bounds,
                state: Some(State::Normal),
                dpi: None,
                visible: None,
            });
            live.push(Window {
                pid: 55,
                title: None,
                bounds,
                state: Some(State::Normal),
                visible: None,
                display: None,
                dpi: None,
            })
        }
        (saved, live)
    }
    #[test]
    fn reciprocal_groups_and_surplus() {
        let (mut s, mut l) = data(3);
        l.reverse();
        let plan = |s: &[Placement], l: &[Window]| matches(s, &l.iter().collect::<Vec<_>>());
        assert_eq!(plan(&s, &l), [Some(2), Some(1), Some(0)]);
        l[0].pid = 66;
        assert_eq!(plan(&s, &l), [None, None, None]);
        s[2].instance = Uuid::new_v4();
        assert_eq!(plan(&s, &l), [Some(2), Some(1), Some(0)]);
        l[1].bounds = l[2].bounds;
        assert_eq!(plan(&s, &l), [None, None, Some(0)]);
        assert_eq!(plan(&s[..1], &l), [None]);
        assert_eq!(plan(&s[..1], &l[..1]), [Some(0)]);
        assert_eq!(plan(&s, &[]), [None, None, None]);
    }
    #[test]
    fn geometry_states_and_disconnection() {
        let (mut s, l) = data(1);
        let w = &mut s[0];
        let left = Screen {
            hint: None,
            id: Uuid::new_v4(),
            bounds: Rect {
                x: -1000.,
                width: 1000.,
                ..rect(0.)
            },
            work: None,
            primary: false,
            scale: Some(2.),
        };
        w.display = Some(left.id);
        let mut displays = vec![
            Display {
                hint: None,
                id: None,
                bounds: rect(0.),
                work: Some(rect(0.)),
                primary: true,
                scale: Some(1.),
            },
            Display {
                hint: None,
                id: None,
                bounds: left.bounds,
                work: None,
                primary: false,
                scale: Some(2.),
            },
        ];
        let mut screens = snapshot().layout;
        screens.displays.push(left);
        let target = |w: &Placement, l: &Layout, d: &[Display]| {
            monitors::Plan::new(l, Uuid::nil(), d, None)?.target(w)
        };
        assert_eq!(target(w, &screens, &displays).unwrap(), w.bounds);
        displays.pop();
        assert_eq!(target(w, &screens, &displays).unwrap(), Some(rect(0.)));
        assert!(reached(&l[0], w.bounds, &w.state));
        w.state = Some(State::Maximized);
        assert_eq!(target(w, &screens, &displays).unwrap(), displays[0].work);
        w.state = Some(State::Fullscreen);
        assert_eq!(target(w, &screens, &displays), Err(UNSUPPORTED));
        w.state = Some(State::Minimized);
        w.bounds = None;
        assert_eq!(target(w, &screens, &[]), Ok(None));
    }
    #[test]
    fn untrusted_input() {
        assert!(windows_key(
            r"C:\Program Files\Example\Editor.exe",
            Some("Editor.exe")
        ));
        for p in [
            r"\\host\Editor.exe",
            r"C:\..\Editor.exe",
            "C:\\Tools\u{202e}\\Editor.exe",
            r"C:\x:Editor.exe",
            r"C:\evil.cmd",
            r"C:\Editor.exe /q",
            r"C:\x\Other.exe",
        ] {
            assert!(!windows_key(p, Some("Editor.exe")))
        }
        let mut snap = snapshot();
        assert!(validate(&snap.layout, "macOS", &snap.paths).is_ok());
        assert!(validate(&snap.layout, "Windows", &snap.paths).is_err());
        snap.layout.apps[0].identity = Some("../evil".into());
        assert!(validate(&snap.layout, "macOS", &snap.paths).is_err());
        snap.layout.apps[0].identity = Some("org.test".into());
        snap.layout.apps[0].windows = data(1).0;
        snap.layout.apps[0].windows[0].bounds = Some(rect(f64::NAN));
        assert!(validate(&snap.layout, "macOS", &snap.paths).is_err());
    }
    fn snapshot() -> Snapshot {
        Snapshot {
            owner: Uuid::nil(),
            key: Uuid::new_v4(),
            paths: Paths::new(),
            requested: HashSet::new(),
            keep: HashSet::new(),
            layout: Layout {
                os: "macOS".into(),
                units: "pt".into(),
                access: Access::Accessibility,
                issues: HashSet::new(),
                displays: vec![],
                apps: ["org.existing", "org.missing", "org.denied"]
                    .map(|id| App {
                        id: Uuid::new_v4(),
                        identity: Some(id.into()),
                        name: None,
                        kind: Kind::Bundle,
                        windows: vec![],
                    })
                    .into(),
            },
        }
    }
    struct Fake;
    impl Operations for Fake {
        fn start(_: crate::platform::Scan) -> Result<Self> {
            Ok(Self)
        }
        fn displays(&self) -> &[Display] {
            &[]
        }
        fn running(&self, key: &str) -> Result<Vec<u32>> {
            match key {
                "org.existing" => Ok(vec![42]),
                "org.revoked" => Ok(vec![43]),
                "org.denied" => Err(crate::platform::DENIED),
                _ => Ok(vec![]),
            }
        }
        fn windows(&self, pids: &[u32]) -> Result<Vec<Live>> {
            if pids == [43] {
                return Err(DENIED);
            }
            Ok(vec![])
        }
        fn launch(&self, key: &str, _: Option<&str>, _: &dyn Fn() -> bool) -> Result<()> {
            assert_eq!(key, "org.missing");
            Err(BLOCKED)
        }
        fn place(
            &self,
            _: &str,
            _: &Live,
            _: Option<Rect>,
            _: &Option<State>,
            _: &dyn Fn() -> bool,
        ) -> Result<()> {
            panic!("unrelated window")
        }
    }
    fn requested_resources_respect_revocation_and_cancellation() {
        let mut shared = snapshot();
        shared.layout.apps.truncate(1);
        shared.layout.apps[0].windows = data(2).0;
        shared.keep.insert("org.existing".into());
        let out = execute(shared, &Fake, None, None, &|| false, None, &|| Ok(vec![])).unwrap();
        assert!(out.activated);
        assert_eq!((out.failed, out.restored, out.launched), (0, 0, 0));
        assert!(matches!(
            wait_for(
                &Fake,
                "org.revoked",
                false,
                &|| false,
                Duration::from_secs(2)
            ),
            Err(DENIED)
        ));
        // A requested resource owns its pending launch. A missing app must
        // neither dispatch twice nor prompt for a second approval.
        let mut requested = snapshot();
        requested.layout.apps[0].identity = Some("org.revoked".into());
        requested.layout.apps[0].windows = data(1).0;
        requested.requested.insert("org.revoked".into());
        requested.requested.insert("org.missing".into());
        let calls = std::cell::Cell::new(0);
        let partial = execute(
            requested,
            &Fake,
            None,
            None,
            &|| {
                calls.set(calls.get() + 1);
                calls.get() > 2
            },
            None,
            &|| Ok(vec![]),
        )
        .unwrap();
        assert!(partial.confirm.is_none());
        assert_eq!(partial.launched, 0);
        assert!(partial.rows[0].contains(DENIED));
        assert!(partial.rows[1].contains(CANCELLED));
    }
    #[test]
    fn permissions_retry_and_cancellation() {
        requested_resources_respect_revocation_and_cancellation();
        let old = execute(snapshot(), &Fake, None, None, &|| false, None, &|| {
            Ok(vec![])
        })
        .unwrap();
        let stale = execute(
            snapshot(),
            &Fake,
            old.confirm,
            None,
            &|| false,
            None,
            &|| Ok(vec![]),
        )
        .unwrap();
        assert!(stale.confirm.is_some());
        assert!(!stale.rows.iter().any(|r| r.contains(BLOCKED)));
        let s = snapshot();
        let k = s.key;
        let out = execute(s, &Fake, None, None, &|| false, None, &|| Ok(vec![])).unwrap();
        assert_eq!(out.failed, 2);
        assert!(out.confirm.is_some());
        let mut again = snapshot();
        again.key = k;
        let next = execute(again, &Fake, out.confirm, None, &|| false, None, &|| {
            Ok(vec![])
        })
        .unwrap();
        assert!(next.confirm.is_none() && next.rows.iter().any(|r| r.contains(BLOCKED)));
        assert!(matches!(
            wait_for(&Fake, "org.missing", false, &|| false, Duration::ZERO),
            Err(TIMEOUT)
        ));
        assert!(matches!(
            wait_for(
                &Fake,
                "org.denied",
                false,
                &|| false,
                Duration::from_secs(2)
            ),
            Err(crate::platform::DENIED)
        ));
        let stopped = execute(snapshot(), &Fake, None, None, &|| true, None, &|| {
            Ok(vec![])
        })
        .unwrap();
        assert_eq!(stopped.rows.len(), 1);
        assert!(matches!(
            wait_for(
                &Fake,
                "org.missing",
                false,
                &|| true,
                Duration::from_secs(1)
            ),
            Err(CANCELLED)
        ));
    }
    #[test]
    fn planning_scale() {
        for n in [10, 50, 100, 500] {
            let (s, l) = data(n);
            let refs: Vec<_> = l.iter().rev().collect();
            let mut times = vec![];
            for _ in 0..5 {
                let start = Instant::now();
                let plan = matches(&s, &refs);
                times.push(start.elapsed());
                assert!(plan.iter().enumerate().all(|(i, j)| *j == Some(n - 1 - i)));
            }
            times.sort();
            println!("{n} windows {:?}", times[2])
        }
    }

    #[test]
    fn compare_planners() {
        for case in ["ten per app", "distinct", "tied", "shifted"] {
            let (mut saved, mut live) = data(500);
            if case == "tied" {
                for w in &mut live {
                    w.bounds = None
                }
            }
            if case == "shifted" {
                for w in &mut live {
                    w.bounds.as_mut().unwrap().x += 20000.
                }
            }
            let size = if case == "ten per app" { 10 } else { 500 };
            let refs: Vec<_> = live.iter().rev().collect();
            let measure = |f: fn(&[Placement], &[&Window]) -> Vec<Option<usize>>| {
                let mut times = vec![];
                let mut plans = vec![];
                for _ in 0..5 {
                    let start = Instant::now();
                    plans = saved
                        .chunks(size)
                        .zip(refs.rchunks(size))
                        .map(|(a, b)| f(a, b))
                        .collect::<Vec<_>>();
                    times.push(start.elapsed());
                }
                times.sort();
                (plans, times[2])
            };
            let (before, t) = measure(ranked);
            let (after, u) = measure(matches);
            assert_eq!(before, after);
            println!("{case}: reference {t:?}, current {u:?}");
            saved[0].instance = Uuid::new_v4();
            assert_eq!(
                matches(&saved[..32], &refs[..32]),
                ranked(&saved[..32], &refs[..32])
            );
        }
    }
    #[test]
    fn fast_path_preserves_ambiguity_and_instances() {
        let (mut s, mut l) = data(40);
        for i in 0..40 {
            l.rotate_left(3);
            l[i].pid += 1;
            if i % 3 == 0 {
                s[i].bounds = None
            }
            if i % 5 == 0 {
                l[i].bounds = l[0].bounds
            }
            let refs: Vec<_> = l.iter().collect();
            assert_eq!(matches(&s, &refs), ranked(&s, &refs));
        }
    }
}
