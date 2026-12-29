use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, &'static str>;
const STORAGE: &str = "Storage unavailable";
const INVALID: &str = "Invalid workspace";
const TAKEN: &str = "Name already in use";
const MISSING: &str = "Workspace no longer exists";

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub name: String,
    pub description: String,
    pub icon: String,
    pub color: String,
    pub favorite: bool,
}

impl Draft {
    pub(crate) fn validate(mut self) -> Result<Self> {
        self.name = self.name.trim().into();
        self.description = self.description.trim().into();
        if self.name.is_empty()
            || self.name.chars().count() > 80
            || self.name.chars().any(char::is_control)
            || self.description.chars().count() > 500
            || self
                .description
                .chars()
                .any(|c| c.is_control() && c != '\n')
            || !matches!(
                self.icon.as_str(),
                "Folder" | "Code" | "Book" | "Music" | "Briefcase" | "Palette"
            )
            || !matches!(
                self.color.as_str(),
                "Violet" | "Blue" | "Teal" | "Amber" | "Rose" | "Slate"
            )
        {
            return Err(INVALID);
        }
        Ok(self)
    }
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Workspace {
    pub id: Uuid,
    #[serde(flatten)]
    pub data: Draft,
    pub created: i64,
    pub modified: i64,
    pub layout: Option<crate::capture::Summary>,
    pub resources: usize,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Change {
    Create { data: Draft },
    Edit { id: Uuid, data: Draft },
    Duplicate { id: Uuid },
    Favorite { id: Uuid, value: bool },
    Delete { id: Uuid },
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub theme: String,
    pub view: String,
    pub sort: String,
}

impl Preferences {
    pub(crate) fn valid(&self) -> bool {
        matches!(self.theme.as_str(), "System" | "Light" | "Dark")
            && matches!(self.view.as_str(), "Grid" | "List")
            && matches!(self.sort.as_str(), "Name" | "Created" | "Modified")
    }
    pub fn save(&self, db: &mut Connection) -> Result<()> {
        if !self.valid() {
            return Err("Invalid preferences");
        }
        let tx = db.transaction().map_err(|_| STORAGE)?;
        for (key, value) in [
            ("theme", &self.theme),
            ("view", &self.view),
            ("sort", &self.sort),
        ] {
            tx.execute("INSERT INTO preferences(key,value) VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![key,value]).map_err(|_|STORAGE)?;
        }
        tx.commit().map_err(|_| STORAGE)
    }
}

#[derive(Serialize)]
pub struct Dashboard {
    pub guided: bool,
    pub items: Vec<Workspace>,
    pub prefs: Preferences,
}

fn read(row: &Row) -> rusqlite::Result<Workspace> {
    let id: String = row.get(0)?;
    Ok(Workspace {
        id: id.parse().map_err(|_| rusqlite::Error::InvalidQuery)?,
        data: Draft {
            name: row.get(1)?,
            description: row.get(2)?,
            icon: row.get(3)?,
            color: row.get(4)?,
            favorite: row.get(5)?,
        }
        .validate()
        .map_err(|_| rusqlite::Error::InvalidQuery)?,
        created: row.get(6)?,
        modified: row.get(7)?,
        resources: row.get(12)?,
        layout: match row.get::<_, Option<String>>(8)? {
            Some(key) => Some(crate::capture::Summary {
                id: key.parse().map_err(|_| rusqlite::Error::InvalidQuery)?,
                captured: row.get(9)?,
                apps: row.get(10)?,
                windows: row.get(11)?,
            }),
            None => None,
        },
    })
}
const SELECT: &str =
    "SELECT id,name,description,icon,color,favorite,created,modified,snapshot,captured,apps,windows, coalesce(total,0) FROM workspaces LEFT JOIN resource_lists ON owner=id LEFT JOIN snapshots ON workspace=id";

pub fn load(db: &Connection) -> Result<Dashboard> {
    let mut guided = false;
    let mut prefs = Preferences {
        theme: "System".into(),
        view: "Grid".into(),
        sort: "Modified".into(),
    };
    let mut statement = db
        .prepare("SELECT key,value FROM preferences WHERE key IN ('theme','view','sort','guided')")
        .map_err(|_| STORAGE)?;
    let mut rows = statement.query([]).map_err(|_| STORAGE)?;
    while let Some(row) = rows.next().map_err(|_| STORAGE)? {
        let key: String = row.get(0).map_err(|_| STORAGE)?;
        let value: String = row.get(1).map_err(|_| STORAGE)?;
        match key.as_str() {
            "theme" => {
                prefs.theme = match value.as_str() {
                    "light" => "Light".into(),
                    "dark" => "Dark".into(),
                    _ => value,
                }
            }
            "guided" => guided = value == "1",
            "view" => prefs.view = value,
            _ => prefs.sort = value,
        }
    }
    if !prefs.valid() {
        return Err("Invalid preferences");
    }
    let mut statement = db.prepare(SELECT).map_err(|_| STORAGE)?;
    let items = statement
        .query_map([], read)
        .map_err(|_| STORAGE)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|_| STORAGE)?;
    Ok(Dashboard {
        items,
        prefs,
        guided,
    })
}

pub fn apply(db: &mut Connection, change: Change) -> Result<Option<Workspace>> {
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|_| STORAGE)?;
    let result = apply_in(&tx, change)?;
    tx.commit().map_err(|_| STORAGE)?;
    Ok(result)
}
pub(crate) fn now() -> Result<i64> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| STORAGE)?
        .as_millis() as i64;
    Ok(now)
}
pub(crate) fn existing(tx: &Connection, id: Uuid) -> Result<Workspace> {
    tx.query_row(&format!("{SELECT} WHERE id=?1"), [id.to_string()], read)
        .map_err(|e| {
            if matches!(e, rusqlite::Error::QueryReturnedNoRows) {
                MISSING
            } else {
                STORAGE
            }
        })
}
pub(crate) fn apply_in(tx: &Connection, change: Change) -> Result<Option<Workspace>> {
    use Change::*;
    let now = now()?;
    let existing = |id| existing(tx, id);
    let mut duplicate = None;
    let taken = |name: &str, id: Uuid| {
        tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM workspaces WHERE name_key=? AND id<>?)",
            params![name.to_lowercase(), id.to_string()],
            |r| r.get::<_, bool>(0),
        )
        .map_err(|_| STORAGE)
    };
    let new = |data| Workspace {
        id: Uuid::new_v4(),
        data,
        created: now,
        modified: now,
        layout: None,
        resources: 0,
    };
    let mut item = match change {
        Delete { id } => {
            if tx
                .execute("DELETE FROM workspaces WHERE id=?", [id.to_string()])
                .map_err(|_| STORAGE)?
                == 0
            {
                return Err(MISSING);
            }
            return Ok(None);
        }
        Create { data } => new(data.validate()?),
        Duplicate { id } => {
            duplicate = Some(id);
            let source = existing(id)?.data;
            let mut copy = new(source.clone());
            for index in 1.. {
                let suffix = if index == 1 {
                    " (copy)".to_owned()
                } else {
                    format!(" (copy {index})")
                };
                copy.data.name = source
                    .name
                    .chars()
                    .take(80 - suffix.len())
                    .collect::<String>()
                    + &suffix;
                if !taken(&copy.data.name, copy.id)? {
                    break;
                }
            }
            copy
        }
        Edit { id, data } => Workspace {
            data: data.validate()?,
            ..existing(id)?
        },
        Favorite { id, value } => {
            let mut item = existing(id)?;
            item.data.favorite = value;
            item
        }
    };
    if taken(&item.data.name, item.id)? {
        return Err(TAKEN);
    }
    item.modified = now.max(item.modified);
    let d = &item.data;
    tx.execute("INSERT INTO workspaces(id,name,name_key,description,icon,color,favorite,created,modified)
 VALUES (?,?,?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET name=excluded.name,name_key=excluded.name_key,
 description=excluded.description,icon=excluded.icon,color=excluded.color,favorite=excluded.favorite,modified=excluded.modified",
 params![item.id.to_string(),d.name,d.name.to_lowercase(),d.description,d.icon,d.color,d.favorite,item.created,item.modified]).map_err(|_|STORAGE)?;
    if let Some(id) = duplicate {
        crate::capture::duplicate(tx, id, item.id)?;
        copy_resources(tx, id, item.id)?;
        item = existing(item.id)?;
    }
    Ok(Some(item))
}

pub(crate) fn touch(db: &Connection, id: Uuid) -> Result<Workspace> {
    db.execute(
        "UPDATE workspaces SET modified=max(modified+1,?) WHERE id=?",
        params![now()?, id.to_string()],
    )
    .map_err(|_| STORAGE)?;
    existing(db, id)
}

pub(crate) fn copy_resources(tx: &Connection, id: Uuid, dest: Uuid) -> Result<()> {
    tx.execute(
        "INSERT INTO resource_lists(owner,body) SELECT ?,body FROM resource_lists WHERE owner=?",
        params![dest.to_string(), id.to_string()],
    )
    .map_err(|_| STORAGE)?;
    Ok(())
}

// Installation-specific. Do not copy the first-run choice in portable archives.
pub fn dismiss_guide(db: &Connection) -> Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO preferences(key,value) VALUES('guided','1')",
        [],
    )
    .map_err(|_| STORAGE)?;
    Ok(())
}

#[test]
fn guide_completion_is_independent_of_appearance() {
    let mut db = crate::database::initialize(":memory:".as_ref()).unwrap();
    let original = load(&db).unwrap();
    assert!(!original.guided);
    dismiss_guide(&db).unwrap();
    let writes = db.total_changes();
    dismiss_guide(&db).unwrap();
    assert_eq!(writes, db.total_changes());
    original.prefs.save(&mut db).unwrap();
    assert!(load(&db).unwrap().guided);
}
