//! Shared helpers for integration tests.
#![allow(dead_code)]

use std::{
    path::PathBuf,
    rc::Rc,
    sync::atomic::{AtomicU32, Ordering},
};

use task_management::{
    database::Database,
    models::{CategoryInput, Priority, Status, TaskInput},
    services::{Clock, Services},
    utils::date::Date,
};

pub fn today() -> Date {
    Date::new(2025, 3, 31).unwrap()
}

pub fn clock() -> Clock {
    Clock::fixed(today(), "09:00:00")
}

pub fn services() -> Services {
    Services::new(Rc::new(Database::open_in_memory().unwrap()), clock())
}

/// A unique temporary directory, removed on drop.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "task-management-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn input(title: &str) -> TaskInput {
    TaskInput {
        title: title.to_owned(),
        ..TaskInput::default()
    }
}

pub fn input_due(title: &str, due: &str) -> TaskInput {
    TaskInput {
        due_date: Some(due.to_owned()),
        ..input(title)
    }
}

pub fn input_with(title: &str, priority: Priority, status: Status, due: Option<&str>) -> TaskInput {
    TaskInput {
        priority,
        status,
        due_date: due.map(str::to_owned),
        ..input(title)
    }
}

pub fn category(name: &str) -> CategoryInput {
    CategoryInput {
        name: name.to_owned(),
        ..CategoryInput::default()
    }
}
