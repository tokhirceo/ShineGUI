//! Preferences, database location, backup and restore.

use std::{
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

use super::Clock;
use crate::{
    database::Database,
    error::Result,
    repositories::SettingsRepository,
    utils::date::{DateFormat, TimeFormat},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
}

/// User preferences persisted in the database.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Preferences {
    pub theme: ThemeMode,
    pub date_format: DateFormat,
    pub time_format: TimeFormat,
}

pub struct SettingsService {
    db: Rc<Database>,
    repository: SettingsRepository,
    clock: Clock,
}

impl SettingsService {
    pub fn new(db: Rc<Database>, clock: Clock) -> Self {
        Self {
            repository: SettingsRepository::new(db.clone()),
            db,
            clock,
        }
    }

    pub fn load(&self) -> Result<Preferences> {
        Ok(Preferences {
            theme: match self.repository.get("theme")?.as_deref() {
                Some("dark") => ThemeMode::Dark,
                _ => ThemeMode::Light,
            },
            date_format: DateFormat::from_key(
                self.repository.get("date_format")?.as_deref().unwrap_or(""),
            ),
            time_format: TimeFormat::from_key(
                self.repository.get("time_format")?.as_deref().unwrap_or(""),
            ),
        })
    }

    pub fn save(&self, preferences: Preferences) -> Result<()> {
        let theme = if preferences.theme == ThemeMode::Dark {
            "dark"
        } else {
            "light"
        };
        self.repository.set("theme", theme)?;
        self.repository
            .set("date_format", preferences.date_format.key())?;
        self.repository
            .set("time_format", preferences.time_format.key())
    }

    pub fn database_path(&self) -> String {
        self.db.path().map_or_else(
            || String::from("(in memory)"),
            |path| path.display().to_string(),
        )
    }

    /// Writes a timestamped backup into `directory` and returns its path.
    pub fn backup(&self, directory: &Path) -> Result<PathBuf> {
        let stamp: String = self
            .clock
            .now()
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        let path = directory.join(format!("tasks-backup-{}-{}.db", &stamp[..8], &stamp[8..]));
        self.db.backup_to(&path)?;
        Ok(path)
    }

    /// Replaces the current data with the backup at `path` after validating it.
    pub fn restore(&self, path: &Path) -> Result<()> {
        self.db.restore_from(path)
    }

    /// Backup files in `directory`, newest first.
    pub fn list_backups(&self, directory: &Path) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = fs::read_dir(directory)
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| path.extension().is_some_and(|extension| extension == "db"))
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        files.reverse();
        files
    }
}
