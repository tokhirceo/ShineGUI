mod common;

use std::rc::Rc;

use common::*;
use rusqlite::Connection;
use task_management::{
    config::AppConfig,
    database::{Database, migrations, seed},
    error::AppError,
    models::TaskFilter,
    services::Services,
};

#[test]
fn foreign_keys_and_check_constraints_are_enforced() {
    let db = Database::open_in_memory().unwrap();
    let conn = db.conn();
    let fk: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .unwrap();
    assert_eq!(fk, 1);

    let bad_link = conn.execute("INSERT INTO task_tags (task_id, tag_id) VALUES (1, 1)", []);
    assert!(bad_link.is_err(), "a link to nothing is refused");
    let bad_priority = conn.execute(
        "INSERT INTO tasks (title, priority, status, created_at, updated_at) VALUES ('x', 'Critical', 'Todo', 'n', 'n')",
        [],
    );
    assert!(bad_priority.is_err(), "CHECK on priority");
    let bad_status = conn.execute(
        "INSERT INTO tasks (title, priority, status, created_at, updated_at) VALUES ('x', 'Low', 'Done', 'n', 'n')",
        [],
    );
    assert!(bad_status.is_err(), "CHECK on status");
    let blank = conn.execute(
        "INSERT INTO tasks (title, priority, status, created_at, updated_at) VALUES ('  ', 'Low', 'Todo', 'n', 'n')",
        [],
    );
    assert!(blank.is_err(), "CHECK on blank titles");
}

#[test]
fn indexes_exist() {
    let db = Database::open_in_memory().unwrap();
    let conn = db.conn();
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name LIKE 'idx_%'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(count >= 6);
}

#[test]
fn transactions_commit_or_roll_back_as_a_unit() {
    let db = Database::open_in_memory().unwrap();
    let result: Result<(), AppError> = db.transaction(|conn| {
        conn.execute("INSERT INTO tags (name) VALUES ('a')", [])?;
        conn.execute("INSERT INTO tags (name) VALUES ('a')", [])?; // duplicate: fails
        Ok(())
    });
    assert!(result.is_err());
    let count: i64 = db
        .conn()
        .query_row("SELECT COUNT(*) FROM tags", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 0, "the first insert was rolled back");

    db.transaction(|conn| {
        conn.execute("INSERT INTO tags (name) VALUES ('b')", [])?;
        Ok(())
    })
    .unwrap();
    let count: i64 = db
        .conn()
        .query_row("SELECT COUNT(*) FROM tags", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn data_persists_after_closing_and_reopening_the_file() {
    let dir = TempDir::new();
    let path = dir.path("data").join("tasks.db");
    {
        let s = Services::new(Rc::new(Database::open(&path).unwrap()), clock());
        let mut task = input("remember me");
        task.tags = vec!["kept".into()];
        s.tasks.create(&task).unwrap();
        s.categories.create(&category("Persistent")).unwrap();
    }
    let s = Services::new(Rc::new(Database::open(&path).unwrap()), clock());
    let tasks = s.tasks.list(&TaskFilter::default()).unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].title, "remember me");
    assert_eq!(tasks[0].tags, vec!["kept"]);
    assert_eq!(s.categories.list().unwrap().len(), 1);
}

#[test]
fn the_database_location_does_not_depend_on_the_working_directory() {
    let config = AppConfig::with_data_dir(std::env::temp_dir().join("shine-task-manager"));
    assert!(config.database_path().is_absolute());
    let before = config.database_path();
    let _ = std::env::current_dir();
    assert_eq!(before, config.database_path());
}

#[test]
fn backup_and_restore_bring_back_the_saved_state() {
    let dir = TempDir::new();
    let db = Rc::new(Database::open(&dir.path("live.db")).unwrap());
    let s = Services::new(db, clock());
    s.tasks.create(&input("original")).unwrap();
    s.categories.create(&category("Before")).unwrap();

    let backup = s.settings.backup(&dir.0.join("backups")).unwrap();
    assert!(backup.exists());
    assert!(
        backup
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("tasks-backup-20250331-090000")
    );
    assert_eq!(
        s.settings.list_backups(&dir.0.join("backups")),
        vec![backup.clone()]
    );

    let extra = s.tasks.create(&input("added after the backup")).unwrap();
    s.categories
        .delete(s.categories.list().unwrap()[0].id)
        .unwrap();
    assert_eq!(s.tasks.list(&TaskFilter::default()).unwrap().len(), 2);

    s.settings.restore(&backup).unwrap();
    let titles: Vec<_> = s
        .tasks
        .list(&TaskFilter::default())
        .unwrap()
        .into_iter()
        .map(|t| t.title)
        .collect();
    assert_eq!(titles, vec!["original"]);
    assert!(matches!(s.tasks.get(extra.id), Err(AppError::NotFound(_))));
    assert_eq!(s.categories.list().unwrap()[0].name, "Before");
    // The restored database is fully usable.
    s.tasks.create(&input("after restore")).unwrap();
    assert_eq!(s.tasks.list(&TaskFilter::default()).unwrap().len(), 2);
}

#[test]
fn restore_refuses_files_that_are_not_valid_backups_and_changes_nothing() {
    let dir = TempDir::new();
    let s = Services::new(
        Rc::new(Database::open(&dir.path("live.db")).unwrap()),
        clock(),
    );
    s.tasks.create(&input("safe")).unwrap();

    let garbage = dir.path("garbage.db");
    std::fs::write(&garbage, b"this is not a database at all, just text").unwrap();
    assert!(matches!(
        s.settings.restore(&garbage),
        Err(AppError::InvalidBackup(_))
    ));
    assert!(s.settings.restore(&dir.path("missing.db")).is_err());

    let foreign = dir.path("foreign.db");
    Connection::open(&foreign)
        .unwrap()
        .execute_batch("CREATE TABLE other (x INTEGER);")
        .unwrap();
    assert!(matches!(
        s.settings.restore(&foreign),
        Err(AppError::InvalidBackup(_))
    ));

    let newer = dir.path("newer.db");
    s.db.backup_to(&newer).unwrap();
    Connection::open(&newer)
        .unwrap()
        .execute_batch("PRAGMA user_version = 99;")
        .unwrap();
    assert!(matches!(
        s.settings.restore(&newer),
        Err(AppError::InvalidBackup(_))
    ));

    assert_eq!(
        s.tasks.list(&TaskFilter::default()).unwrap().len(),
        1,
        "data untouched"
    );
    assert!(
        s.db.backup_to(&dir.path("live.db")).is_err(),
        "a backup may not overwrite the live file"
    );
}

#[test]
fn preferences_persist_and_default_sensibly() {
    use task_management::{
        services::{Preferences, ThemeMode},
        utils::date::{DateFormat, TimeFormat},
    };
    let dir = TempDir::new();
    let path = dir.path("prefs.db");
    {
        let s = Services::new(Rc::new(Database::open(&path).unwrap()), clock());
        assert_eq!(s.settings.load().unwrap(), Preferences::default());
        s.settings
            .save(Preferences {
                theme: ThemeMode::Dark,
                date_format: DateFormat::DayMonthYear,
                time_format: TimeFormat::H12,
            })
            .unwrap();
    }
    let s = Services::new(Rc::new(Database::open(&path).unwrap()), clock());
    let loaded = s.settings.load().unwrap();
    assert_eq!(loaded.theme, ThemeMode::Dark);
    assert_eq!(loaded.date_format, DateFormat::DayMonthYear);
    assert_eq!(loaded.time_format, TimeFormat::H12);
}

#[test]
fn seeding_runs_once_and_migrations_are_current() {
    let db = Rc::new(Database::open_in_memory().unwrap());
    assert_eq!(
        migrations::current_version(&db.conn()).unwrap(),
        migrations::latest_version()
    );
    seed::seed_defaults(&db, today(), "2025-03-31 09:00:00").unwrap();
    seed::seed_defaults(&db, today(), "2025-03-31 09:00:00").unwrap();
    let s = Services::new(db, clock());
    assert_eq!(s.categories.list().unwrap().len(), 3);
    assert_eq!(s.tasks.list(&TaskFilter::default()).unwrap().len(), 5);
}
