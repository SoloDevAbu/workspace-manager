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
        1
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
