//! Dashboard miniatures. Snapshot IDs rotate on every edit, so a card can
//! cache the projected geometry without tracking changes to the live desktop.
use super::*;
use rusqlite::OptionalExtension;

type Box2D = [u8; 4];
#[derive(Serialize)]
pub struct Drawing(Vec<Box2D>, Vec<Box2D>);

pub struct Batch(Vec<Option<String>>);
pub fn read(db: &Connection, keys: &[Uuid]) -> Result<Batch> {
    if keys.len() > 12 || keys.iter().any(Uuid::is_nil) {
        return Err("Invalid preview request");
    }
    // Skip unusually large layouts. Their exact counts and full details are
    // still available. Never read private locators or fetch display inventory.
    let mut query = db
        .prepare_cached(
            "SELECT body FROM layouts WHERE snapshot=? AND version=1 AND octet_length(body)<=524288",
        )
        .map_err(|_| STORAGE)?;
    keys.iter()
        .map(|id| {
            query
                .query_row([id.to_string()], |r| r.get(0))
                .optional()
                .map_err(|_| STORAGE)
        })
        .collect::<Result<_>>()
        .map(Batch)
}
impl Batch {
    // Run after releasing the connection. A missing or damaged snapshot
    // should not prevent its neighbors from rendering.
    pub fn draw(self) -> Vec<Option<Drawing>> {
        self.0
            .into_iter()
            .map(|row| draw(row.as_deref()?))
            .collect()
    }
}

#[derive(Deserialize)]
struct Geometry {
    displays: Vec<Bounds>,
    apps: Vec<Group>,
}
#[derive(Deserialize)]
struct Group {
    windows: Vec<Bounds>,
}
#[derive(Deserialize)]
struct Bounds {
    bounds: Option<Rect>,
}

fn draw(row: &str) -> Option<Drawing> {
    let g: Geometry = serde_json::from_str(row).ok()?;
    if !(1..=16).contains(&g.displays.len()) {
        return None;
    }
    let screens = g
        .displays
        .into_iter()
        .map(|s| s.bounds?.valid())
        .collect::<Option<Vec<_>>>()?;
    let (mut left, mut top) = (f64::INFINITY, f64::INFINITY);
    let (mut right, mut bottom) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for s in &screens {
        left = left.min(s.x);
        top = top.min(s.y);
        right = right.max(s.x + s.width);
        bottom = bottom.max(s.y + s.height);
    }
    // Fit the whole desktop once in the card's 240 by 100 viewBox. Quantize
    // only at the final step so adjacent displays share a common edge.
    let scale = (236. / (right - left)).min(96. / (bottom - top));
    let x = |v: f64| (120. + (v - (left + right) / 2.) * scale).round() as u8;
    let y = |v: f64| (50. + (v - (top + bottom) / 2.) * scale).round() as u8;
    let project = |r: Rect| {
        let (a, b) = (x(r.x), y(r.y));
        let w = x(r.x + r.width).saturating_sub(a);
        let h = y(r.y + r.height).saturating_sub(b);
        (w > 4 && h > 4).then(|| [a + 1, b + 1, w - 2, h - 2])
    };
    let frames = screens
        .iter()
        .copied()
        .map(project)
        .collect::<Option<_>>()?;
    let mut windows = vec![];
    for w in g
        .apps
        .into_iter()
        .flat_map(|a| a.windows)
        .filter_map(|w| w.bounds?.valid())
    {
        for s in &screens {
            let a = s.x.max(w.x);
            let b = s.y.max(w.y);
            let clipped = Rect {
                x: a,
                y: b,
                width: (s.x + s.width).min(w.x + w.width) - a,
                height: (s.y + s.height).min(w.y + w.height) - b,
            };
            if let Some(rect) = project(clipped) {
                if !windows.contains(&rect) {
                    windows.push(rect);
                }
            }
        }
        if windows.len() >= 24 {
            windows.truncate(24);
            break;
        }
    }
    windows.sort_by_key(|r| std::cmp::Reverse(u16::from(r[2]) * u16::from(r[3])));
    Some(Drawing(frames, windows))
}

#[test]
fn previews_are_bounded_geometry_only_and_ignore_stale_keys() {
    let mut db = crate::database::initialize(":memory:".as_ref()).unwrap();
    let mut s = Session::new(super::tests::fixture(3)).unwrap();
    let w = s
        .save(
            &mut db,
            s.token,
            &[Selection {
                app: 0,
                windows: vec![0, 1, 2],
            }],
            Target::New("Desk".into()),
        )
        .unwrap();
    let id = w.layout.unwrap().id;
    let rows = read(&db, &[Uuid::new_v4(), id]).unwrap().draw();
    assert!(rows[0].is_none());
    // Two stacked windows on the negative-coordinate monitor, one unknown.
    let drawing = rows[1].as_ref().unwrap();
    assert_eq!(drawing.0.len(), 2);
    assert_eq!(drawing.1, [drawing.0[1]]);
    assert!(drawing.0[1][0] < drawing.0[0][0]);
    assert!(!serde_json::to_string(drawing).unwrap().contains("Editor"));
    assert!(read(&db, &[id; 13]).is_err());
    assert!(read(&db, &[Uuid::nil()]).is_err());
    clear(&mut db, w.id, id).unwrap();
    assert!(read(&db, &[id]).unwrap().draw()[0].is_none());
}

#[test]
fn projection_clips_spanning_windows_and_limits_dense_drawings() {
    use serde_json::json;
    let bounds = |x, w| json!({"bounds": {"x":x, "y":0, "width":w, "height":900}});
    let project = |windows: Vec<serde_json::Value>| {
        draw(
            &json!({
                "displays": [bounds(-1600,1600), bounds(0,1600)],
                "apps": [{"windows":windows}]
            })
            .to_string(),
        )
        .unwrap()
    };
    let split = project(vec![bounds(-800, 1600), bounds(4000, 120)]);
    assert_eq!(split.1.len(), 2);
    for (window, screen) in split.1.iter().zip(split.0.iter()) {
        assert!(window[0] >= screen[0] && window[0] + window[2] <= screen[0] + screen[2]);
        assert_eq!(window[2], 57);
    }
    let dense = project((0..50).map(|i| bounds(i * 26, 200)).collect());
    assert_eq!(dense.1.len(), 24);
    assert!(draw(r#"{"displays":[],"apps":[]}"#).is_none());
}
