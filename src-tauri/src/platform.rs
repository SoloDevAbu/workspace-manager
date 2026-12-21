//! A scan owns its data. Only the public report crosses IPC.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

pub type Result<T> = std::result::Result<T, &'static str>;
pub struct Native;
pub trait Platform {
    fn name(&self) -> &'static str;
    // AppKit metadata must be copied on the main thread before the worker runs.
    fn prepare(&self) -> Result<Scan>;
    fn detect(&self, scan: Scan) -> Result<Report>;
    fn authorized(&self) -> bool {
        true
    }
    fn request_access(&self) -> Result<()> {
        Err("Permission requests unavailable")
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
impl Platform for Native {
    fn name(&self) -> &'static str {
        std::env::consts::OS
    }
    fn prepare(&self) -> Result<Scan> {
        Err("Unsupported platform")
    }
    fn detect(&self, _: Scan) -> Result<Report> {
        Err("Unsupported platform")
    }
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Debug)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
impl Rect {
    pub fn valid(self) -> Option<Self> {
        (self.width > 0.
            && self.height > 0.
            && [self.x, self.y, self.width, self.height]
                .iter()
                .all(|v| v.is_finite()))
        .then_some(self)
    }
    pub fn from_appkit(self, primary_height: f64) -> Self {
        Self {
            y: primary_height - self.y - self.height,
            ..self
        }
    }
    pub fn overlap(self, b: Self) -> f64 {
        let width = (self.x + self.width).min(b.x + b.width) - self.x.max(b.x);
        let height = (self.y + self.height).min(b.y + b.height) - self.y.max(b.y);
        width.max(0.) * height.max(0.)
    }
}

#[derive(Clone, Serialize)]
pub struct Display {
    pub id: Option<String>,
    pub bounds: Rect,
    pub work: Option<Rect>,
    pub primary: bool,
    pub scale: Option<f64>,
}
#[derive(Clone, Deserialize, Serialize, PartialEq, Debug)]
pub enum State {
    Normal,
    Minimized,
    Maximized,
    Fullscreen,
}
#[derive(Clone, Serialize)]
pub struct Window {
    pub pid: u32,
    pub title: Option<String>,
    pub bounds: Option<Rect>,
    pub state: Option<State>,
    pub visible: Option<bool>,
    pub display: Option<usize>,
    pub dpi: Option<u32>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Debug)]
pub enum Access {
    Standard,
    Accessibility,
    Limited,
}
#[derive(Deserialize, Serialize, PartialEq, Eq, Hash, Clone, Copy)]
pub enum Issue {
    Unavailable,
    Timeout,
    Displays,
    Changed,
}

#[derive(Clone, Serialize)]
pub struct Application {
    #[serde(skip)]
    pub(crate) locator: Option<String>,
    pub name: Option<String>,
    pub identity: Option<String>,
    pub pids: Vec<u32>,
    pub windows: Vec<Window>,
}
#[derive(Clone, Serialize)]
pub struct Report {
    pub apps: Vec<Application>,
    pub displays: Vec<Display>,
    pub access: Access,
    pub issues: HashSet<Issue>,
}

#[derive(PartialEq, Eq, Hash)]
pub enum Identity {
    Executable(String),
    Bundle(String),
    Process(u32),
}

pub struct Scan {
    pub report: Report,
    groups: HashMap<Identity, usize>,
    processes: HashMap<u32, usize>,
    seen: HashSet<(u32, usize)>,
}
impl Scan {
    pub fn new(access: Access) -> Self {
        Self {
            report: Report {
                apps: vec![],
                displays: vec![],
                access,
                issues: HashSet::new(),
            },
            groups: HashMap::new(),
            processes: HashMap::new(),
            seen: HashSet::new(),
        }
    }
    pub fn issue(&mut self, value: Issue) {
        self.report.issues.insert(value);
    }
    pub fn contains(&self, pid: u32) -> bool {
        self.processes.contains_key(&pid)
    }
    pub fn register(
        &mut self,
        pid: u32,
        key: Identity,
        name: Option<String>,
        identity: Option<String>,
    ) {
        if pid == 0 || pid == std::process::id() || self.contains(pid) {
            return;
        }
        let locator = match &key {
            Identity::Executable(path) => Some(path.clone()),
            _ => None,
        };
        let index = *self.groups.entry(key).or_insert_with(|| {
            let index = self.report.apps.len();
            self.report.apps.push(Application {
                locator,
                name,
                identity,
                pids: vec![],
                windows: vec![],
            });
            index
        });
        self.processes.insert(pid, index);
        self.report.apps[index].pids.push(pid);
    }
    // Tokens are adapter-local ordinals. Titles and geometry never determine uniqueness.
    pub fn add(&mut self, token: usize, mut w: Window) {
        let Some(index) = self.processes.get(&w.pid) else {
            return;
        };
        if !self.seen.insert((w.pid, token)) {
            return;
        }
        w.title = w.title.filter(|s| !s.trim().is_empty());
        w.bounds = w.bounds.and_then(Rect::valid);
        if w.display.is_none() {
            if let Some(bounds) = w.bounds {
                w.display = self
                    .report
                    .displays
                    .iter()
                    .enumerate()
                    .map(|(i, d)| (i, bounds.overlap(d.bounds)))
                    .filter(|(_, area)| *area > 0.)
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i);
            }
        }
        self.report.apps[*index].windows.push(w);
    }
    pub fn finish(mut self) -> Report {
        if self.report.displays.is_empty() {
            self.issue(Issue::Displays)
        }
        self.report.apps.sort_by(|a, b| a.name.cmp(&b.name));
        self.report
    }
}

pub fn user_window(visible: bool, cloaked: bool, helper: bool, system: bool) -> bool {
    visible && !cloaked && !helper && !system
}
