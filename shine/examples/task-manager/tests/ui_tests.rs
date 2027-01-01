//! End-to-end UI flows driven headlessly with `shine::testing::Harness`.

mod common;

use std::rc::Rc;

use common::{TempDir, today};
use shine::{core::Size, events::NamedKey, render::DrawCommand, testing::Harness};
use task_management::{
    app::{self, AppState, Page, Shared},
    config::AppConfig,
    database::{Database, seed},
    models::{Priority, Status, TaskFilter, TaskInput},
    services::{Clock, Services, ThemeMode},
    utils::animation,
};

struct Fixture {
    ui: Harness,
    app: Shared,
    dir: TempDir,
}

fn start(with_demo_data: bool) -> Fixture {
    animation::set_enabled(false);
    let dir = TempDir::new();
    let db = Rc::new(Database::open_in_memory().unwrap());
    let clock = Clock::fixed(today(), "09:00:00");
    if with_demo_data {
        seed::seed_defaults(&db, today(), &clock.now()).unwrap();
    }
    let app = AppState::new(
        Services::new(db, clock),
        AppConfig::with_data_dir(dir.0.clone()),
    );
    let mut ui = Harness::new(app::root(app.clone()));
    ui.resize(Size::new(1200.0, 780.0));
    Fixture { ui, app, dir }
}

/// Clicks the last painted text equal to `label` (dialogs paint after the page).
fn click_last(ui: &mut Harness, label: &str) {
    let rect = last_text(ui, label).unwrap_or_else(|| panic!("no text {label:?} on screen"));
    ui.click_at(rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
}

fn last_text(ui: &Harness, label: &str) -> Option<shine::core::Rect> {
    ui.display_list()
        .commands()
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Text(text) if text.text() == label => Some(text.bounds()),
            _ => None,
        })
        .next_back()
}

fn has_text(ui: &Harness, label: &str) -> bool {
    ui.texts().iter().any(|text| text == label)
}

fn has_text_containing(ui: &Harness, part: &str) -> bool {
    ui.texts().iter().any(|text| text.contains(part))
}

fn all_tasks(app: &Shared) -> Vec<task_management::models::Task> {
    app.services.tasks.list(&TaskFilter::default()).unwrap()
}

fn add_task(app: &Shared, title: &str) -> i64 {
    app.services
        .tasks
        .create(&TaskInput {
            title: title.into(),
            ..TaskInput::default()
        })
        .unwrap()
        .id
}

#[test]
fn the_dashboard_shows_numbers_computed_from_the_database() {
    let f = start(true);
    for label in [
        "Dashboard",
        "Total tasks",
        "Completed",
        "In progress",
        "Overdue",
        "Due today",
        "Upcoming deadlines",
        "Recently created",
    ] {
        assert!(has_text(&f.ui, label), "{label}");
    }
    assert!(has_text(&f.ui, "5"), "five sample tasks");
    assert!(has_text(&f.ui, "20%"), "1 of 5 completed");
    assert!(has_text(&f.ui, "Plan the week"));
}

#[test]
fn an_empty_database_shows_an_empty_state() {
    let f = start(false);
    assert!(has_text(&f.ui, "No tasks yet"));
}

#[test]
fn sidebar_navigation_switches_between_all_pages() {
    let mut f = start(true);
    for (label, page, marker) in [
        ("Calendar", Page::Calendar, "March 2025"),
        ("Categories", Page::Categories, "+ New category"),
        ("Analytics", Page::Analytics, "Completion rate"),
        ("Settings", Page::Settings, "Appearance"),
        ("Dashboard", Page::Dashboard, "Total tasks"),
    ] {
        f.ui.click_text(label);
        assert_eq!(f.app.page.get(), page, "{label}");
        assert!(has_text(&f.ui, marker), "{marker} on {label}");
    }
    f.app.navigate(Page::Tasks);
    f.ui.pump();
    assert!(has_text(&f.ui, "All Tasks"));
}

#[test]
fn creating_a_task_through_the_modal_saves_it_and_refreshes_the_page() {
    let mut f = start(false);
    f.app.navigate(Page::Tasks);
    f.ui.pump();
    assert!(has_text(&f.ui, "No tasks found"));

    f.ui.click_text("+ New task");
    assert_eq!(f.ui.overlay_count(), 1, "the modal is open");
    f.ui.type_text("Write the docs"); // the title field is focused first
    click_last(&mut f.ui, "Urgent");
    click_last(&mut f.ui, "Save");

    assert_eq!(f.ui.overlay_count(), 0, "saving closes the modal");
    let tasks = all_tasks(&f.app);
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].title, "Write the docs");
    assert_eq!(tasks[0].priority, Priority::Urgent);
    assert!(has_text(&f.ui, "Write the docs"), "the list reloaded");
    assert!(
        has_text_containing(&f.ui, "created"),
        "a success message appears"
    );
}

#[test]
fn invalid_input_keeps_the_modal_open_with_field_errors_and_saves_nothing() {
    let mut f = start(false);
    f.ui.click_text("+ New task");
    click_last(&mut f.ui, "Save");
    assert_eq!(f.ui.overlay_count(), 1);
    assert!(has_text(&f.ui, "Title is required"));
    assert!(all_tasks(&f.app).is_empty());

    f.ui.click_text("What needs to be done?"); // clicking Save moved the focus; refocus the title
    f.ui.type_text("Fix the bug");
    click_last(&mut f.ui, "Save");
    assert_eq!(f.ui.overlay_count(), 0, "a corrected form saves");
    assert_eq!(all_tasks(&f.app).len(), 1);
}

#[test]
fn a_bad_date_is_reported_next_to_the_field() {
    let mut f = start(false);
    f.ui.click_text("+ New task");
    f.ui.type_text("Dated");
    f.ui.click_text("2025-02-28"); // the due date placeholder focuses the field
    f.ui.type_text("2025-02-30");
    click_last(&mut f.ui, "Save");
    assert_eq!(f.ui.overlay_count(), 1);
    assert!(has_text_containing(&f.ui, "real date"));
    assert!(all_tasks(&f.app).is_empty());
}

#[test]
fn saving_twice_in_a_row_creates_a_single_task() {
    let mut f = start(false);
    f.ui.click_text("+ New task");
    f.ui.type_text("Only once");
    let save = last_text(&f.ui, "Save").unwrap();
    let (x, y) = (save.x + 4.0, save.y + 4.0);
    f.ui.click_at(x, y);
    f.ui.click_at(x, y);
    assert_eq!(all_tasks(&f.app).len(), 1);
}

#[test]
fn escape_and_clicking_outside_close_the_modal_without_saving() {
    let mut f = start(false);
    f.ui.click_text("+ New task");
    f.ui.type_text("Never saved");
    f.ui.tap_key(NamedKey::Escape);
    assert_eq!(f.ui.overlay_count(), 0);

    f.ui.click_text("+ New task");
    f.ui.click_at(8.0, 400.0); // on the dimmed backdrop, outside the dialog
    assert_eq!(f.ui.overlay_count(), 0);
    assert!(all_tasks(&f.app).is_empty());
}

#[test]
fn the_modal_blocks_the_page_behind_it() {
    let mut f = start(false);
    f.ui.click_text("+ New task");
    f.ui.click_at(120.0, 154.0); // where the "Tasks" sidebar item is, under the backdrop
    assert_eq!(
        f.app.page.get(),
        Page::Dashboard,
        "clicks do not reach the page"
    );
}

#[test]
fn editing_loads_the_existing_values_and_saves_changes() {
    let mut f = start(false);
    add_task(&f.app, "Existing");
    f.app.navigate(Page::Tasks);
    f.ui.pump();
    f.ui.click_text("Edit");
    assert_eq!(f.ui.overlay_count(), 1);
    assert!(has_text(&f.ui, "Existing"), "the field is preloaded");
    f.ui.type_text(" v2");
    click_last(&mut f.ui, "In progress");
    click_last(&mut f.ui, "Save");
    let task = &all_tasks(&f.app)[0];
    assert_eq!(task.title, "Existing v2");
    assert_eq!(task.status, Status::InProgress);
    assert!(has_text(&f.ui, "Existing v2"));
}

#[test]
fn deleting_a_task_asks_for_confirmation_first() {
    let mut f = start(false);
    add_task(&f.app, "Doomed");
    f.app.navigate(Page::Tasks);
    f.ui.pump();

    f.ui.click_text("Delete");
    assert!(has_text(&f.ui, "Delete task?"));
    assert!(has_text_containing(&f.ui, "Doomed"));
    click_last(&mut f.ui, "Cancel");
    assert_eq!(all_tasks(&f.app).len(), 1, "cancel keeps the task");

    f.ui.click_text("Delete");
    click_last(&mut f.ui, "Delete");
    assert!(all_tasks(&f.app).is_empty());
    assert_eq!(f.ui.overlay_count(), 0);
    assert!(has_text(&f.ui, "No tasks found"));
}

#[test]
fn marking_a_task_done_and_reopening_it_updates_the_status() {
    let mut f = start(false);
    let id = add_task(&f.app, "Toggle me");
    f.app.navigate(Page::Tasks);
    f.ui.pump();
    f.ui.click_text("Done");
    assert_eq!(
        f.app.services.tasks.get(id).unwrap().status,
        Status::Completed
    );
    f.ui.click_text("Reopen");
    assert_eq!(f.app.services.tasks.get(id).unwrap().status, Status::Todo);
}

#[test]
fn views_search_and_priority_filters_narrow_the_task_list() {
    let mut f = start(true);
    f.app.navigate(Page::Tasks);
    f.ui.pump();
    assert!(has_text(&f.ui, "Buy groceries") && has_text(&f.ui, "Prepare the quarterly report"));

    f.ui.click_text("Overdue");
    assert!(has_text(&f.ui, "Prepare the quarterly report"));
    assert!(!has_text(&f.ui, "Buy groceries"));

    f.ui.click_text("All Tasks");
    f.ui.click_text("Search title, description, tags");
    f.ui.type_text("groceries");
    assert!(has_text(&f.ui, "Buy groceries"));
    assert!(!has_text(&f.ui, "Read chapter 4"));
    assert!(has_text(&f.ui, "1 task"));

    f.ui.click_text("Clear filters");
    assert!(has_text(&f.ui, "Read chapter 4"));
    f.ui.click_text("Urgent");
    assert!(has_text(&f.ui, "Prepare the quarterly report"));
    assert!(!has_text(&f.ui, "Plan the week"));
}

#[test]
fn a_filter_with_no_matches_shows_an_empty_state() {
    let mut f = start(true);
    f.app.navigate(Page::Tasks);
    f.ui.pump();
    f.ui.click_text("Search title, description, tags");
    f.ui.type_text("zzz-nothing");
    assert!(has_text(&f.ui, "No tasks found"));
}

#[test]
fn categories_can_be_created_edited_and_deleted_through_modals() {
    let mut f = start(false);
    f.ui.click_text("Categories");
    f.ui.click_text("+ New category");
    f.ui.type_text("Health");
    click_last(&mut f.ui, "Save");
    assert_eq!(f.app.services.categories.list().unwrap().len(), 1);
    assert!(has_text(&f.ui, "Health"));

    // A duplicate name is rejected inside the modal.
    f.ui.click_text("+ New category");
    f.ui.type_text("health");
    click_last(&mut f.ui, "Save");
    assert_eq!(f.ui.overlay_count(), 1);
    assert!(has_text_containing(&f.ui, "already exists"));
    f.ui.tap_key(NamedKey::Escape);

    f.ui.click_text("Edit");
    f.ui.type_text("!");
    click_last(&mut f.ui, "Save");
    assert_eq!(f.app.services.categories.list().unwrap()[0].name, "Health!");

    f.ui.click_text("Delete");
    assert!(has_text(&f.ui, "Delete category?"));
    click_last(&mut f.ui, "Delete");
    assert!(f.app.services.categories.list().unwrap().is_empty());
    assert!(has_text(&f.ui, "No categories"));
}

#[test]
fn the_theme_switch_applies_immediately_and_is_saved() {
    let mut f = start(false);
    let light = f.ui.snapshot();
    f.ui.click_text("Dark mode");
    assert_eq!(
        f.app.services.settings.load().unwrap().theme,
        ThemeMode::Dark
    );
    assert!(has_text(&f.ui, "Light mode"), "the label flips");
    assert_ne!(
        f.ui.snapshot(),
        light,
        "the page repainted with the dark theme"
    );
    f.ui.click_text("Light mode");
    assert_eq!(
        f.app.services.settings.load().unwrap().theme,
        ThemeMode::Light
    );
}

#[test]
fn date_format_preference_changes_displayed_dates() {
    let mut f = start(true);
    assert!(
        f.ui.texts().iter().any(|t| t == "2025-04-01"),
        "ISO by default"
    );
    f.app.navigate(Page::Settings);
    f.ui.pump();
    f.ui.click_text("31.03.2025");
    f.app.navigate(Page::Dashboard);
    f.ui.pump();
    assert!(f.ui.texts().iter().any(|t| t == "01.04.2025"));
}

#[test]
fn the_calendar_prefills_the_due_date_of_a_task_created_on_a_selected_day() {
    let mut f = start(false);
    f.ui.click_text("Calendar");
    f.ui.click_text("15");
    assert!(has_text(&f.ui, "+ Task on 2025-03-15"));
    f.ui.click_text("+ Task on 2025-03-15");
    assert!(
        has_text(&f.ui, "2025-03-15"),
        "the due date field is prefilled"
    );
    f.ui.type_text("Calendar task");
    click_last(&mut f.ui, "Save");
    let tasks = all_tasks(&f.app);
    assert_eq!(tasks[0].due_date.as_deref(), Some("2025-03-15"));
    assert!(
        has_text(&f.ui, "Calendar task"),
        "it is listed under the selected day"
    );
}

#[test]
fn calendar_views_and_navigation_work() {
    let mut f = start(true);
    f.ui.click_text("Calendar");
    f.ui.click_text(">");
    assert!(has_text(&f.ui, "April 2025"));
    f.ui.click_text("<");
    f.ui.click_text("Today");
    assert!(has_text(&f.ui, "March 2025"));
    f.ui.click_text("Week");
    assert!(has_text(&f.ui, "2025-03-31 – 2025-04-06"));
    f.ui.click_text("Day");
    assert!(has_text(&f.ui, "Tasks due on 2025-03-31"));
    assert!(has_text(&f.ui, "Plan the week"));
}

#[test]
fn backup_and_restore_work_from_the_settings_page() {
    let mut f = start(true);
    f.ui.click_text("Settings");
    f.ui.click_text("Create backup now");
    let backups = f
        .app
        .services
        .settings
        .list_backups(&f.app.config.backup_dir());
    assert_eq!(
        backups.len(),
        1,
        "a backup file exists in {}",
        f.dir.0.display()
    );
    assert!(has_text_containing(&f.ui, "Backup saved"));

    add_task(&f.app, "Added after the backup");
    assert_eq!(all_tasks(&f.app).len(), 6);
    f.app.refresh();
    f.ui.pump();
    f.ui.click_text("Restore");
    assert!(has_text(&f.ui, "Restore backup?"));
    click_last(&mut f.ui, "Restore");
    assert_eq!(all_tasks(&f.app).len(), 5, "the backup state is back");
    assert!(has_text_containing(&f.ui, "restored"));
}

#[test]
fn restoring_a_missing_file_reports_an_error_and_keeps_the_data() {
    let mut f = start(true);
    f.ui.click_text("Settings");
    f.ui.click_text("/path/to/tasks-backup.db");
    f.ui.type_text("/definitely/not/here.db");
    f.ui.click_text("Restore from path");
    click_last(&mut f.ui, "Restore");
    assert_eq!(all_tasks(&f.app).len(), 5);
    assert!(has_text_containing(&f.ui, "Invalid backup"));
}

#[test]
fn long_lists_scroll_with_the_mouse_wheel() {
    let mut f = start(false);
    for index in 0..30 {
        add_task(&f.app, &format!("Task number {index:02}"));
    }
    f.app.navigate(Page::Tasks);
    f.ui.pump();
    let last = |ui: &Harness| last_text(ui, "Task number 29").map(|rect| rect.y);
    assert!(
        last(&f.ui).unwrap() > 780.0,
        "the last task starts below the window"
    );
    for _ in 0..12 {
        f.ui.scroll_at(700.0, 400.0, -200.0);
    }
    let after = last(&f.ui).unwrap();
    assert!(
        after < 780.0,
        "scrolling brought it into view (y = {after})"
    );
    f.ui.scroll_at(700.0, 400.0, 100_000.0);
    assert!(
        last(&f.ui).unwrap() > 780.0,
        "scrolling back up moves it out again"
    );
}

#[test]
fn notifications_can_be_dismissed() {
    let mut f = start(false);
    f.app.notify(app::NoticeKind::Info, "Hello there");
    f.ui.pump();
    assert!(has_text(&f.ui, "Hello there"));
    f.ui.click_text("Dismiss");
    assert!(!has_text(&f.ui, "Hello there"));
}

#[test]
fn modals_fade_in_and_out_when_animations_are_on() {
    use std::{thread, time::Duration};

    let mut f = start(false);
    animation::set_enabled(true);
    f.ui.click_text("+ New task");
    assert_eq!(f.ui.overlay_count(), 1);
    thread::sleep(Duration::from_millis(300)); // the fade-in ticks arrive from a helper thread
    f.ui.pump();

    click_last(&mut f.ui, "Cancel");
    assert_eq!(f.ui.overlay_count(), 1, "the dialog is still fading out");
    thread::sleep(Duration::from_millis(300));
    f.ui.pump();
    f.ui.pump();
    assert_eq!(f.ui.overlay_count(), 0, "it closed when the fade finished");
    animation::set_enabled(false);
}
