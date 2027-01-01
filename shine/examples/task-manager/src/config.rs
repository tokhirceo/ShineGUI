//! Where the application keeps its data.

use std::{env, path::PathBuf};

pub const APP_NAME: &str = "Task Management";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const DB_FILE: &str = "tasks.db";
/// Overrides the data directory (used by tests and portable installs).
pub const DATA_DIR_ENV: &str = "TASK_MANAGEMENT_DATA_DIR";

/// Resolved file-system locations.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppConfig {
    pub data_dir: PathBuf,
}

impl AppConfig {
    /// Uses `TASK_MANAGEMENT_DATA_DIR` if set, otherwise the per-user data directory, so the
    /// database survives changes of the working directory.
    pub fn load() -> Self {
        let data_dir = env::var_os(DATA_DIR_ENV)
            .map(PathBuf::from)
            .unwrap_or_else(default_data_dir);
        Self { data_dir }
    }

    pub fn with_data_dir(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    pub fn database_path(&self) -> PathBuf {
        self.data_dir.join(DB_FILE)
    }

    pub fn backup_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }
}

fn default_data_dir() -> PathBuf {
    let home = || {
        env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    };
    if cfg!(windows) {
        env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(home)
            .join("TaskManagement")
    } else if cfg!(target_os = "macos") {
        home().join("Library/Application Support/TaskManagement")
    } else {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".local/share"))
            .join("task-management")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_live_under_the_data_dir() {
        let config = AppConfig::with_data_dir("/tmp/x");
        assert_eq!(config.database_path(), PathBuf::from("/tmp/x/tasks.db"));
        assert_eq!(config.backup_dir(), PathBuf::from("/tmp/x/backups"));
    }
}
