//! Key/value application settings stored in the database.

use std::rc::Rc;

use rusqlite::{OptionalExtension, params};

use crate::{database::Database, error::Result};

pub struct SettingsRepository {
    db: Rc<Database>,
}

impl SettingsRepository {
    pub fn new(db: Rc<Database>) -> Self {
        Self { db }
    }

    pub fn get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .db
            .conn()
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        self.db.conn().execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}
