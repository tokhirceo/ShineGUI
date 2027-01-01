//! The SQLite connection: synchronous, single-threaded, foreign keys enforced.

use std::{
    cell::{Ref, RefCell},
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use rusqlite::{Connection, OpenFlags, backup::Backup};

use super::migrations;
use crate::error::{AppError, Result};

const REQUIRED_TABLES: [&str; 5] = ["tasks", "categories", "tags", "task_tags", "settings"];

pub struct Database {
    conn: RefCell<Connection>,
    path: Option<PathBuf>,
}

impl Database {
    /// Opens (creating if needed) the database file and brings the schema up to date.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::finish(conn, Some(path.to_path_buf()))
    }

    /// An in-memory database (tests).
    pub fn open_in_memory() -> Result<Self> {
        Self::finish(Connection::open_in_memory()?, None)
    }

    fn finish(conn: Connection, path: Option<PathBuf>) -> Result<Self> {
        Self::configure(&conn)?;
        migrations::migrate(&conn)?;
        Ok(Self {
            conn: RefCell::new(conn),
            path,
        })
    }

    fn configure(conn: &Connection) -> Result<()> {
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        Ok(())
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Borrows the connection for queries. Do not hold it across a restore.
    pub fn conn(&self) -> Ref<'_, Connection> {
        self.conn.borrow()
    }

    /// Runs `body` in a transaction: committed on `Ok`, rolled back on `Err`.
    pub fn transaction<T>(&self, body: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let conn = self.conn.borrow();
        let tx = conn.unchecked_transaction()?;
        let value = body(&conn)?;
        tx.commit()?;
        Ok(value)
    }

    /// Writes a consistent copy of the database to `destination` (overwriting it).
    pub fn backup_to(&self, destination: &Path) -> Result<()> {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        if self.path.as_deref() == Some(destination) {
            return Err(AppError::InvalidBackup(
                "the backup must not overwrite the live database".into(),
            ));
        }
        if destination.exists() {
            fs::remove_file(destination)?;
        }
        let source = self.conn.borrow();
        let mut target = Connection::open(destination)?;
        Backup::new(&source, &mut target)?.run_to_completion(128, Duration::ZERO, None)?;
        Ok(())
    }

    /// Replaces the contents of this database with the backup at `source`.
    ///
    /// The file is validated first; on any validation failure nothing is changed.
    pub fn restore_from(&self, source: &Path) -> Result<()> {
        let backup = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|error| {
                AppError::InvalidBackup(format!("cannot open {}: {error}", source.display()))
            })?;
        validate_backup(&backup)?;
        let mut live = self.conn.borrow_mut();
        Backup::new(&backup, &mut live)?.run_to_completion(128, Duration::ZERO, None)?;
        Self::configure(&live)?;
        migrations::migrate(&live)
    }
}

fn validate_backup(conn: &Connection) -> Result<()> {
    let invalid = |message: &str| AppError::InvalidBackup(message.to_owned());
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|_| invalid("the file is not a SQLite database"))?;
    if integrity != "ok" {
        return Err(invalid("the database is corrupted"));
    }
    for table in REQUIRED_TABLES {
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
            [table],
            |row| row.get(0),
        )?;
        if exists == 0 {
            return Err(AppError::InvalidBackup(format!(
                "table `{table}` is missing"
            )));
        }
    }
    if migrations::current_version(conn)? > migrations::latest_version() {
        return Err(invalid("the backup was made by a newer version of the app"));
    }
    Ok(())
}
