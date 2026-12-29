//! Only the allowlisted layout types below can enter snapshot storage.
use crate::{
    platform::{Access, Issue, Native, Platform, Rect, Report, State},
    workspace::{self, Change, Draft, Result, Workspace},
};
use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};
use uuid::Uuid;

const STORAGE: &str = "Layout storage unavailable";
const INVALID: &str = "Invalid selection";
const STALE: &str = "Capture expired. Scan again.";
#[derive(Debug, Serialize, PartialEq)]
pub struct Summary {
    pub id: Uuid,
    pub captured: i64,
    pub apps: usize,
    pub windows: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub app: usize,
    pub windows: Vec<usize>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Target {
    New(String),
    Existing { id: Uuid, replace: Option<Uuid> },
}

// Apply the domain limits during deserialization as well as validation.
// A small untrusted JSON value can otherwise expand into a very large Vec.
fn bounded<'de, D, T, const N: usize>(deserializer: D) -> std::result::Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Rows<T, const N: usize>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>, const N: usize> serde::de::Visitor<'de> for Rows<T, N> {
        type Value = Vec<T>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            write!(f, "at most {N} records")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> std::result::Result<Vec<T>, A::Error> {
            let mut values = Vec::new();
            while values.len() < N {
                match seq.next_element()? {
                    Some(v) => values.push(v),
                    None => return Ok(values),
                }
            }
            if seq.next_element::<serde::de::IgnoredAny>()?.is_some() {
                return Err(serde::de::Error::invalid_length(N + 1, &self));
            }
            Ok(values)
        }
    }
    deserializer.deserialize_seq(Rows::<T, N>(std::marker::PhantomData))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    os: String,
    units: String,
    access: Access,
    issues: HashSet<Issue>,
    #[serde(deserialize_with = "bounded::<_, _, 128>")]
    displays: Vec<Screen>,
    #[serde(deserialize_with = "bounded::<_, _, 4096>")]
    apps: Vec<App>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Screen {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hint: Option<String>,
    id: Uuid,
    bounds: Rect,
    work: Option<Rect>,
    primary: bool,
    scale: Option<f64>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct App {
    id: Uuid,
    name: Option<String>,
    identity: Option<String>,
    kind: Kind,
    #[serde(deserialize_with = "bounded::<_, _, 4096>")]
    windows: Vec<Placement>,
}
#[derive(Serialize, Deserialize)]
enum Kind {
    Bundle,
    Executable,
    Ambiguous,
    Unavailable,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Placement {
    id: Uuid,
    instance: Uuid,
    display: Option<Uuid>,
    bounds: Option<Rect>,
    state: Option<State>,
    dpi: Option<u32>,
    visible: Option<bool>,
}

pub struct Session {
    pub token: Uuid,
    started: Instant,
    captured: i64,
    report: Report,
}
impl Session {
    pub fn new(mut report: Report) -> Result<Self> {
        for a in &mut report.apps {
            for w in &mut a.windows {
                w.title = None;
            }
        }
        Ok(Self {
            token: Uuid::new_v4(),
            started: Instant::now(),
            captured: workspace::now()?,
            report,
        })
    }
    fn project(&self, selection: &[Selection]) -> Result<(Layout, HashMap<Uuid, String>)> {
        let r = &self.report;
        let win = r.access == Access::Standard;
        let mut locators = HashMap::new();
        let mut seen = HashSet::new();
        let mut instances = HashMap::new();
        let mut apps = vec![];
        let displays: Vec<_> = r
            .displays
            .iter()
            .map(|d| Screen {
                hint: d.hint.clone(),
                id: Uuid::new_v4(),
                bounds: d.bounds,
                work: d.work,
                primary: d.primary,
                scale: d.scale,
            })
            .collect();
        if selection.is_empty() {
            return Err(INVALID);
        }
        for s in selection {
            let a = r.apps.get(s.app).ok_or(INVALID)?;
            if !seen.insert(s.app) || s.windows.is_empty() != a.windows.is_empty() {
                return Err(INVALID);
            }
            let id = Uuid::new_v4();
            let kind = match (&a.locator, &a.identity) {
                (Some(path), _) if win => {
                    locators.insert(id, path.clone());
                    Kind::Executable
                }
                (_, Some(_)) if !win => Kind::Bundle,
                (_, Some(_)) => Kind::Ambiguous,
                _ => Kind::Unavailable,
            };
            let mut unique = HashSet::new();
            let mut windows = vec![];
            for &i in &s.windows {
                if !unique.insert(i) {
                    return Err(INVALID);
                }
                let w = a.windows.get(i).ok_or(INVALID)?;
                windows.push(Placement {
                    id: Uuid::new_v4(),
                    instance: *instances.entry(w.pid).or_insert_with(Uuid::new_v4),
                    display: w.display.and_then(|i| displays.get(i)).map(|d| d.id),
                    bounds: w.bounds,
                    state: w.state.clone(),
                    dpi: w.dpi,
                    visible: w.visible,
                });
            }
            apps.push(App {
                id,
                name: a.name.clone(),
                identity: a.identity.clone(),
                kind,
                windows,
            });
        }
        Ok((
            Layout {
                os: if win { "Windows" } else { "macOS" }.into(),
                units: if win { "px" } else { "pt" }.into(),
                access: r.access.clone(),
                issues: r.issues.clone(),
                displays,
                apps,
            },
            locators,
        ))
    }
    pub fn save(
        &mut self,
        db: &mut Connection,
        token: Uuid,
        selection: &[Selection],
        target: Target,
    ) -> Result<Workspace> {
        if token.is_nil()
            || token != self.token
            || self.started.elapsed() >= Duration::from_secs(300)
        {
            return Err(STALE);
        }
        if self.report.access == Access::Accessibility && !Native.authorized() {
            return Err("Access changed. Scan again.");
        }
        let (layout, paths) = self.project(selection)?;
        let body = serde_json::to_string(&layout).map_err(|_| STORAGE)?;
        let private = serde_json::to_string(&paths).map_err(|_| STORAGE)?;
        let count: usize = layout.apps.iter().map(|a| a.windows.len()).sum();
        let item = self.write(db, target, layout.apps.len(), count, &body, &private)?;
        self.token = Uuid::nil();
        Ok(item)
    }
    fn write(
        &self,
        db: &mut Connection,
        target: Target,
        apps: usize,
        count: usize,
        body: &str,
        private: &str,
    ) -> Result<Workspace> {
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| STORAGE)?;
        let id = match target {
            Target::New(name) => {
                workspace::apply_in(
                    &tx,
                    Change::Create {
                        data: Draft {
                            name,
                            description: String::new(),
                            icon: "Folder".into(),
                            color: "Violet".into(),
                            favorite: false,
                        },
                    },
                )?
                .ok_or(STORAGE)?
                .id
            }
            Target::Existing { id, replace } => {
                let item = workspace::existing(&tx, id)?;
                if item.layout.as_ref().map(|s| s.id) != replace {
                    return Err("Layout changed. Reopen workspace.");
                }
                protection::retain(&tx, id, None)?;
                if let Some(old) = replace {
                    remove(&tx, id, old)?;
                }
                id
            }
        };
        let key = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO snapshots VALUES(?,?,?,?,?)",
            params![id.to_string(), key, self.captured, apps, count],
        )
        .map_err(|_| STORAGE)?;
        tx.execute(
            "INSERT INTO layouts VALUES(?,1,?,?)",
            params![key, body, private],
        )
        .map_err(|_| STORAGE)?;
        let item = workspace::touch(&tx, id)?;
        tx.commit().map_err(|_| STORAGE)?;

        Ok(item)
    }
}
fn remove(db: &Connection, id: Uuid, key: Uuid) -> Result<()> {
    if db
        .execute(
            "DELETE FROM snapshots WHERE workspace=? AND snapshot=?",
            params![id.to_string(), key.to_string()],
        )
        .map_err(|_| STORAGE)?
        != 1
    {
        return Err("Layout changed");
    }
    Ok(())
}
pub fn clear(db: &mut Connection, id: Uuid, key: Uuid) -> Result<Workspace> {
    let tx = db.transaction().map_err(|_| STORAGE)?;
    protection::retain(&tx, id, None)?;
    remove(&tx, id, key)?;
    let item = workspace::touch(&tx, id)?;
    tx.commit().map_err(|_| STORAGE)?;
    Ok(item)
}
pub fn load(db: &Connection, key: Uuid) -> Result<Layout> {
    let body: String = db
        .query_row(
            "SELECT body FROM layouts WHERE snapshot=? AND version=1",
            [key.to_string()],
            |row| row.get(0),
        )
        .map_err(|_| STORAGE)?;
    serde_json::from_str(&body).map_err(|_| STORAGE)
}
pub(crate) fn duplicate(db: &Connection, source: Uuid, dest: Uuid) -> Result<()> {
    let key = Uuid::new_v4().to_string();
    let copied=db.execute(
        "INSERT INTO snapshots SELECT ?,?,captured,apps,windows FROM snapshots WHERE workspace=?",
        params![dest.to_string(),key,source.to_string()],
    ).map_err(|_|STORAGE)?;
    if copied == 1 {
        let rows=db.execute(
            "INSERT INTO layouts SELECT ?,version,body,locators FROM layouts JOIN snapshots USING(snapshot) WHERE workspace=?",
            params![key,source.to_string()],
        ).map_err(|_|STORAGE)?;
        if rows != 1 {
            return Err(STORAGE);
        }
    }
    Ok(())
}

pub mod editor;
pub mod monitors;
pub mod preview;
pub mod protection;
pub mod restore;
pub mod switching;
#[cfg(test)]
mod tests;
