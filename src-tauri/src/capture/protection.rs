//! Persistent configuration versions are independent of the live switching session.
use super::*;
use crate::{
    platform::fingerprint,
    resources::{self, Resource},
};
use rusqlite::OptionalExtension;
use std::path::PathBuf;
pub mod archive;
pub mod recovery;

const BAD: &str = "Invalid or incompatible configuration";
const DB: &str = "Could not save protected data";
const CHANGED: &str = "Configuration changed. Reopen the preview.";
const MIB: usize = 1024 * 1024;
fn json(v: &impl Serialize) -> Result<String> {
    serde_json::to_string(v).map_err(|_| BAD)
}
fn decode<T: serde::de::DeserializeOwned>(s: &str) -> Result<T> {
    serde_json::from_str(s).map_err(|_| BAD)
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub count: u32,
    pub days: u32,
    pub mib: u32,
    pub recovery: bool,
    pub minutes: u32,
    pub backups: bool,
    pub copies: u32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            count: 30,
            days: 90,
            mib: 128,
            recovery: false,
            minutes: 0,
            backups: false,
            copies: 7,
        }
    }
}
impl Options {
    fn check(&self) -> Result<()> {
        if !(1..=500).contains(&self.count)
            || !(1..=3650).contains(&self.days)
            || !(1..=4096).contains(&self.mib)
            || !(1..=100).contains(&self.copies)
            || self.minutes != 0 && (!(5..=1440).contains(&self.minutes) || !self.recovery)
        {
            return Err("Check retention and recovery intervals");
        }
        Ok(())
    }
    pub fn read(db: &Connection) -> Result<Self> {
        let s: Option<String> = db
            .query_row(
                "SELECT value FROM preferences WHERE key='protection'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| DB)?;
        let settings: Self = s.as_deref().map(decode).transpose()?.unwrap_or_default();
        settings.check()?;
        Ok(settings)
    }
    pub fn save(&self, db: &mut Connection) -> Result<()> {
        self.check()?;
        let tx = db.transaction().map_err(|_| DB)?;
        if self.backups && folder(&tx)?.is_none() {
            return Err("Choose a backup folder first");
        }
        tx.execute(
            "INSERT OR REPLACE INTO preferences VALUES('protection',?)",
            [json(self)?],
        )
        .map_err(|_| DB)?;
        if !self.recovery {
            tx.execute_batch("DELETE FROM checkpoints; UPDATE recovery SET dirty=0,active=NULL")
                .map_err(|_| DB)?;
        } else {
            tx.execute("UPDATE recovery SET dirty=1", [])
                .map_err(|_| DB)?;
            if self.minutes == 0 {
                tx.execute("DELETE FROM checkpoints", []).map_err(|_| DB)?;
            }
        }
        cleanup(&tx, None, self, workspace::now()?)?;
        tx.commit().map_err(|_| DB)
    }
}
pub fn folder(db: &Connection) -> Result<Option<PathBuf>> {
    db.query_row(
        "SELECT value FROM preferences WHERE key='backupFolder'",
        [],
        |r| r.get::<_, String>(0).map(PathBuf::from),
    )
    .optional()
    .map_err(|_| DB)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Image {
    layout: Layout,
    paths: HashMap<Uuid, String>,
    captured: i64,
}
impl Image {
    fn validate(&self) -> Result<()> {
        if !matches!(self.layout.os.as_str(), "Windows" | "macOS")
            || self.captured < 0
            || json(&self.layout)?.len() > 16 * MIB
            || json(&self.paths)?.len() > 4 * MIB
        {
            return Err(BAD);
        }
        restore::validate(&self.layout, &self.layout.os, &self.paths)
    }
    // Ignore generated record UUIDs, capture time and issue set iteration order.
    // Preserve display associations and process groupings as local ordinals.
    fn signature(&self) -> Result<String> {
        let mut instances = HashMap::new();
        let displays: HashMap<_, _> = self
            .layout
            .displays
            .iter()
            .enumerate()
            .map(|(i, d)| (d.id, i))
            .collect();
        let screens: Vec<_> = self
            .layout
            .displays
            .iter()
            .map(|d| (&d.hint, d.bounds, d.work, d.primary, d.scale))
            .collect();
        let apps: Vec<_> = self
            .layout
            .apps
            .iter()
            .map(|a| {
                let windows: Vec<_> = a
                    .windows
                    .iter()
                    .map(|w| {
                        let n = instances.len();
                        (
                            *instances.entry(w.instance).or_insert(n),
                            w.display.and_then(|id| displays.get(&id)),
                            w.bounds,
                            &w.state,
                            w.dpi,
                            w.visible,
                        )
                    })
                    .collect();
                (
                    &a.name,
                    &a.identity,
                    &a.kind,
                    self.paths.get(&a.id),
                    windows,
                )
            })
            .collect();
        Ok(fingerprint(&json(&(
            &self.layout.os,
            &self.layout.access,
            screens,
            apps,
        ))?))
    }
    fn counts(&self) -> (usize, usize) {
        (
            self.layout.apps.len(),
            self.layout.apps.iter().map(|a| a.windows.len()).sum(),
        )
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Version {
    data: Draft,
    image: Option<Image>,
    #[serde(deserialize_with = "bounded::<_, _, 500>")]
    resources: Vec<Resource>,
}
// Copy bounded raw rows under the store lock. Decoding, validation and
// serialization of a whole export belong on the worker after releasing it.
struct Stored {
    item: Workspace,
    layout: Option<(String, String)>,
    resources: String,
}
impl Stored {
    fn fetch(db: &Connection, item: Workspace) -> Result<Self> {
        let layout = item
            .layout
            .as_ref()
            .map(|s| {
                db.query_row(
                    "SELECT body,locators FROM layouts WHERE snapshot=? AND version=1
             AND length(CAST(body AS BLOB))<=16777216 AND length(CAST(locators AS BLOB))<=4194304",
                    [s.id.to_string()],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
            })
            .transpose()
            .map_err(|_| DB)?;
        let resources = db
            .query_row(
                "SELECT body FROM resource_lists WHERE owner=?",
                [item.id.to_string()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| DB)?
            .unwrap_or_else(|| "[]".into());
        Ok(Self {
            item,
            layout,
            resources,
        })
    }
    fn decode(self) -> Result<Version> {
        let image = if let (Some(s), Some((body, paths))) = (self.item.layout, self.layout) {
            let i = Image {
                layout: decode(&body)?,
                paths: decode(&paths)?,
                captured: s.captured,
            };
            if i.counts() != (s.apps, s.windows) {
                return Err(BAD);
            }
            Some(i)
        } else {
            None
        };
        let resources: Vec<Resource> = decode(&self.resources)?;
        if resources.len() != self.item.resources {
            return Err(BAD);
        }
        Ok(Version {
            data: self.item.data,
            image,
            resources,
        })
    }
}
impl Version {
    fn read(db: &Connection, id: Uuid) -> Result<Self> {
        let v = Stored::fetch(db, workspace::existing(db, id)?)?.decode()?;
        resources::validate(&v.resources)?;
        Ok(v)
    }
    fn digest(&self) -> Result<String> {
        Ok(fingerprint(&json(&(
            &self.data,
            self.image.as_ref().map(Image::signature).transpose()?,
            &self.resources,
        ))?))
    }
    fn write(&self, db: &Connection, replace: Option<Uuid>) -> Result<Workspace> {
        resources::validate(&self.resources)?;
        if let Some(i) = &self.image {
            i.validate()?;
        }
        self.write_validated(db, replace)
    }
    fn write_validated(&self, db: &Connection, replace: Option<Uuid>) -> Result<Workspace> {
        let data = self.data.clone();
        let change = if let Some(id) = replace {
            retain(db, id, None)?;
            Change::Edit { id, data }
        } else {
            Change::Create { data }
        };
        let w = workspace::apply_in(db, change)?.ok_or(DB)?;
        let owner = w.id.to_string();
        db.execute("DELETE FROM snapshots WHERE workspace=?", [&owner])
            .map_err(|_| DB)?;
        if let Some(i) = &self.image {
            let key = Uuid::new_v4().to_string();
            let (apps, windows) = i.counts();
            db.execute(
                "INSERT INTO snapshots VALUES(?,?,?,?,?)",
                params![owner, key, i.captured, apps, windows],
            )
            .map_err(|_| DB)?;
            db.execute(
                "INSERT INTO layouts VALUES(?,1,?,?)",
                params![key, json(&i.layout)?, json(&i.paths)?],
            )
            .map_err(|_| DB)?;
        }
        db.execute("DELETE FROM resource_lists WHERE owner=?", [&owner])
            .map_err(|_| DB)?;
        if !self.resources.is_empty() {
            db.execute(
                "INSERT INTO resource_lists(owner,body) VALUES(?,?)",
                params![owner, json(&self.resources)?],
            )
            .map_err(|_| DB)?;
        }
        workspace::existing(db, w.id)
    }
}

pub(crate) fn retain(db: &Connection, id: Uuid, label: Option<&str>) -> Result<()> {
    let v = Version::read(db, id)?;
    let (apps, windows) = v.image.as_ref().map_or((0, 0), Image::counts);
    let now = workspace::now()?;
    let owner = id.to_string();
    db.execute("INSERT INTO revisions(id,owner,stamp,label,digest,apps,windows,resources,body)
        VALUES(?1,?2,max(?3,coalesce((SELECT max(stamp)+1 FROM revisions WHERE owner=?2),0)),?4,?5,?6,?7,?8,?9)
        ON CONFLICT(owner,digest) DO UPDATE SET stamp=excluded.stamp,label=coalesce(excluded.label,revisions.label)",
        params![Uuid::new_v4().to_string(),owner,now,label,v.digest()?,apps,windows,v.resources.len(),json(&v)?]).map_err(|_|DB)?;
    cleanup(db, Some(id), &Options::read(db)?, now)
}
// Limits apply per workspace to unpinned versions. Always retain the newest
// pre-change version, even when a single layout exceeds the byte allowance.
fn cleanup(db: &Connection, id: Option<Uuid>, o: &Options, now: i64) -> Result<()> {
    db.execute(
        "DELETE FROM revisions WHERE id IN (
      SELECT id FROM (
        SELECT id,stamp,row_number() OVER w AS n,sum(bytes) OVER w AS used
        FROM revisions WHERE label IS NULL AND (?1 IS NULL OR owner=?1)
        WINDOW w AS (PARTITION BY owner ORDER BY stamp DESC)
      ) WHERE n>1 AND (n>?2 OR used>?3 OR stamp<?4))",
        params![
            id.map(|k| k.to_string()),
            o.count,
            i64::from(o.mib) * 1048576,
            now - i64::from(o.days) * 86400000
        ],
    )
    .map_err(|_| DB)?;
    Ok(())
}

#[derive(Serialize)]
pub struct Revision {
    pub id: Uuid,
    stamp: i64,
    label: Option<String>,
    apps: usize,
    windows: usize,
    resources: usize,
    bytes: usize,
}
pub fn list(db: &Connection, id: Uuid) -> Result<Vec<Revision>> {
    let mut q=db.prepare("SELECT id,stamp,label,apps,windows,resources,bytes FROM revisions WHERE owner=? ORDER BY stamp DESC").map_err(|_|DB)?;
    let rows = q
        .query_map([id.to_string()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })
        .map_err(|_| DB)?;
    rows.map(|r| {
        let (id, stamp, label, apps, windows, resources, bytes) = r.map_err(|_| DB)?;
        Ok(Revision {
            id: id.parse().map_err(|_| BAD)?,
            stamp,
            label,
            apps,
            windows,
            resources,
            bytes,
        })
    })
    .collect()
}
pub fn point(db: &mut Connection, id: Uuid, label: String) -> Result<()> {
    let name = label.trim();
    if name.is_empty() || name.chars().count() > 80 || name.contains(char::is_control) {
        return Err("Choose a short name");
    }
    let tx = db.transaction().map_err(|_| DB)?;
    retain(&tx, id, Some(name))?;
    tx.commit().map_err(|_| DB)
}
pub fn release(db: &mut Connection, id: Uuid, key: Uuid) -> Result<()> {
    let tx = db.transaction().map_err(|_| DB)?;
    tx.execute(
        "UPDATE revisions SET label=NULL WHERE owner=? AND id=?",
        params![id.to_string(), key.to_string()],
    )
    .map_err(|_| DB)?;
    cleanup(&tx, Some(id), &Options::read(&tx)?, workspace::now()?)?;
    tx.commit().map_err(|_| DB)
}
fn previous(db: &Connection, id: Uuid, key: Uuid) -> Result<Version> {
    let (body, hash): (String, String) = db
        .query_row(
            "SELECT body,digest FROM revisions WHERE owner=? AND id=?",
            params![id.to_string(), key.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| CHANGED)?;
    let v: Version = decode(&body)?;
    if v.digest()? != hash {
        return Err(BAD);
    }
    Ok(v)
}
#[derive(Serialize)]
pub struct Preview {
    layout: Option<Layout>,
    resources: Vec<Resource>,
    data: Draft,
    current: String,
}
pub fn preview(db: &Connection, id: Uuid, key: Uuid) -> Result<Preview> {
    let v = previous(db, id, key)?;
    Ok(Preview {
        layout: v.image.map(|i| i.layout),
        resources: v.resources,
        data: v.data,
        current: Version::read(db, id)?.digest()?,
    })
}
pub fn revert(
    db: &mut Connection,
    id: Uuid,
    key: Uuid,
    current: String,
    name: Option<String>,
) -> Result<Workspace> {
    let tx = db.transaction().map_err(|_| DB)?;
    let mut v = previous(&tx, id, key)?;
    let target = if let Some(name) = name {
        v.data.name = name;
        None
    } else {
        if Version::read(&tx, id)?.digest()? != current {
            return Err(CHANGED);
        }
        // Renaming a workspace must not break history.
        v.data.name = workspace::existing(&tx, id)?.data.name;
        Some(id)
    };
    let w = v.write(&tx, target)?;
    tx.commit().map_err(|_| DB)?;
    Ok(w)
}

// The smoke harness has already filtered the captured layout to the controlled
// process and selected window. Never inspect or save the surrounding desktop.
#[cfg(debug_assertions)]
pub fn fixture_roundtrip(db: &Connection, id: Uuid) -> Result<()> {
    let root = std::path::Path::new(db.path().ok_or(DB)?)
        .parent()
        .ok_or(DB)?
        .join("recovered");
    std::fs::create_dir(&root).map_err(|_| DB)?;
    let path = root.join("smoke.sqlite");
    let archive = root.join("controlled.wmb");
    archive::Batch::collect(db, Some(vec![id]))?.save(&archive)?;
    let file = archive::open(&archive)?;
    let mut isolated = crate::database::initialize(&path).map_err(|_| DB)?;
    let summary = file.summary(&isolated)?;
    file.import(
        &mut isolated,
        &summary,
        vec![archive::Choice {
            decision: archive::Decision::Copy,
            edits: Default::default(),
        }],
        false,
    )?;
    let w = workspace::load(&isolated)?.items.pop().ok_or(BAD)?;
    point(&mut isolated, w.id, "Fixture".into())?;
    let options = Options {
        recovery: true,
        minutes: 15,
        ..Default::default()
    };
    options.save(&mut isolated)?;
    let image = Version::read(&isolated, w.id)?.image.ok_or(BAD)?;
    let first = image
        .layout
        .apps
        .first()
        .and_then(|a| a.windows.first())
        .ok_or(BAD)?
        .id;
    recovery::record(&isolated, image)?;
    drop(isolated);
    let mut isolated = crate::database::initialize(&path).map_err(|_| DB)?;
    if !recovery::begin(&mut isolated)? {
        return Err(BAD);
    }
    let key = recovery::state(&isolated)?.pending.ok_or(BAD)?;
    let restored = recovery::recover(
        &mut isolated,
        key,
        vec![first],
        "Recovered fixture".into(),
        true,
    )?;
    restore::read(&isolated, restored.layout.ok_or(BAD)?.id)?;
    // Leave only the recovered arrangement for the next independent smoke
    // process. Keep the synthetic display preferences and workspace label.
    workspace::apply(&mut isolated, Change::Delete { id: w.id })?;
    workspace::apply(
        &mut isolated,
        Change::Edit {
            id: restored.id,
            data: w.data,
        },
    )?;
    workspace::load(db)?.prefs.save(&mut isolated)?;
    Ok(())
}
#[cfg(test)]
mod tests;
