use rusqlite::{Connection, Result, TransactionBehavior};
use std::path::Path;

const MIGRATIONS: &[&str] = &[include_str!("../migrations/001.sql")];

pub fn initialize(path: &Path) -> Result<()> {
    let mut db = Connection::open(path)?;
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
    tx.commit()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn initializes_in_memory() {
        initialize(Path::new(":memory:")).unwrap();
    }
}
