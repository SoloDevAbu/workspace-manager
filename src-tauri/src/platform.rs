//! A scan owns its data. Only the public report crosses IPC.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[cfg(target_os = "macos")]
pub mod events;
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
    fn screens(&self) -> Result<Vec<Display>> {
        Err("Displays unavailable")
    }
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
#[serde(deny_unknown_fields)]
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

// Prevent control and directional override characters from obscuring launch targets.
pub(crate) fn obscures_target(c: char) -> bool {
    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
}
pub fn fingerprint(value: &str) -> String {
    use sha2::{Digest, Sha256};
    hex_digest(&Sha256::digest(value.as_bytes()))
}
pub(crate) fn hex_digest(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut digest = String::with_capacity(64);
    for b in bytes {
        write!(digest, "{b:02x}").unwrap();
    }
    digest
}
#[derive(Clone, Serialize, PartialEq, Debug)]
pub struct Display {
    #[serde(skip)]
    pub hint: Option<String>,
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

#[cfg(target_os = "macos")]
pub use macos::Desktop;
#[cfg(windows)]
pub use windows::Desktop;

#[cfg(target_os = "macos")]
pub use macos::Ticket;
#[cfg(windows)]
pub use windows::Ticket;
#[cfg(not(any(windows, target_os = "macos")))]
#[derive(Clone, PartialEq)]
pub struct Ticket(pub usize);

pub struct Live {
    pub window: Window,
    #[cfg(windows)]
    handle: windows_sys::Win32::Foundation::HWND,
    #[cfg(target_os = "macos")]
    element: core_foundation::base::CFType,
}
pub fn close(a: Rect, b: Rect) -> bool {
    [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height]
        .into_iter()
        .all(|v| v.abs() <= 4.)
}
pub fn reached(w: &Window, bounds: Option<Rect>, state: &Option<State>) -> bool {
    (state.is_none() || w.state == *state)
        && (state == &Some(State::Minimized)
            || bounds.is_none_or(|b| {
                w.bounds.is_some_and(|a| {
                    close(a, b)||
            // Maximized Win32 frames include invisible resize borders.
            (state==&Some(State::Maximized) && a.overlap(b)>=b.width*b.height*0.98)
                })
            }))
}
pub const CHANGED: &str = "Window changed or closed";
pub const BLOCKED: &str = "Launch target unavailable or untrusted";
pub const UNSUPPORTED: &str = "Unsupported window state or geometry";
pub const DENIED: &str = "Allow Accessibility in System Settings, then retry";
pub const FAILED: &str = "Placement restricted or verification failed";
pub const CANCELLED: &str = "Cancelled";
pub const TIMEOUT: &str = "Timed out waiting for a window";

pub trait Operations: Sized {
    fn refresh_inventory(&self) {}
    fn ticket(&self, _live: &Live) -> Option<Ticket> {
        None
    }
    fn observe(&self, _key: &str, _live: &Live) -> Result<Window> {
        Err(CHANGED)
    }
    fn eligible(&self, _live: &Live) -> bool {
        false
    }
    fn others(&self, _stop: &dyn Fn() -> bool) -> Vec<String> {
        vec![]
    }
    fn fixture_owner(&self, _pid: u32, _path: &str) -> bool {
        false
    }
    fn start(scan: Scan) -> Result<Self>;
    fn displays(&self) -> &[Display];
    fn running(&self, key: &str) -> Result<Vec<u32>>;
    fn windows(&self, pids: &[u32]) -> Result<Vec<Live>>;
    fn launch(&self, key: &str, fixture: Option<&str>, stop: &dyn Fn() -> bool) -> Result<()>;
    fn place(
        &self,
        key: &str,
        live: &Live,
        bounds: Option<Rect>,
        state: &Option<State>,
        stop: &dyn Fn() -> bool,
    ) -> Result<()>;
}
#[cfg(not(any(windows, target_os = "macos")))]
pub struct Desktop;
#[cfg(not(any(windows, target_os = "macos")))]
impl Operations for Desktop {
    fn start(_: Scan) -> Result<Self> {
        Err(UNSUPPORTED)
    }
    fn displays(&self) -> &[Display] {
        &[]
    }
    fn running(&self, _: &str) -> Result<Vec<u32>> {
        Err(UNSUPPORTED)
    }
    fn windows(&self, _: &[u32]) -> Result<Vec<Live>> {
        Err(UNSUPPORTED)
    }
    fn launch(&self, _: &str, _: Option<&str>, _: &dyn Fn() -> bool) -> Result<()> {
        Err(UNSUPPORTED)
    }
    fn place(
        &self,
        _: &str,
        _: &Live,
        _: Option<Rect>,
        _: &Option<State>,
        _: &dyn Fn() -> bool,
    ) -> Result<()> {
        Err(UNSUPPORTED)
    }
}

pub fn is_code(path: &str) -> bool {
    #[cfg(windows)]
    return std::env::var_os("ProgramFiles").is_some_and(|root| {
        std::path::PathBuf::from(root).join(r"Microsoft VS Code\Code.exe")
            == std::path::Path::new(path)
    });
    #[cfg(not(windows))]
    {
        path == "/Applications/Visual Studio Code.app"
    }
}
#[cfg(target_os = "macos")]
pub use macos::open_resource;
#[cfg(windows)]
pub use windows::{fixed_drive, open_resource};
#[cfg(not(any(windows, target_os = "macos")))]
pub fn open_resource(
    _: &crate::resources::Resource,
    _: Option<&str>,
    _: &dyn Fn() -> bool,
) -> Result<&'static str> {
    Err(UNSUPPORTED)
}

pub fn app_key(r: &crate::resources::Resource) -> Option<String> {
    use crate::resources::Kind::*;
    if r.kind == Project || r.code {
        #[cfg(windows)]
        {
            return Some(
                std::path::PathBuf::from(std::env::var_os("ProgramFiles")?)
                    .join(r"Microsoft VS Code\Code.exe")
                    .to_str()?
                    .to_string(),
            );
        }
        #[cfg(not(windows))]
        {
            return Some("com.microsoft.VSCode".into());
        }
    }
    if r.kind != Application {
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSBundle, NSString};
        Some(
            NSBundle::bundleWithPath(&NSString::from_str(&r.target))?
                .bundleIdentifier()?
                .to_string(),
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        Some(r.target.clone())
    }
}

// Never passed to a native adapter. The fake uses stable numeric test identities.
#[cfg(test)]
pub(crate) fn synthetic(window: Window) -> Live {
    #[cfg(target_os = "macos")]
    use core_foundation::base::TCFType;
    Live {
        window,
        #[cfg(windows)]
        handle: std::ptr::null_mut(),
        #[cfg(target_os = "macos")]
        element: core_foundation::number::CFNumber::from(0i32).as_CFType(),
    }
}
#[cfg(test)]
pub(crate) fn synthetic_ticket(n: usize) -> Ticket {
    #[cfg(any(windows, target_os = "macos"))]
    {
        Ticket::synthetic(n)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    Ticket(n)
}
