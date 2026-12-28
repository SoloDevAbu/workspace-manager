//! Ordered local configuration. Only fixed policies can reach native dispatch.
use crate::{
    capture::restore::Outcome,
    platform::{self, CANCELLED},
    workspace::{Result, Workspace},
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    path::Path,
    time::{Duration, Instant},
};
use uuid::Uuid;
const INVALID: &str = "Check the resource type, target and options";
const STORAGE: &str = "Resource storage unavailable";
pub const MISSING: &str = "Missing or inaccessible. Choose a new location.";
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Application,
    File,
    Folder,
    Website,
    Project,
    Terminal,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub kind: Kind,
    pub target: String,
    pub name: String,
    pub enabled: bool,
    pub delay: u16,
    pub skip: bool,
    pub code: bool,
    pub new_window: bool,
    pub directory: String,
}
fn clean(s: &str) -> bool {
    s.len() <= 4096
        && s.trim() == s
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
fn local(s: &str, windows: bool) -> bool {
    if !clean(s) || s.starts_with("//") || s.split(['/', '\\']).any(|p| matches!(p, "." | "..")) {
        return false;
    }
    if !windows {
        return s.starts_with('/');
    }
    let b = s.as_bytes();
    b.first().is_some_and(u8::is_ascii_alphabetic)
        && b.get(1..3) == Some(b":\\")
        && !s[3..].contains([':', '/', '"', '*', '?', '<', '>', '|'])
        && !s.split('\\').any(|p| p.ends_with([' ', '.']))
}
impl Resource {
    fn validate(&self) -> Result<()> {
        self.validate_for(cfg!(windows))
    }
    pub(crate) fn validate_for(&self, windows: bool) -> Result<()> {
        use Kind::*;
        let t = &self.target;
        if !clean(&self.name)
            || self.name.chars().count() > 80
            || self.delay > 30
            || !clean(t)
            || t.is_empty()
            || self.code && self.kind != File
            || self.new_window && !matches!(self.kind, Project | Application)
            || !self.directory.is_empty()
                && (self.kind != Application || !local(&self.directory, windows))
        {
            return Err(INVALID);
        }
        if self.kind == Website {
            let u = url::Url::parse(t).map_err(|_| INVALID)?;
            if !matches!(u.scheme(), "https" | "http")
                || !u.has_host()
                || t.split_once("://")
                    .is_none_or(|(_, rest)| rest.starts_with('/'))
                || !u.username().is_empty()
                || u.password().is_some()
                || !t.starts_with(&format!("{}://", u.scheme()))
                || t.contains(['\\', '"', ' ', '<', '>'])
            {
                return Err("Use an HTTP or HTTPS address without credentials");
            }
        } else {
            if !local(t, windows) {
                return Err("Choose an absolute local path");
            }
            let ext = Path::new(t)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            match self.kind {
                File if !matches!(ext.as_str(), "txt" | "md" | "json" | "log" | "csv") => {
                    return Err("Choose a TXT, MD, JSON, LOG or CSV document")
                }
                Application => {
                    if ext != if windows { "exe" } else { "app" } {
                        return Err(INVALID);
                    }
                    if (self.new_window || !self.directory.is_empty())
                        && !(if windows == cfg!(windows) {
                            platform::is_code(t)
                        } else if windows {
                            t.ends_with(r"\Microsoft VS Code\Code.exe")
                        } else {
                            t == "/Applications/Visual Studio Code.app"
                        })
                    {
                        return Err("Directory and window options require Visual Studio Code");
                    }
                }
                Folder | Terminal | Project
                    if matches!(
                        ext.as_str(),
                        "app" | "bundle" | "workflow" | "command" | "lnk"
                    ) =>
                {
                    return Err(INVALID)
                }
                Terminal if t.contains(';') => return Err(INVALID),
                _ => (),
            }
        }
        Ok(())
    }
    pub fn available(&self) -> Result<()> {
        self.validate()?;
        if self.kind != Kind::Website {
            check_path(
                &self.target,
                self.kind == Kind::File || cfg!(windows) && self.kind == Kind::Application,
            )?;
            if !self.directory.is_empty() {
                check_path(&self.directory, false)?
            }
        }
        Ok(())
    }
}
fn check_path(s: &str, file: bool) -> Result<()> {
    #[cfg(windows)]
    if !platform::fixed_drive(s) {
        return Err(MISSING);
    }
    let p = Path::new(s);
    let canonical = p.canonicalize().map_err(|_| MISSING)?;
    #[cfg(windows)]
    let expected = format!(r"\\?\{s}");
    #[cfg(not(windows))]
    let expected = s;
    if canonical.as_os_str() != std::ffi::OsStr::new(&expected)
        || if file { !p.is_file() } else { !p.is_dir() }
    {
        return Err(MISSING);
    }
    Ok(())
}
pub fn read(db: &Connection, id: Uuid) -> Result<Vec<Resource>> {
    let body: Option<String> = db
        .query_row(
            "SELECT body FROM resource_lists WHERE owner=?",
            [id.to_string()],
            |r| r.get(0),
        )
        .optional()
        .map_err(|_| STORAGE)?;
    let list: Vec<Resource> =
        serde_json::from_str(body.as_deref().unwrap_or("[]")).map_err(|_| INVALID)?;
    validate(&list)?;
    Ok(list)
}
pub(crate) fn validate(list: &[Resource]) -> Result<()> {
    if list.len() > 500 {
        return Err("Limit of 500 resources");
    }
    for r in list {
        r.validate()?
    }
    Ok(())
}
pub fn save(db: &mut Connection, id: Uuid, list: &[Resource]) -> Result<Workspace> {
    validate(list)?;
    let tx = db.transaction().map_err(|_| STORAGE)?;
    if read(&tx, id)? == list {
        return crate::workspace::existing(&tx, id);
    }
    crate::capture::protection::retain(&tx, id, None)?;
    if list.is_empty() {
        tx.execute("DELETE FROM resource_lists WHERE owner=?", [id.to_string()])
    } else {
        let body = serde_json::to_string(list).map_err(|_| INVALID)?;
        tx.execute(
            "INSERT INTO resource_lists(owner,body) VALUES(?,?)
             ON CONFLICT(owner) DO UPDATE SET body=excluded.body",
            params![id.to_string(), body],
        )
    }
    .map_err(|_| STORAGE)?;
    let item = crate::workspace::touch(&tx, id)?;
    tx.commit().map_err(|_| STORAGE)?;
    Ok(item)
}

pub fn plan(list: &[Resource]) -> Vec<&Resource> {
    let mut seen = HashSet::new();
    list.iter()
        .filter(|r| {
            r.enabled && seen.insert((r.kind, &r.target, &r.directory, r.code, r.new_window))
        })
        .collect()
}
pub fn review(items: &[&Resource]) -> Outcome {
    let rows = items
        .iter()
        .map(|r| {
            format!(
                "{:?} · {}{}{}{} · {}s",
                r.kind,
                r.target,
                if r.code { " with VS Code" } else { "" },
                if r.new_window { " · new window" } else { "" },
                if r.directory.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", r.directory)
                },
                r.delay
            )
        })
        .collect();
    Outcome {
        rows,
        failed: 0,
        confirm: Some(Uuid::new_v4()),
        review: true,
        ..Default::default()
    }
}
pub fn execute(
    items: &[&Resource],
    stop: &dyn Fn() -> bool,
    mut open: impl FnMut(&Resource) -> Result<&'static str>,
) -> Outcome {
    let mut out = Outcome::default();
    for (i, r) in items.iter().enumerate() {
        let start = Instant::now();
        let delay = Duration::from_secs(r.delay.into());
        while !stop() && start.elapsed() < delay {
            std::thread::sleep(Duration::from_millis(25))
        }
        if stop() {
            out.issue("Resources", CANCELLED);
            break;
        }
        let name = if r.name.is_empty() {
            format!("{} · {:?}", i + 1, r.kind)
        } else {
            r.name.clone()
        };
        let result = r
            .available()
            .and_then(|_| if stop() { Err(CANCELLED) } else { open(r) });
        match result {
            Ok(msg) => {
                out.activated = true;
                out.launched += usize::from(msg == "Launched");
                out.rows.push(format!("{name} · {msg}"))
            }
            Err(e) if r.skip && e != CANCELLED => out.rows.push(format!("{name} · Skipped · {e}")),
            Err(e) => out.issue(&name, e),
        }
    }
    out
}

#[cfg(any(windows, target_os = "macos"))]
pub fn choose(kind: Kind) -> Result<Option<String>> {
    use Kind::*;
    let dialog = rfd::FileDialog::new();
    let path = match kind {
        Application => dialog
            .add_filter("Application", &[if cfg!(windows) { "exe" } else { "app" }])
            .pick_file(),
        File => dialog
            .add_filter("Document", &["txt", "md", "log", "json", "csv"])
            .pick_file(),
        Website => return Err(INVALID),
        _ => dialog.pick_folder(),
    };
    path.map(|p| p.into_os_string().into_string().map_err(|_| INVALID))
        .transpose()
}
#[cfg(not(any(windows, target_os = "macos")))]
pub fn choose(_: Kind) -> Result<Option<String>> {
    Err(platform::UNSUPPORTED)
}
