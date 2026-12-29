use rusqlite::{config::DbConfig, Connection, OpenFlags, Result, TransactionBehavior};
use std::path::Path;

const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001.sql"),
    include_str!("../migrations/002.sql"),
    include_str!("../migrations/003.sql"),
    include_str!("../migrations/004.sql"),
    include_str!("../migrations/005.sql"),
    include_str!("../migrations/006.sql"),
];

/// Keep the database, its journal and any sidecars in a private application directory.
pub fn local_path(dir: &Path) -> std::io::Result<std::path::PathBuf> {
    use std::fs;
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(dir)?;
    let meta = dir.symlink_metadata()?;
    if !meta.is_dir() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
    }
    Ok(dir.join("local.sqlite"))
}

pub fn initialize(path: &Path) -> Result<Connection> {
    // App paths are literal. Do not interpret a file: URI or follow a replacement link.
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    // macOS temporary directories can be under /var → /private/var.
    // Resolve only the enclosing directory, never the database file.
    #[cfg(unix)]
    let resolved;
    #[cfg(unix)]
    let path = match (path.parent(), path.file_name()) {
        (Some(dir), Some(name)) if dir.is_absolute() => {
            resolved = dir
                .canonicalize()
                .map_err(|_| rusqlite::Error::InvalidPath(dir.to_owned()))?
                .join(name);
            &resolved
        }
        _ => path,
    };
    if path.symlink_metadata().is_ok_and(|m| !m.is_file()) {
        return Err(rusqlite::Error::InvalidPath(path.to_owned()));
    }
    let mut db = Connection::open_with_flags(path, flags)?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    db.pragma_update(None, "secure_delete", true)?;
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
    fn storage_guards_survive_reopen() {
        let root = tempfile::tempdir().unwrap();
        let path = local_path(&root.path().join("app")).unwrap();
        for _ in 0..2 {
            let db = initialize(&path).unwrap();
            assert!(db.db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE).unwrap());
            assert!(!db
                .db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA)
                .unwrap());
            for pragma in ["secure_delete", "foreign_keys"] {
                assert!(db
                    .pragma_query_value(None, pragma, |r| r.get::<_, bool>(0))
                    .unwrap());
            }
        }
    }
    #[cfg(unix)]
    #[test]
    fn private_store_rejects_links() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let root = tempfile::tempdir().unwrap();
        let app = root.path().join("app");
        std::fs::create_dir(&app).unwrap();
        let path = local_path(&app).unwrap();
        assert_eq!(app.metadata().unwrap().permissions().mode() & 0o777, 0o700);
        let fake = root.path().join("link");
        symlink(&app, &fake).unwrap();
        assert!(local_path(&fake).is_err());
        let other = root.path().join("other");
        std::fs::write(&other, []).unwrap();
        symlink(&other, &path).unwrap();
        assert!(initialize(&path).is_err());
        assert_eq!(other.metadata().unwrap().len(), 0);
    }
    #[test]
    fn initializes_in_memory() {
        initialize(Path::new(":memory:")).unwrap();
    }
}
