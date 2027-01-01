//! Appearance, formats, database location, backup/restore and about.

use std::path::PathBuf;

use shine::{
    core::{BuildContext, Child, Widget},
    prelude::*,
};

use crate::{
    app::{NoticeKind, Shared, theme_for},
    components::{
        confirmation_modal,
        ui::{
            boxed, card, chip, column_of, flat_button, muted, page_scroll, primary_button, row_of,
            subheading, text,
        },
    },
    config::{APP_NAME, APP_VERSION},
    services::ThemeMode,
    utils::date::{DateFormat, TimeFormat},
};

pub struct SettingsPage {
    app: Shared,
}

impl SettingsPage {
    pub fn new(app: Shared) -> Self {
        Self { app }
    }
}

impl Widget for SettingsPage {
    fn build(&self, context: &mut BuildContext) -> Vec<Child> {
        context.theme().with(|| self.children())
    }

    fn children(&self) -> Vec<Child> {
        let app = &self.app;
        let _ = (app.version.get(), app.prefs.get());
        let backups = app.services.settings.list_backups(&app.config.backup_dir());
        let _ = app.restore_path.value();
        let content_app = app.clone();
        vec![Box::new(page_scroll(
            app.scrolls.settings.clone(),
            move || content(&content_app, &backups),
        ))]
    }
}

fn section(title: &str, items: Vec<Child>) -> Container {
    let mut all = vec![boxed(subheading(title.to_owned()))];
    all.extend(items);
    card().child(column_of(10.0, all))
}

fn content(app: &Shared, backups: &[PathBuf]) -> Column {
    let prefs = app.prefs.get();

    let themes: Vec<Child> = [("Light", ThemeMode::Light), ("Dark", ThemeMode::Dark)]
        .into_iter()
        .map(|(label, mode)| {
            let app = app.clone();
            boxed(chip(label, prefs.theme == mode, move || {
                app.set_theme(mode)
            }))
        })
        .collect();
    let date_formats: Vec<Child> = DateFormat::ALL
        .into_iter()
        .map(|format| {
            let app = app.clone();
            boxed(chip(
                format.label(),
                prefs.date_format == format,
                move || app.update_prefs(|p| p.date_format = format),
            ))
        })
        .collect();
    let time_formats: Vec<Child> = [TimeFormat::H24, TimeFormat::H12]
        .into_iter()
        .map(|format| {
            let app = app.clone();
            boxed(chip(
                format.label(),
                prefs.time_format == format,
                move || app.update_prefs(|p| p.time_format = format),
            ))
        })
        .collect();

    let backup_app = app.clone();
    let mut data_items: Vec<Child> = vec![
        boxed(muted("Database file")),
        boxed(text(app.services.settings.database_path())),
        boxed(muted("Backups folder")),
        boxed(text(app.config.backup_dir().display().to_string())),
        boxed(primary_button("Create backup now", move || {
            let dir = backup_app.config.backup_dir();
            if let Some(path) = backup_app.report(backup_app.services.settings.backup(&dir)) {
                backup_app.refresh();
                backup_app.notify(
                    NoticeKind::Success,
                    format!("Backup saved to {}", path.display()),
                );
            }
        })),
        boxed(muted(
            "Restore replaces all current data with the chosen backup.",
        )),
    ];
    if backups.is_empty() {
        data_items.push(boxed(muted("No backups yet.")));
    }
    for path in backups.iter().take(6) {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (restore_app, restore_path) = (app.clone(), path.clone());
        data_items.push(boxed(row_of(
            10.0,
            vec![
                boxed(SizedBox::new().width(330.0).child(text(name))),
                boxed(flat_button("Restore", move || {
                    ask_restore(&restore_app, restore_path.clone())
                })),
            ],
        )));
    }
    let path_app = app.clone();
    data_items.push(boxed(muted("Restore from a file path")));
    data_items.push(boxed(row_of(
        10.0,
        vec![
            boxed(
                TextField::new(app.restore_path.clone())
                    .placeholder("/path/to/tasks-backup.db")
                    .width(420.0),
            ),
            boxed(flat_button("Restore from path", move || {
                let typed = path_app.restore_path.value();
                let typed = typed.trim();
                if typed.is_empty() {
                    path_app.notify(NoticeKind::Error, "Type the path of a backup file first");
                } else {
                    ask_restore(&path_app, PathBuf::from(typed));
                }
            })),
        ],
    )));

    column_of(
        14.0,
        vec![
            boxed(section("Appearance", vec![boxed(row_of(6.0, themes))])),
            boxed(section(
                "Date and time",
                vec![
                    boxed(muted("Date format")),
                    boxed(row_of(6.0, date_formats)),
                    boxed(muted("Time format")),
                    boxed(row_of(6.0, time_formats)),
                ],
            )),
            boxed(section("Data", data_items)),
            boxed(section(
                "About",
                vec![
                    boxed(text(format!("{APP_NAME} {APP_VERSION}"))),
                    boxed(muted(
                        "A native desktop application built with the Shine GUI framework.",
                    )),
                    boxed(muted(
                        "Everything is stored locally in SQLite. No internet connection is used.",
                    )),
                    boxed(muted("Dates are in UTC.")),
                ],
            )),
        ],
    )
}

fn ask_restore(app: &Shared, path: PathBuf) {
    let restore_app = app.clone();
    let shown = path.display().to_string();
    confirmation_modal::confirm(
        app,
        "Restore backup?",
        format!("All current data will be replaced by the contents of\n{shown}"),
        "Restore",
        move || {
            let app = restore_app.clone();
            if app.report(app.services.settings.restore(&path)).is_some() {
                let prefs = app.services.settings.load().unwrap_or_default();
                app.theme.set(theme_for(prefs.theme));
                app.prefs.set(prefs);
                app.refresh();
                app.notify(NoticeKind::Success, "Backup restored");
            }
        },
    );
}
