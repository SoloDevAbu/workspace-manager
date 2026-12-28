use rusqlite::{Connection, Result, TransactionBehavior};
use std::path::Path;

const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001.sql"),
    include_str!("../migrations/002.sql"),
    include_str!("../migrations/003.sql"),
    include_str!("../migrations/004.sql"),
    include_str!("../migrations/005.sql"),
    include_str!("../migrations/006.sql"),
];

pub fn initialize(path: &Path) -> Result<Connection> {
    let mut db = Connection::open(path)?;
    db.pragma_update(None, "foreign_keys", true)?;
    // Current installations need no writer reservation. Recheck under the
    // immediate lock before applying any pending migrations.
    let version: usize = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version == MIGRATIONS.len() {
        return Ok(db);
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current: usize = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let pending = MIGRATIONS
        .get(current..)
        .ok_or(rusqlite::Error::InvalidQuery)?;
    for sql in pending {
        tx.execute_batch(sql)?;
    }
    if !pending.is_empty() {
        tx.pragma_update(None, "user_version", MIGRATIONS.len())?;
    }
    tx.commit()?;
    Ok(db)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn current_schema_opens_during_a_reserved_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db");
        let mut writer = initialize(&path).unwrap();
        let _reserved = writer
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        let reader = initialize(&path).unwrap();
        assert!(crate::workspace::load(&reader).unwrap().items.is_empty());
    }
    #[test]
    fn initializes_in_memory() {
        initialize(Path::new(":memory:")).unwrap();
    }
}
