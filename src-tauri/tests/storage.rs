use rusqlite::Connection;
use workspace_manager::database::initialize;

#[test]
fn reopening_preserves_data_and_refuses_downgrades() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("db");
    initialize(&path).unwrap();
    let db = Connection::open(&path).unwrap();
    assert_eq!(
        db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        6
    );
    db.execute_batch("INSERT INTO preferences VALUES ('theme','dark')")
        .unwrap();
    initialize(&path).unwrap();
    assert_eq!(
        db.query_row("SELECT value FROM preferences WHERE key='theme'", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "dark"
    );
    db.execute_batch("PRAGMA user_version=999").unwrap();
    assert!(initialize(&path).is_err());
    assert_eq!(
        db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        999
    );
}

#[test]
fn upgrade_from_automation_preserves_rules_and_starts_opted_out() {
    use workspace_manager::capture::protection::{list, Options};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("phase10");
    let db = Connection::open(&path).unwrap();
    for migration in [
        include_str!("../migrations/001.sql"),
        include_str!("../migrations/002.sql"),
        include_str!("../migrations/003.sql"),
        include_str!("../migrations/004.sql"),
        include_str!("../migrations/005.sql"),
    ] {
        db.execute_batch(migration).unwrap();
    }
    db.pragma_update(None, "user_version", 5).unwrap();
    let id = uuid::Uuid::new_v4();
    db.execute(
        "INSERT INTO workspaces VALUES(?,'Desk','desk','','Code','Blue',0,1,1)",
        [id.to_string()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO automation(id,owner,spec,since,claimed) VALUES(?,?,'{}',1,3)",
        [uuid::Uuid::new_v4().to_string(), id.to_string()],
    )
    .unwrap();
    drop(db);
    let db = initialize(&path).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT claimed FROM automation WHERE owner=?",
            [id.to_string()],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        3
    );
    assert!(list(&db, id).unwrap().is_empty());
    assert!(Options::read(&db).unwrap() == Options::default());
}
