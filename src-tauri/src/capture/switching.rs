//! Session-only ownership and compare-before-write undo. No IPC window handles.
use super::*;
use crate::platform::{reached, Display, Live, Operations, Ticket, Window, CANCELLED, CHANGED};
use restore::Outcome;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub enum Mode {
    #[default]
    Leave,
    Previous,
    Others,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub mode: Mode,
    pub keep: bool,
    pub repeat: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Policies {
    pub global: Policy,
    pub overrides: HashMap<Uuid, Policy>,
    pub exclude: String,
}
impl Policies {
    pub fn validate(&self, ids: &HashSet<Uuid>) -> Result<()> {
        if self.exclude.len() > 4096
            || self.exclude.contains(char::is_control)
            || !self.overrides.keys().all(|id| ids.contains(id))
        {
            return Err("Check switching settings");
        }
        Ok(())
    }
    pub fn policy(&self, id: Uuid) -> Policy {
        *self.overrides.get(&id).unwrap_or(&self.global)
    }
    fn protected(&self, key: &str) -> bool {
        let lower = key.to_lowercase();
        let name = lower.rsplit(['/', '\\']).next().unwrap_or_default();
        name.is_empty()
            || lower.contains("\\windows\\")
            || lower.starts_with("com.apple.system")
            || matches!(
                name,
                "explorer.exe"
                    | "applicationframehost.exe"
                    | "shellexperiencehost.exe"
                    | "com.apple.finder"
                    | "com.apple.dock"
                    | "com.apple.loginwindow"
                    | "com.apple.securityagent"
            )
            || self
                .exclude
                .split(',')
                .any(|s| s.trim().to_lowercase() == name)
    }
}
#[derive(Clone, Serialize, Default, PartialEq)]
pub struct View {
    pub active: Option<Uuid>,
    pub previous: Option<Uuid>,
    pub partial: bool,
    pub undo: bool,
}
impl View {
    pub fn forget(&mut self, id: Uuid) {
        if self.active == Some(id) {
            *self = Self::default()
        }
        if self.previous == Some(id) {
            self.previous = None
        }
    }
}
#[derive(Clone)]
struct Record {
    key: String,
    ticket: Ticket,
    before: Window,
    after: Window,
}
fn unchanged(a: &Window, b: &Window) -> bool {
    a.pid == b.pid
        && a.state == b.state
        && a.bounds == b.bounds
        && a.display == b.display
        && a.dpi == b.dpi
}
fn reversible(w: &Window) -> bool {
    w.state == Some(State::Minimized)
        || (matches!(w.state, Some(State::Normal | State::Maximized))
            && w.bounds.is_some_and(|b| b.valid().is_some()))
}
#[derive(Default)]
pub struct Trace {
    pub keys: HashSet<String>,
    records: Vec<Record>,
}
impl Trace {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &mut self,
        d: &impl Operations,
        key: &str,
        l: &Live,
        ticket: Option<Ticket>,
        b: Option<Rect>,
        state: &Option<State>,
        same: bool,
    ) -> bool {
        let Some(ticket) = ticket else { return false };
        if !reversible(&l.window) || self.records.len() >= 4096 {
            return false;
        }
        let mut after = if same {
            l.window.clone()
        } else {
            let Ok(w) = d.observe(key, l) else {
                return false;
            };
            if !reached(&w, b, state) || !reversible(&w) || d.ticket(l).as_ref() != Some(&ticket) {
                return false;
            }
            w
        };
        let mut before = l.window.clone();
        before.title = None;
        after.title = None;
        self.records.push(Record {
            key: key.into(),
            ticket,
            before,
            after,
        });
        true
    }
}
#[derive(Default)]
pub struct Session {
    pub view: View,
    pub opened: HashSet<String>,
    pub members: Trace,
    undo: Vec<Record>,
    origin: View,
    prior: Trace,
    prior_resources: HashSet<String>,
    prior_topology: Vec<Display>,
    incomplete_undo: bool,
    topology: Vec<Display>,
    pending: Option<Uuid>,
}
pub struct Context<'a, D> {
    pub desktop: &'a D,
    pub stop: &'a dyn Fn() -> bool,
    pub inventory: &'a dyn Fn() -> Result<Vec<Display>>,
    pub fixture: Option<&'a str>,
}
impl<D: Operations> Context<'_, D> {
    fn owned(&self, l: &Live) -> bool {
        self.fixture
            .is_none_or(|f| self.desktop.fixture_owner(l.window.pid, f))
    }
    fn find<'a>(&self, r: &Record, live: &'a [Live]) -> Result<&'a Live> {
        let mut matches = live.iter().filter(|l| {
            unchanged(&r.after, &l.window)
                && self.owned(l)
                && self.desktop.ticket(l).as_ref() == Some(&r.ticket)
        });
        let l = matches.next().ok_or(CHANGED)?;
        if matches.next().is_some() {
            return Err(CHANGED);
        }
        Ok(l)
    }
    fn live(&self, key: &str) -> Result<Vec<Live>> {
        let p = self.desktop.running(key)?;
        if p.is_empty() {
            return Err(CHANGED);
        }
        self.desktop.windows(&p)
    }
    fn topology(&self) -> Vec<Display> {
        self.desktop.displays().to_vec()
    }
}
// A Dock animation can change visibleFrame without changing the desktop
// coordinate system. Keep the original order and every other display field.
fn same_screens(original: &[Display], current: &[Display]) -> bool {
    original.len() == current.len()
        && original.iter().zip(current).all(|(a, b)| {
            a.id == b.id
                && a.hint == b.hint
                && a.scale == b.scale
                && a.primary == b.primary
                && a.bounds == b.bounds
        })
}
const SCREENS_CHANGED: &str = "Reconnect the original displays to undo";
const WORK_CHANGED: &str = "Original window no longer fits the work area";
fn safe_return(original: &[Display], current: &[Display], before: &Window) -> Result<()> {
    if original == current {
        return Ok(());
    }
    if !same_screens(original, current) {
        return Err(SCREENS_CHANGED);
    }
    let b = before.bounds.ok_or(WORK_CHANGED)?;
    if before.state == Some(State::Normal)
        && current.iter().any(|d| {
            d.work.is_some_and(|r| {
                b.x >= r.x
                    && b.y >= r.y
                    && b.x + b.width <= r.x + r.width
                    && b.y + b.height <= r.y + r.height
            })
        })
    {
        Ok(())
    } else {
        Err(WORK_CHANGED)
    }
}

impl Session {
    pub fn forget(&mut self, id: Uuid) {
        if self.view.active == Some(id) {
            *self = Self::default()
        }
        self.view.forget(id);
        if self.origin.active == Some(id) {
            self.prior = Trace::default();
            self.prior_resources.clear()
        }
        self.origin.forget(id)
    }
    pub fn continuing(&self, allow: Option<Uuid>) -> bool {
        allow.is_some() && allow == self.pending
    }
    pub fn shared(&self, id: Uuid, allow: Option<Uuid>) -> HashSet<String> {
        if self.continuing(allow) && self.view.active == Some(id) {
            self.prior.keys.clone()
        } else if self.view.active != Some(id) {
            self.members.keys.clone()
        } else {
            HashSet::new()
        }
    }
    fn minimize(
        members: &Trace,
        c: &Context<'_, impl Operations>,
        prefs: &Policies,
        mode: Mode,
        out: &mut Outcome,
    ) -> Vec<Record> {
        let d = c.desktop;
        let mut changes = Trace::default();
        let mut guard = monitors::Guard::default();
        let mut groups: BTreeMap<String, Vec<&Record>> = BTreeMap::new();
        for r in &members.records {
            groups.entry(r.key.clone()).or_default().push(r)
        }
        if mode == Mode::Others && c.fixture.is_none() {
            for key in d.others(c.stop) {
                groups.entry(key).or_default();
            }
        }
        let reserved: HashSet<_> = out.trace.keys.iter().map(|k| k.to_lowercase()).collect();
        for (key, previous) in groups {
            if (c.stop)() {
                out.issue("Minimize", CANCELLED);
                break;
            }
            if prefs.protected(&key) || reserved.contains(&key.to_lowercase()) {
                continue;
            }

            let result = c.live(&key);
            let live = match result {
                Ok(v) => v,
                Err(e) => {
                    if !previous.is_empty() {
                        out.issue("Minimize", e)
                    }
                    continue;
                }
            };
            // Never guess which document an untracked multi-window application owns.
            let targets: Vec<_> = if previous.is_empty() {
                if live.len() != 1 {
                    continue;
                }
                vec![Ok(&live[0])]
            } else {
                previous.into_iter().map(|r| c.find(r, &live)).collect()
            };
            for target in targets {
                if changes.records.len() >= 4096 {
                    out.issue("Minimize", "Window limit reached");
                    return changes.records;
                }
                if (c.stop)() {
                    out.issue("Minimize", CANCELLED);
                    return changes.records;
                }
                let Ok(l) = target else {
                    out.issue("Minimize", "Window changed or closed");
                    continue;
                };
                if !c.owned(l)
                    || !reversible(&l.window)
                    || l.window.state == Some(State::Minimized)
                    || !d.eligible(l)
                {
                    continue;
                }
                let Some(ticket) = d.ticket(l) else { continue };
                let state = Some(State::Minimized);
                if let Err(e) = guard.check(d.displays(), c.inventory).and_then(|_| {
                    if d.ticket(l).as_ref() != Some(&ticket) {
                        return Err(CHANGED);
                    }
                    d.place(&key, l, None, &state, c.stop)
                }) {
                    out.issue("Minimize", e)
                } else if !changes.record(d, &key, l, Some(ticket), None, &state, false) {
                    out.issue("Minimize", "Could not verify undo")
                }
            }
        }
        changes.records
    }
    #[allow(clippy::too_many_arguments)]
    pub fn finish(
        &mut self,
        id: Uuid,
        prefs: &Policies,
        context: Option<Context<'_, impl Operations>>,
        allow: Option<Uuid>,
        opened: HashSet<String>,
        opaque: bool,
        out: &mut Outcome,
    ) {
        let continuing = self.continuing(allow) && self.view.active == Some(id);
        self.pending = None;
        if !out.activated && out.restored == 0 && out.launched == 0 {
            out.session = self.view.clone();
            return;
        }
        self.pending = out.confirm;
        let mode = prefs.policy(id).mode;
        let different = self.view.active != Some(id);
        let topology = context.as_ref().map(Context::topology).unwrap_or_default();
        let mut changes = vec![];
        let continuing = continuing && topology == self.topology;
        // Repeating a verified no-op must not evict the last reversible switch.
        let unchanged_repeat = !continuing
            && !different
            && topology == self.topology
            && out.failed == 0
            && out.launched == 0
            && out.confirm.is_none()
            && self.opened == opened
            && self.members.keys == out.trace.keys
            && out
                .trace
                .records
                .iter()
                .all(|r| unchanged(&r.before, &r.after));
        if !continuing && !unchanged_repeat {
            self.origin = self.view.clone();
            self.prior = std::mem::take(&mut self.members);
            self.prior_topology = std::mem::take(&mut self.topology);
            self.prior_resources = std::mem::take(&mut self.opened);
            self.incomplete_undo = false;
            self.undo.clear();
        }
        if !unchanged_repeat
            && self.origin.active != Some(id)
            && mode != Mode::Leave
            && out.failed == 0
            && out.confirm.is_none()
        {
            if opaque {
                out.rows
                    .push("Minimization skipped · Default handler unknown".into())
            } else if let Some(c) = &context {
                if self.prior_topology.is_empty() || self.prior_topology == topology {
                    changes = Self::minimize(&self.prior, c, prefs, mode, out);
                    if !changes.is_empty() {
                        out.rows.push(format!("{} minimized", changes.len()))
                    }
                } else {
                    out.issue("Minimize", "Displays changed")
                }
            }
        }
        changes.extend(
            out.trace
                .records
                .iter()
                .filter(|r| !unchanged(&r.before, &r.after))
                .cloned(),
        );
        if different {
            self.view.previous = self.view.active
        }
        self.view.active = Some(id);
        self.view.partial = out.failed > 0 || out.confirm.is_some();
        self.topology = topology;
        // A continuation can touch a window twice. Keep its earliest
        // pre-image only if no intervening manual change was observed.
        for change in changes {
            if continuing {
                if let Some(r) = self
                    .undo
                    .iter_mut()
                    .find(|r| r.ticket == change.ticket && r.key == change.key)
                {
                    if unchanged(&r.after, &change.before) {
                        r.after = change.after
                    } else {
                        *r = change
                    }
                    continue;
                }
            }
            if self.undo.len() < 8192 {
                self.undo.push(change)
            }
        }
        self.view.undo = !self.undo.is_empty();
        self.members = std::mem::take(&mut out.trace);
        self.opened = opened;
        if !self.view.undo && self.pending.is_none() {
            self.prior = Trace::default();
            self.prior_resources.clear()
        }
        out.session = self.view.clone()
    }
    pub fn undo(&mut self, c: Context<'_, impl Operations>) -> Result<Outcome> {
        if self.undo.is_empty() {
            return Err("Nothing to undo");
        }
        if !same_screens(&self.topology, c.desktop.displays()) {
            return Err(SCREENS_CHANGED);
        }
        self.pending = None;
        let mut out = Outcome::default();
        let mut checked: Option<Instant> = None;
        let mut screens = vec![];
        let mut cached = None;
        while let Some(r) = self.undo.last() {
            if (c.stop)() {
                out.issue("Undo", CANCELLED);
                break;
            }
            let result = (|| {
                if cached
                    .as_ref()
                    .is_none_or(|(k, _): &(String, Vec<Live>)| k != &r.key)
                {
                    cached = Some((r.key.clone(), c.live(&r.key)?))
                }
                let l = c.find(r, &cached.as_ref().unwrap().1)?;
                if checked.is_none_or(|t| t.elapsed() >= Duration::from_millis(100)) {
                    screens = (c.inventory)().map_err(|_| "Display check unavailable")?;
                    checked = Some(Instant::now());
                }
                safe_return(&self.topology, &screens, &r.before)?;
                if c.desktop.ticket(l).as_ref() != Some(&r.ticket) {
                    return Err(CHANGED);
                }
                c.desktop
                    .place(&r.key, l, r.before.bounds, &r.before.state, c.stop)
            })();
            if let Err(e) = result {
                out.issue("Undo", e);
                if matches!(
                    e,
                    CANCELLED | SCREENS_CHANGED | WORK_CHANGED | "Display check unavailable"
                ) {
                    break;
                }
                self.incomplete_undo = true;
            } else {
                out.restored += 1
            }
            self.undo.pop();
        }
        if self.undo.is_empty() {
            if !self.incomplete_undo {
                self.view = std::mem::take(&mut self.origin);
                self.view.undo = false;
                self.members = std::mem::take(&mut self.prior);
                self.topology = std::mem::take(&mut self.prior_topology);
                self.opened = std::mem::take(&mut self.prior_resources)
            } else {
                *self = Self::default()
            }
        } else {
            self.view.partial = true
        }
        out.session = self.view.clone();
        out.rows
            .push("Only window changes can be undone. Opened apps and resources stay open.".into());
        Ok(out)
    }
}

// Exercise the production minimization path without a second application or
// any desktop-wide policy. The caller must be in the isolated fixture process.
#[cfg(debug_assertions)]
impl Session {
    pub fn probe(&self, c: Context<'_, impl Operations>) -> Result<()> {
        if c.fixture.is_none() || self.members.records.len() != 1 {
            return Err(CHANGED);
        }
        let mut out = Outcome::default();
        let member = &self.members.records[0];
        let lives = c.live(&member.key)?;
        let matched = c.find(member, &lives)?;
        println!(
            "SWITCH_STAGE eligible {}",
            u8::from(c.desktop.eligible(matched))
        );
        let changes = Self::minimize(
            &self.members,
            &c,
            &Policies::default(),
            Mode::Previous,
            &mut out,
        );
        if changes.len() != 1 || out.failed != 0 {
            probe_failure(&out);
            println!("SWITCH_STAGE minimize {} {}", changes.len(), out.failed);
            return Err(CHANGED);
        }
        let mut trial = Session {
            undo: changes,
            topology: c.topology(),
            ..Session::default()
        };
        println!("SWITCH_STAGE minimized");
        let result = trial.undo(c)?;
        if result.restored != 1 || result.failed != 0 {
            probe_failure(&result);
            println!("SWITCH_STAGE reverse {} {}", result.restored, result.failed);
            return Err(CHANGED);
        }
        Ok(())
    }
}

#[cfg(debug_assertions)]
fn probe_failure(out: &Outcome) {
    // Whitelist only fixed, non-identifying stage reasons.
    for reason in [
        CHANGED,
        crate::platform::FAILED,
        crate::platform::DENIED,
        "Window attribute is read-only",
        "Minimize control unavailable",
        "Window state change not confirmed",
        "Could not verify undo",
        "Displays changed. Retry to remap.",
        SCREENS_CHANGED,
        WORK_CHANGED,
        "Display check unavailable",
    ] {
        if out.rows.iter().any(|r| r.ends_with(reason)) {
            println!("SWITCH_STAGE {reason}")
        }
    }
}

#[cfg(test)]
mod tests;
