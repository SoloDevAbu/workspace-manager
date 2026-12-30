//! Portable current configurations. No event claims, permission grants, recovery
//! checkpoints, private session state or automatic backup destinations.
use super::*;
use crate::{
    activation,
    schedule::{self, Spec},
};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::Path,
};

const MAX: usize = 64 * MIB;
const IO: &str = "Check file permissions, free space and backup location";
const LARGE: &str = "Backup exceeds 64 MiB. Export fewer workspaces.";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    format: String,
    version: u32,
    sha256: String,
    payload: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: Uuid,
    version: Version,
    #[serde(deserialize_with = "bounded::<_, _, 1000>")]
    rules: Vec<Spec>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    display: workspace::Preferences,
    access: activation::Config,
    limits: Options,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Archive {
    os: String,
    #[serde(deserialize_with = "bounded::<_, _, 5000>")]
    entries: Vec<Entry>,
    settings: Option<Settings>,
}

pub fn export(db: &Connection, ids: Option<Vec<Uuid>>) -> Result<Vec<u8>> {
    Batch::collect(db, ids)?.encode()
}

pub struct Batch {
    rows: Vec<(Stored, Vec<Spec>)>,
    settings: Option<Settings>,
}
impl Batch {
    pub fn save(self, path: &Path) -> Result<()> {
        publish(path, &self.encode()?)
    }
    pub fn collect(db: &Connection, ids: Option<Vec<Uuid>>) -> Result<Self> {
        let dashboard = workspace::load(db)?;
        let settings = if ids.is_none() {
            Some(Settings {
                display: dashboard.prefs,
                access: activation::Preferences::load(db)?.config,
                limits: Options::read(db)?,
            })
        } else {
            None
        };
        let ids = ids.unwrap_or_else(|| dashboard.items.iter().map(|w| w.id).collect());
        if ids.len() > 5000 || ids.is_empty() && settings.is_none() {
            return Err(BAD);
        }
        let mut items: HashMap<_, _> = dashboard.items.into_iter().map(|w| (w.id, w)).collect();
        let mut rules = HashMap::<_, Vec<_>>::new();
        for r in schedule::load(db)? {
            rules.entry(r.owner).or_default().push(r.spec)
        }
        let mut rows = Vec::with_capacity(ids.len());
        let mut size = 0;
        for id in ids {
            let row = Stored::fetch(db, items.remove(&id).ok_or(BAD)?)?;
            size += row.resources.len() + row.layout.as_ref().map_or(0, |(a, b)| a.len() + b.len());
            if size > MAX {
                return Err(LARGE);
            }
            rows.push((row, rules.remove(&id).unwrap_or_default()))
        }
        Ok(Self { rows, settings })
    }
    pub fn encode(self) -> Result<Vec<u8>> {
        let settings = self.settings;
        let entries = self
            .rows
            .into_iter()
            .map(|(row, rules)| {
                Ok(Entry {
                    id: row.item.id,
                    version: row.decode()?,
                    rules,
                })
            })
            .collect::<Result<_>>()?;
        let data = Archive {
            os: if cfg!(windows) { "Windows" } else { "macOS" }.into(),
            entries,
            settings,
        };
        data.validate()?;
        // Maps and issue sets are unordered. Don't generate a new automatic
        // file when only the randomized serialization order changed.
        // Canonicalize one workspace at a time. Preserve v1 ordering and
        // avoid keeping a second complete archive as a JSON tree.
        let mut out = Encoder::new();
        out.append(r#"{"entries":["#)?;
        for (i, e) in data.entries.into_iter().enumerate() {
            let mut entry = serde_json::to_value(e).map_err(|_| BAD)?;
            entry.sort_all_objects();
            if let Some(issues) = entry
                .pointer_mut("/version/image/layout/issues")
                .and_then(serde_json::Value::as_array_mut)
            {
                issues.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
            }
            if i > 0 {
                out.append(",")?
            }
            out.append(&json(&entry)?)?;
        }
        let mut settings = serde_json::to_value(data.settings).map_err(|_| BAD)?;
        settings.sort_all_objects();
        out.append(&format!(
            r#"],"os":{},"settings":{}}}"#,
            json(&data.os)?,
            json(&settings)?
        ))?;
        Ok(out.finish())
    }
}

// Format 1 stores a JSON *string* inside JSON. Escape one canonical entry at a
// time, hashing the unescaped bytes. Reserve the fixed-size digest slot so we
// never hold a second complete payload or grow past the on-disk limit.
struct Encoder {
    bytes: Vec<u8>,
    hash: sha2::Sha256,
}
impl Encoder {
    const HEAD: &'static [u8] = br#"{"format":"workspace-manager","version":1,"sha256":""#;
    fn new() -> Self {
        let mut bytes = Self::HEAD.to_vec();
        bytes.resize(bytes.len() + 64, b'0');
        bytes.extend_from_slice(br#"","payload":""#);
        Self {
            bytes,
            hash: Default::default(),
        }
    }
    fn append(&mut self, part: &str) -> Result<()> {
        use sha2::Digest;
        let escaped = json(&part)?;
        // Strip the two outer quotes, leaving room for the closing quote and brace.
        if self.bytes.len() + escaped.len() > MAX {
            return Err(LARGE);
        }
        self.hash.update(part.as_bytes());
        self.bytes
            .extend_from_slice(&escaped.as_bytes()[1..escaped.len() - 1]);
        Ok(())
    }
    fn finish(mut self) -> Vec<u8> {
        use sha2::Digest;
        let digest = crate::platform::hex_digest(&self.hash.finalize());
        self.bytes[Self::HEAD.len()..Self::HEAD.len() + 64].copy_from_slice(digest.as_bytes());
        self.bytes.extend_from_slice(br#""}"#);
        self.bytes
    }
}

#[derive(Serialize, PartialEq)]
pub struct Summary {
    pub os: String,
    pub full: bool,
    pub items: Vec<Row>,
}
#[derive(Serialize, PartialEq)]
pub struct Row {
    name: String,
    pub conflict: Option<Uuid>,
    existing: Option<String>,
    #[serde(skip)]
    current: Option<String>,
    apps: usize,
    windows: usize,
    resources: usize,
    rules: usize,
    incompatible: bool,
}
#[derive(Deserialize, PartialEq)]
pub enum Decision {
    Copy,
    Skip,
    Replace,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub decision: Decision,
    pub edits: BTreeMap<String, Option<String>>,
}
impl Archive {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::unpack(Self::envelope(bytes)?)
    }
    fn envelope(bytes: &[u8]) -> Result<Envelope> {
        if bytes.len() > MAX {
            return Err(LARGE);
        }
        let env: Envelope = serde_json::from_slice(bytes).map_err(|_| BAD)?;
        if env.version != 1
            || env.format != "workspace-manager"
            || env.sha256 != fingerprint(&env.payload)
        {
            return Err("Unsupported or damaged backup");
        }
        Ok(env)
    }
    fn unpack(env: Envelope) -> Result<Self> {
        let a: Self = decode(&env.payload)?;
        drop(env);
        a.validate()?;
        Ok(a)
    }
    fn validate(&self) -> Result<()> {
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        let mut count = 0;
        if !matches!(self.os.as_str(), "Windows" | "macOS")
            || self.entries.len() > 5000
            || self.entries.is_empty() && self.settings.is_none()
        {
            return Err(BAD);
        }
        for e in &self.entries {
            let v = &e.version;
            if e.id.is_nil()
                || !ids.insert(e.id)
                || v.data.clone().validate()? != v.data
                || !names.insert(v.data.name.to_lowercase())
                || v.resources.len() > 500
                || json(&v.resources)?.len() > 4 * MIB
            {
                return Err(BAD);
            }
            if let Some(i) = &v.image {
                i.validate()?;
                if i.layout.os != self.os {
                    return Err(BAD);
                }
            }
            for r in &v.resources {
                r.validate_for(self.os == "Windows")?;
            }
            count += e.rules.len();
            if count > 1000 {
                return Err(BAD);
            }
            for rule in &e.rules {
                rule.validate()?
            }
        }
        if let Some(s) = &self.settings {
            if !s.display.valid() {
                return Err(BAD);
            }
            s.access.validate_for(&ids, self.os == "macOS")?;
            s.limits.check()?;
        }
        Ok(())
    }
    fn foreign(&self) -> bool {
        (self.os == "Windows") != cfg!(windows)
    }
    pub fn resources(&self, index: usize) -> Result<&[Resource]> {
        self.entries
            .get(index)
            .map(|e| e.version.resources.as_slice())
            .ok_or(BAD)
    }
    pub fn summary(&self, db: &Connection) -> Result<Summary> {
        let mut items = vec![];
        let mut used = HashSet::new();
        for e in &self.entries {
            let v = &e.version;
            let mut q = db
                .prepare("SELECT id FROM workspaces WHERE id=? OR name_key=?")
                .map_err(|_| DB)?;
            let ids = q
                .query_map(params![e.id.to_string(), v.data.name.to_lowercase()], |r| {
                    r.get::<_, String>(0)
                })
                .map_err(|_| DB)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|_| DB)?;
            if ids.len() > 1 {
                return Err(
                    "Conflicting workspace name and ID. Rename the existing workspace first.",
                );
            }
            let conflict = ids
                .first()
                .map(|s| s.parse())
                .transpose()
                .map_err(|_| BAD)?;
            if conflict.is_some_and(|id| !used.insert(id)) {
                return Err(BAD);
            }
            let (apps, windows) = v.image.as_ref().map_or((0, 0), Image::counts);
            let current = conflict
                .map(|id| Stored::fetch(db, workspace::existing(db, id)?))
                .transpose()?;
            items.push(Row {
                existing: current.as_ref().map(|v| v.item.data.name.clone()),
                // Bind the review to the exact stored rows, including snapshot UUID,
                // without reparsing every destination path while holding SQLite.
                current: current
                    .map(|v| json(&(v.item, v.layout, v.resources)).map(|s| fingerprint(&s)))
                    .transpose()?,
                name: v.data.name.clone(),
                conflict,
                apps,
                windows,
                resources: v.resources.len(),
                rules: e.rules.len(),
                incompatible: self.foreign(),
            });
        }
        Ok(Summary {
            os: self.os.clone(),
            full: self.settings.is_some(),
            items,
        })
    }
    pub fn import(
        mut self,
        db: &mut Connection,
        preview: &Summary,
        choices: Vec<Choice>,
        settings: bool,
    ) -> Result<usize> {
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| DB)?;
        if choices.len() != self.entries.len() || &self.summary(&tx)? != preview {
            return Err(CHANGED);
        }
        let foreign = self.foreign();
        let mut remap = HashMap::new();
        let now = workspace::now()? / 1000;
        for ((e, row), choice) in self.entries.iter_mut().zip(&preview.items).zip(choices) {
            if choice.decision == Decision::Skip {
                continue;
            }
            let replace = if choice.decision == Decision::Replace {
                Some(row.conflict.ok_or(CHANGED)?)
            } else {
                None
            };
            let v = &mut e.version;
            if replace.is_none() {
                let original = v.data.name.clone();
                let mut n = 1;
                while tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM workspaces WHERE name_key=?)",
                        [v.data.name.to_lowercase()],
                        |r| r.get::<_, bool>(0),
                    )
                    .map_err(|_| DB)?
                {
                    let suffix = format!(" (import {n})");
                    v.data.name =
                        original.chars().take(80 - suffix.len()).collect::<String>() + &suffix;
                    n += 1;
                }
            }
            if foreign {
                v.image = None
            }
            let mut edits = choice.edits;
            let mut list = vec![];
            for (i, mut r) in v.resources.drain(..).enumerate() {
                if let Some(edit) = edits.remove(&i.to_string()) {
                    let Some(target) = edit else { continue };
                    if r.kind == resources::Kind::Website {
                        return Err(BAD);
                    }
                    r.target = target;
                    r.directory.clear();
                    r.new_window = false;
                    r.validate_for(cfg!(windows))?;
                } else if foreign && r.kind != resources::Kind::Website {
                    return Err("Relocate or omit foreign paths");
                }
                list.push(r);
            }
            if !edits.is_empty() {
                return Err(BAD);
            }
            v.resources = list;
            // parse validated the immutable source. Only picker substitutions
            // above can change targets. Avoid another URL pass under the writer.
            let item = v.write_validated(&tx, replace)?;
            remap.insert(e.id, item.id);
            // Replacing a destination must not activate the incoming configuration.
            tx.execute(
                "UPDATE automation SET spec=json_set(spec,'$.enabled',json('false')) WHERE owner=?",
                [item.id.to_string()],
            )
            .map_err(|_| DB)?;
            let mut known = HashSet::new();
            let mut q = tx
                .prepare("SELECT spec FROM automation WHERE owner=?")
                .map_err(|_| DB)?;
            for spec in q
                .query_map([item.id.to_string()], |r| r.get::<_, String>(0))
                .map_err(|_| DB)?
            {
                known.insert(spec.map_err(|_| DB)?);
            }
            for spec in &mut e.rules {
                spec.enabled = false;
                if known.insert(json(spec)?) {
                    schedule::save(&tx, None, item.id, spec, now)?
                }
            }
        }
        if settings {
            let s = self.settings.ok_or(BAD)?;
            let mut config = s.access;
            config.keys = config
                .keys
                .into_iter()
                .filter_map(|(a, k)| {
                    if !cfg!(target_os = "macos") && k.contains("Cmd") {
                        return None;
                    }
                    let key = if let Ok(id) = a.parse::<Uuid>() {
                        remap.get(&id)?.to_string()
                    } else {
                        a
                    };
                    Some((key, k))
                })
                .collect();
            config.switching.overrides = config
                .switching
                .overrides
                .into_iter()
                .filter_map(|(id, p)| Some((*remap.get(&id)?, p)))
                .collect();
            config.validate(&remap.values().copied().collect())?;
            activation::Preferences {
                config,
                recent: vec![],
            }
            .save(&tx)?;
            let mut limits = s.limits;
            // Import cannot grant checkpointing or write to a destination.
            let old = Options::read(&tx)?;
            limits.recovery = old.recovery;
            limits.minutes = old.minutes;
            limits.backups = old.backups;
            // A portable file cannot silently tighten an existing deletion policy.
            if tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM revisions) OR EXISTS(SELECT 1 FROM local_backups)",
                    [],
                    |r| r.get::<_, bool>(0),
                )
                .map_err(|_| DB)?
            {
                limits.days = limits.days.max(old.days);
                limits.mib = limits.mib.max(old.mib);
                limits.count = limits.count.max(old.count);
                limits.copies = limits.copies.max(old.copies);
            }
            for (key, value) in [
                ("theme", s.display.theme),
                ("view", s.display.view),
                ("sort", s.display.sort),
                ("protection", json(&limits)?),
            ] {
                tx.execute(
                    "INSERT OR REPLACE INTO preferences VALUES(?,?)",
                    params![key, value],
                )
                .map_err(|_| DB)?;
            }
        }
        tx.commit().map_err(|_| DB)?;
        Ok(remap.len())
    }
}
pub fn open(path: &Path) -> Result<Archive> {
    if !fs::symlink_metadata(path).map_err(|_| IO)?.is_file() {
        return Err(IO);
    }
    let f = fs::File::open(path).map_err(|_| IO)?;
    if !f.metadata().map_err(|_| IO)?.is_file() {
        return Err(IO);
    }
    let len = f.metadata().map_err(|_| IO)?.len();
    if len > MAX as u64 {
        return Err(LARGE);
    }
    let mut bytes = Vec::with_capacity(len as usize + 1);
    f.take(MAX as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| IO)?;
    let env = Archive::envelope(&bytes)?;
    drop(bytes);
    Archive::unpack(env)
}
#[cfg(test)]
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    Archive::parse(bytes)?;
    publish(path, bytes)
}
fn publish(path: &Path, bytes: &[u8]) -> Result<()> {
    publish_with(path, |file| file.write_all(bytes))
}
pub(super) fn publish_with(
    path: &Path,
    fill: impl FnOnce(&mut fs::File) -> std::io::Result<()>,
) -> Result<()> {
    if path.extension().is_none_or(|s| s != "wmb") {
        return Err("Choose a new .wmb file");
    }
    let mut file = tempfile::NamedTempFile::new_in(path.parent().ok_or(IO)?).map_err(|_| IO)?;
    fill(file.as_file_mut()).map_err(|_| IO)?;
    file.as_file().sync_all().map_err(|_| IO)?;
    file.persist_noclobber(path)
        .map_err(|_| "Choose an unused backup filename")?;
    // Flush the new directory entry before advancing retention. A failure
    // here leaves a complete, unregistered copy and the old backups intact.
    #[cfg(unix)]
    fs::File::open(path.parent().ok_or(IO)?)
        .and_then(|dir| dir.sync_all())
        .map_err(|_| IO)?;
    Ok(())
}

pub struct Job {
    folder: PathBuf,
    id: Uuid,
    stamp: i64,
    bytes: Vec<u8>,
    digest: String,
}
pub struct Plan {
    folder: PathBuf,
    batch: Batch,
    old: Option<(String, String)>,
}
impl Plan {
    pub fn prepare(db: &Connection) -> Result<Option<Self>> {
        if !Options::read(db)?.backups {
            return Ok(None);
        }
        let folder = folder(db)?.ok_or(IO)?;

        let old: Option<(String, String)> = db
            .query_row(
                "SELECT id,digest FROM local_backups WHERE folder=? ORDER BY rowid DESC LIMIT 1",
                [folder.to_str().ok_or(IO)?],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|_| DB)?;
        Ok(Some(Self {
            folder,
            old,
            batch: Batch::collect(db, None)?,
        }))
    }
    pub fn encode(self) -> Result<Option<Job>> {
        let Self { folder, batch, old } = self;
        validate_folder(&folder)?;
        let bytes = batch.encode()?;
        let digest = fingerprint(std::str::from_utf8(&bytes).map_err(|_| BAD)?);
        if let Some((id, previous)) = old {
            let key: Uuid = id.parse().map_err(|_| BAD)?;
            let path = folder.join(format!("Workspace-{key}.wmb"));
            if previous == digest
                && path.try_exists().map_err(|_| IO)?
                && matches_digest(&path, &digest)?
            {
                return Ok(None);
            }
        }
        Ok(Some(Job {
            folder,
            id: Uuid::new_v4(),
            stamp: workspace::now()?,
            bytes,
            digest,
        }))
    }
}
pub fn validate_folder(folder: &Path) -> Result<()> {
    if !folder.is_absolute() {
        return Err(IO);
    }
    #[cfg(windows)]
    if !crate::platform::fixed_drive(folder.to_str().ok_or(IO)?) {
        return Err(IO);
    }
    if !fs::symlink_metadata(folder).map_err(|_| IO)?.is_dir() {
        return Err(IO);
    }
    Ok(())
}
fn matches_digest(path: &Path, digest: &str) -> Result<bool> {
    use sha2::{Digest, Sha256};
    if !fs::symlink_metadata(path).map_err(|_| IO)?.is_file() {
        return Err(IO);
    }
    let mut file = fs::File::open(path).map_err(|_| IO)?.take(MAX as u64 + 1);
    let mut hash = Sha256::new();
    let mut buf = [0; 16384];
    loop {
        let n = file.read(&mut buf).map_err(|_| IO)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(file.limit() > 0 && crate::platform::hex_digest(&hash.finalize()) == digest)
}
impl Job {
    pub fn publish(self) -> Result<Published> {
        validate_folder(&self.folder)?;
        let path = self.folder.join(format!("Workspace-{}.wmb", self.id));
        publish(&path, &self.bytes)?;
        let size = self.bytes.len();
        drop(self.bytes);
        if !matches_digest(&path, &self.digest)? {
            return Err(IO);
        }
        Ok(Published {
            folder: self.folder,
            id: self.id,
            stamp: self.stamp,
            size,
            digest: self.digest,
        })
    }
}
// Only a successful publication and read-back can produce a registration.
// Keep file I/O and the large buffer outside the SQLite mutex.
pub struct Published {
    folder: PathBuf,
    id: Uuid,
    stamp: i64,
    size: usize,
    digest: String,
}
impl Published {
    pub fn register(self, db: &Connection) -> Result<()> {
        db.execute(
            "INSERT INTO local_backups VALUES(?,?,?,?,?)",
            params![
                self.id.to_string(),
                self.stamp,
                self.folder.to_str().ok_or(IO)?,
                self.size,
                self.digest
            ],
        )
        .map_err(|_| DB)?;
        Ok(())
    }
}
pub struct Expired {
    path: PathBuf,
    id: Uuid,
    digest: String,
}
pub fn expired(db: &Connection) -> Result<Vec<Expired>> {
    let settings = Options::read(db)?;
    if !settings.backups {
        return Ok(vec![]);
    }
    let folder = folder(db)?.ok_or(IO)?;
    let mut q = db
        .prepare(
            "SELECT id,digest FROM (
      SELECT id,stamp,digest,row_number() OVER w AS n,sum(bytes) OVER w AS used
      FROM local_backups WHERE folder=?1 WINDOW w AS (ORDER BY rowid DESC)
    ) WHERE n>1 AND (n>?2 OR used>?3 OR stamp<?4)",
        )
        .map_err(|_| DB)?;
    let rows = q
        .query_map(
            params![
                folder.to_str().ok_or(IO)?,
                settings.copies,
                i64::from(settings.mib) * 1048576,
                workspace::now()? - i64::from(settings.days) * 86400000
            ],
            |r| Ok((r.get::<_, String>(0)?, r.get(1)?)),
        )
        .map_err(|_| DB)?;
    rows.map(|row| {
        let (id, digest) = row.map_err(|_| DB)?;
        let id: Uuid = id.parse().map_err(|_| BAD)?;
        Ok(Expired {
            path: folder.join(format!("Workspace-{id}.wmb")),
            id,
            digest,
        })
    })
    .collect()
}
impl Expired {
    pub fn remove(self) -> Result<String> {
        validate_folder(self.path.parent().ok_or(IO)?)?;
        if self.path.try_exists().map_err(|_| IO)? {
            if !matches_digest(&self.path, &self.digest)? {
                return Err("Backup changed outside Workspace Manager");
            }
            fs::remove_file(self.path).map_err(|_| IO)?;
        }
        Ok(self.id.to_string())
    }
}
