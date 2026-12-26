//! A patch can address saved placements only. No launch or live monitor fields.
use super::*;

const CHANGED: &str = "Layout changed. Reopen workspace details.";
const INVALID_EDIT: &str = "Invalid or unsupported placement";
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub id: Uuid,
    pub display: Uuid,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn patch(layout: &mut Layout, edits: Vec<Edit>) -> Result<()> {
    if edits.len() > 4096 {
        return Err(INVALID_EDIT);
    }
    let mut placements: HashMap<_, _> = layout
        .apps
        .iter_mut()
        .flat_map(|a| &mut a.windows)
        .map(|w| (w.id, w))
        .collect();
    for e in edits {
        let w = placements.remove(&e.id).ok_or(INVALID_EDIT)?;
        let original = w.bounds.ok_or(INVALID_EDIT)?;
        let d = layout
            .displays
            .iter()
            .find(|d| d.id == e.display)
            .ok_or(INVALID_EDIT)?;
        let area = d.work.unwrap_or(d.bounds);
        let r = Rect {
            x: e.x,
            y: e.y,
            width: e.width,
            height: e.height,
        };
        if w.state != Some(State::Normal)
            || r.valid().is_none()
            || r.width < 120_f64.min(original.width)
            || r.height < 80_f64.min(original.height)
            || r.x.abs() > 1_000_000.
            || r.y.abs() > 1_000_000.
            || [area, d.bounds].iter().any(|a| {
                r.x < a.x
                    || r.y < a.y
                    || r.x + r.width > a.x + a.width
                    || r.y + r.height > a.y + a.height
            })
        {
            return Err(INVALID_EDIT);
        }
        w.display = Some(e.display);
        w.bounds = Some(r);
    }
    Ok(())
}

pub fn save(
    db: &mut Connection,
    id: Uuid,
    key: Uuid,
    edits: Vec<Edit>,
    name: Option<String>,
) -> Result<Workspace> {
    save_for(db, id, key, edits, name, Native.name())
}
pub(super) fn save_for(
    db: &mut Connection,
    id: Uuid,
    key: Uuid,
    edits: Vec<Edit>,
    name: Option<String>,
    os: &str,
) -> Result<Workspace> {
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| STORAGE)?;
    let source = workspace::existing(&tx, id)?;
    let header = source.layout.filter(|s| s.id == key).ok_or(CHANGED)?;
    if edits.is_empty() && name.is_none() {
        return Err("No layout changes");
    }
    let mut snapshot = restore::read_for(&tx, key, os)?;
    if snapshot.owner != id {
        return Err(CHANGED);
    }
    patch(&mut snapshot.layout, edits)?;
    let body = serde_json::to_string(&snapshot.layout).map_err(|_| STORAGE)?;
    if body.len() > 16777216 {
        return Err(STORAGE);
    }
    let dest = if let Some(name) = name {
        let item = workspace::apply_in(
            &tx,
            Change::Create {
                data: Draft {
                    name,
                    ..source.data
                },
            },
        )?
        .ok_or(STORAGE)?;
        workspace::copy_resources(&tx, id, item.id)?;
        item.id
    } else {
        id
    };
    // Rotate the snapshot UUID on each save. Existing approvals and live
    // mapping revisions cover the previous UUID and cannot authorize this edit.
    let next = Uuid::new_v4().to_string();
    let private: String = tx
        .query_row(
            "SELECT locators FROM layouts WHERE snapshot=?",
            [key.to_string()],
            |r| r.get(0),
        )
        .map_err(|_| STORAGE)?;
    if dest == id {
        remove(&tx, id, key)?;
    }
    tx.execute(
        "INSERT INTO snapshots VALUES(?,?,?,?,?)",
        params![
            dest.to_string(),
            next,
            header.captured,
            header.apps,
            header.windows
        ],
    )
    .map_err(|_| STORAGE)?;
    tx.execute(
        "INSERT INTO layouts VALUES(?,1,?,?)",
        params![next, body, private],
    )
    .map_err(|_| STORAGE)?;
    let result = workspace::touch(&tx, dest)?;
    tx.commit().map_err(|_| STORAGE)?;
    Ok(result)
}
