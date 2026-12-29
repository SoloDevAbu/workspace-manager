use super::*;
#[derive(Serialize, Default)]
pub struct State {
    pub active: Option<Uuid>,
    pub pending: Option<Uuid>,
    pub stamp: Option<i64>,
    pub live: Option<i64>,
}
pub fn state(db: &Connection) -> Result<State> {
    let (active, pending, stamp, live): (Option<String>, Option<String>, _, _) = db
        .query_row(
            "SELECT active,p.id,p.stamp,l.stamp FROM recovery
        LEFT JOIN checkpoints p ON p.slot='pending' LEFT JOIN checkpoints l ON l.slot='live'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .map_err(|_| DB)?;
    Ok(State {
        active: active.map(|s| s.parse()).transpose().map_err(|_| BAD)?,
        pending: pending.map(|s| s.parse()).transpose().map_err(|_| BAD)?,
        stamp,
        live,
    })
}
pub fn begin(db: &mut Connection) -> Result<bool> {
    if !Options::read(db)?.recovery {
        return Ok(false);
    }
    let tx = db.transaction().map_err(|_| DB)?;
    let dirty = tx
        .query_row("SELECT dirty FROM recovery", [], |r| r.get::<_, bool>(0))
        .map_err(|_| DB)?;
    if dirty {
        tx.execute(
            "UPDATE OR REPLACE checkpoints SET slot='pending' WHERE slot='live'",
            [],
        )
        .map_err(|_| DB)?;
    }
    tx.execute("UPDATE recovery SET dirty=1", [])
        .map_err(|_| DB)?;
    let s = state(&tx)?;
    tx.commit().map_err(|_| DB)?;
    Ok(dirty && (s.active.is_some() || s.pending.is_some()))
}
pub fn clean(db: &mut Connection) -> Result<()> {
    let tx = db.transaction().map_err(|_| DB)?;
    tx.execute_batch(
        "UPDATE recovery SET dirty=0 WHERE dirty=1;UPDATE OR REPLACE checkpoints SET slot='pending' WHERE slot='live'",
    )
    .map_err(|_| DB)?;
    tx.commit().map_err(|_| DB)
}
pub fn remember(db: &Connection, id: Uuid) -> Result<()> {
    db.execute(
        "UPDATE recovery SET active=?1 WHERE dirty=1 AND active IS NOT ?1",
        [id.to_string()],
    )
    .map_err(|_| DB)?;
    Ok(())
}
pub fn project(report: Report) -> Result<Image> {
    if report.access == Access::Limited
        || report.issues.contains(&Issue::Displays)
        || report.issues.contains(&Issue::Timeout)
        || report.apps.len() > 4096
        || report.displays.is_empty()
        || report.apps.iter().map(|a| a.windows.len()).sum::<usize>() > 4096
    {
        return Err("Incomplete checkpoint");
    }
    let s = Session::new(report)?;
    let selection: Vec<_> = s
        .report
        .apps
        .iter()
        .enumerate()
        .filter(|(_, a)| !a.windows.is_empty())
        .map(|(app, a)| Selection {
            app,
            windows: (0..a.windows.len()).collect(),
        })
        .collect();
    let (layout, paths) = s.project(&selection)?;
    let i = Image {
        layout,
        paths,
        captured: s.captured,
    };
    i.validate()?;
    Ok(i)
}
pub fn record(db: &Connection, i: Image) -> Result<bool> {
    let settings = Options::read(db)?;
    if !settings.recovery || settings.minutes == 0 {
        return Ok(false);
    }
    let digest = i.signature()?;
    let old: Option<String> = db
        .query_row(
            "SELECT digest FROM checkpoints WHERE slot='live'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|_| DB)?;
    if old.as_ref() == Some(&digest) {
        return Ok(false);
    }
    let n = db
        .execute(
            "INSERT OR REPLACE INTO checkpoints SELECT 'live',?,?,?,? FROM recovery WHERE dirty=1",
            params![Uuid::new_v4().to_string(), i.captured, digest, json(&i)?],
        )
        .map_err(|_| DB)?;
    Ok(n == 1)
}
fn read(db: &Connection, key: Uuid) -> Result<Image> {
    let (s, digest): (String, String) = db
        .query_row(
            "SELECT body,digest FROM checkpoints WHERE slot='pending' AND id=?",
            [key.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| CHANGED)?;
    let i: Image = decode(&s)?;
    i.validate()?;
    if digest != i.signature()? {
        return Err(BAD);
    }
    Ok(i)
}
pub fn preview(db: &Connection, key: Uuid) -> Result<Layout> {
    Ok(read(db, key)?.layout)
}
pub fn resolve(db: &Connection, discard: bool, held: bool) -> Result<()> {
    if discard {
        db.execute_batch(
            "DELETE FROM checkpoints WHERE slot='pending'; UPDATE recovery SET active=NULL",
        )
        .map_err(|_| DB)?;
    }
    if !held {
        return Ok(());
    }
    // No catch-up backlog may race a recovery decision.
    db.execute(
        "UPDATE automation SET since=max(since,?)",
        [workspace::now()? / 1000],
    )
    .map_err(|_| DB)?;
    Ok(())
}
pub fn recover(
    db: &mut Connection,
    key: Uuid,
    selection: Vec<Uuid>,
    name: String,
    held: bool,
) -> Result<Workspace> {
    let tx = db.transaction().map_err(|_| DB)?;
    let mut image = read(&tx, key)?;
    let mut ids = HashSet::new();
    if selection.is_empty() || selection.len() > 4096 || !selection.iter().all(|id| ids.insert(*id))
    {
        return Err(INVALID);
    }
    image.layout.apps.retain_mut(|a| {
        a.windows.retain(|w| ids.remove(&w.id));
        if a.windows.is_empty() {
            image.paths.remove(&a.id);
            false
        } else {
            true
        }
    });
    if !ids.is_empty() {
        return Err(INVALID);
    }
    let v = Version {
        image: Some(image),
        data: Draft {
            name,
            description: String::new(),
            icon: "Folder".into(),
            color: "Violet".into(),
            favorite: false,
        },
        resources: vec![],
    };
    let w = v.write(&tx, None)?;
    tx.execute("DELETE FROM checkpoints WHERE slot='pending'", [])
        .map_err(|_| DB)?;
    resolve(&tx, false, held)?;
    tx.commit().map_err(|_| DB)?;
    Ok(w)
}
