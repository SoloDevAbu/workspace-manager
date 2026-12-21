use rusqlite::Connection;
use std::time::Instant;
use workspace_manager::{
    database::initialize,
    workspace::{apply, load, Change::*, Draft, Preferences},
};

fn draft(name: &str) -> Draft {
    Draft {
        name: name.into(),
        description: "A 'quoted' note".into(),
        icon: "Code".into(),
        color: "Blue".into(),
        favorite: false,
    }
}

#[test]
fn upgrade_preserves_preferences_and_rolls_back_failed_schema() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("store");
    let original = Connection::open(&path).unwrap();
    original
        .execute_batch(include_str!("../migrations/001.sql"))
        .unwrap();
    original.execute_batch("PRAGMA user_version=1; INSERT INTO preferences VALUES('theme','dark'),('extra','keep'); CREATE TABLE workspaces(id TEXT);").unwrap();
    assert!(initialize(&path).is_err());
    assert_eq!(
        original
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    original.execute_batch("DROP TABLE workspaces").unwrap();
    let mut db = initialize(&path).unwrap();
    assert_eq!(load(&db).unwrap().prefs.theme, "Dark");
    let prefs = Preferences {
        theme: "Light".into(),
        view: "List".into(),
        sort: "Name".into(),
    };
    prefs.save(&mut db).unwrap();
    let item = apply(
        &mut db,
        Create {
            data: draft("  Editor  "),
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(item.data.name, "Editor");
    let copy = apply(&mut db, Duplicate { id: item.id }).unwrap().unwrap();
    assert_ne!(item.id, copy.id);
    assert_eq!(copy.data.name, "Editor (copy)");
    let second = apply(&mut db, Duplicate { id: item.id }).unwrap().unwrap();
    assert_eq!(second.data.name, "Editor (copy 2)");
    apply(&mut db, Delete { id: second.id }).unwrap();
    let edited = apply(
        &mut db,
        Edit {
            id: item.id,
            data: draft("Updated"),
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(item.created, edited.created);
    assert!(edited.modified >= item.modified);
    let starred = apply(
        &mut db,
        Favorite {
            id: item.id,
            value: true,
        },
    )
    .unwrap()
    .unwrap();
    assert!(starred.data.favorite);
    drop(db);
    drop(original);
    let mut db = initialize(&path).unwrap();
    let state = load(&db).unwrap();
    assert_eq!(state.prefs, prefs);
    assert_eq!(state.items.len(), 2);
    assert!(state.items.contains(&starred) && state.items.contains(&copy));
    assert_eq!(
        db.query_row("SELECT value FROM preferences WHERE key='extra'", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "keep"
    );
    apply(&mut db, Delete { id: item.id }).unwrap();
    assert!(apply(&mut db, Delete { id: item.id }).is_err());
    assert_eq!(load(&db).unwrap().items, vec![copy]);
}

#[test]
fn rejects_invalid_data_without_changes() {
    let mut db = initialize(":memory:".as_ref()).unwrap();
    let a = apply(
        &mut db,
        Create {
            data: draft("Editor"),
        },
    )
    .unwrap()
    .unwrap();
    for data in [
        draft(" EDITOR "),
        draft(" "),
        draft("a\nb"),
        draft(&"x".repeat(81)),
        Draft {
            description: "x".repeat(501),
            ..draft("b")
        },
        Draft {
            color: "red".into(),
            ..draft("b")
        },
        Draft {
            icon: "unknown".into(),
            ..draft("b")
        },
    ] {
        assert!(apply(&mut db, Create { data }).is_err());
    }
    assert!(apply(
        &mut db,
        Edit {
            id: a.id,
            data: draft("")
        }
    )
    .is_err());
    assert!(Preferences {
        theme: "Dark".into(),
        sort: "bad".into(),
        view: "Grid".into()
    }
    .save(&mut db)
    .is_err());
    let state = load(&db).unwrap();
    assert_eq!(state.prefs.theme, "System");
    assert_eq!(state.items, vec![a]);
}

#[test]
fn scale() {
    let mut db = initialize(":memory:".as_ref()).unwrap();
    let mut count = 0;
    for size in [100, 1000] {
        let start = Instant::now();
        for i in count..size {
            apply(
                &mut db,
                Create {
                    data: draft(&format!("Project {i}")),
                },
            )
            .unwrap();
        }
        let setup = start.elapsed();
        let start = Instant::now();
        let items = load(&db).unwrap().items;
        assert_eq!(items.len(), size);
        let read = start.elapsed();
        let start = Instant::now();
        for w in &items[..50] {
            let copy = apply(&mut db, Duplicate { id: w.id }).unwrap().unwrap();
            apply(
                &mut db,
                Favorite {
                    id: copy.id,
                    value: true,
                },
            )
            .unwrap();
            apply(&mut db, Delete { id: copy.id }).unwrap();
        }
        let ops = start.elapsed();
        println!("{size} rows: insert {} {setup:?}, load {read:?}, 50 duplicate/favorite/delete cycles {ops:?}",size-count);
        assert!(read.as_secs() < 2 && ops.as_secs() < 5);
        count = size;
    }
}
