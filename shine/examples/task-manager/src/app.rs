//! Application state shared by every page, and the root widget.

use std::rc::Rc;

use shine::{
    core::{BuildContext, Child, Widget},
    prelude::*,
    theme::Theme,
    widgets::ThemeScope,
};

use crate::{
    components::{navbar::navbar, notification::notification_bar, sidebar::sidebar},
    config::AppConfig,
    error::Result,
    models::TaskFilter,
    pages,
    services::{Period, Preferences, Services, ThemeMode},
    utils::date::{Date, display_date, display_time},
};

/// The top-level screens.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Page {
    Dashboard,
    Tasks,
    Calendar,
    Categories,
    Analytics,
    Settings,
}

impl Page {
    pub const ALL: [Page; 6] = [
        Self::Dashboard,
        Self::Tasks,
        Self::Calendar,
        Self::Categories,
        Self::Analytics,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Tasks => "Tasks",
            Self::Calendar => "Calendar",
            Self::Categories => "Categories",
            Self::Analytics => "Analytics",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoticeKind {
    Success,
    Error,
    Info,
}

/// A message shown in the notification bar until dismissed or replaced.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CalendarView {
    #[default]
    Month,
    Week,
    Day,
}

/// State of the Tasks page filters.
pub struct TasksUi {
    pub filter: State<TaskFilter>,
    pub search: TextController,
    pub from: TextController,
    pub to: TextController,
}

/// State of the Calendar page.
pub struct CalendarUi {
    pub view: State<CalendarView>,
    pub anchor: State<Date>,
    pub selected: State<Date>,
}

/// One scroll position per page, so pages keep their place across rebuilds.
#[derive(Default)]
pub struct Scrolls {
    pub dashboard: ScrollController,
    pub tasks: ScrollController,
    pub calendar: ScrollController,
    pub categories: ScrollController,
    pub analytics: ScrollController,
    pub settings: ScrollController,
}

pub struct AppState {
    pub services: Services,
    pub config: AppConfig,
    pub page: State<Page>,
    /// Bumped after every data change; pages watch it and reload.
    pub version: State<u64>,
    pub prefs: State<Preferences>,
    pub theme: State<Theme>,
    pub notice: State<Option<Notice>>,
    pub tasks_ui: TasksUi,
    pub calendar_ui: CalendarUi,
    pub analytics_period: State<Period>,
    pub scrolls: Scrolls,
    /// The file path typed into Settings → restore.
    pub restore_path: TextController,
}

pub type Shared = Rc<AppState>;

pub fn theme_for(mode: ThemeMode) -> Theme {
    match mode {
        ThemeMode::Light => Theme::light(),
        ThemeMode::Dark => Theme::dark(),
    }
}

impl AppState {
    pub fn new(services: Services, config: AppConfig) -> Shared {
        let prefs = services.settings.load().unwrap_or_default();
        let today = services.clock.today();
        Rc::new(Self {
            theme: State::new(theme_for(prefs.theme)),
            prefs: State::new(prefs),
            page: State::new(Page::Dashboard),
            version: State::new(0),
            notice: State::new(None),
            tasks_ui: TasksUi {
                filter: State::new(TaskFilter::default()),
                search: TextController::new(""),
                from: TextController::new(""),
                to: TextController::new(""),
            },
            calendar_ui: CalendarUi {
                view: State::new(CalendarView::Month),
                anchor: State::new(today),
                selected: State::new(today),
            },
            analytics_period: State::new(Period::Week),
            scrolls: Scrolls::default(),
            restore_path: TextController::new(""),
            services,
            config,
        })
    }

    pub fn today(&self) -> Date {
        self.services.clock.today()
    }

    pub fn navigate(&self, page: Page) {
        self.page.set_if_changed(page);
    }

    /// Tells every page that stored data changed.
    pub fn refresh(&self) {
        let current = shine::state::untracked(|| self.version.get());
        self.version.set(current + 1);
    }

    pub fn notify(&self, kind: NoticeKind, text: impl Into<String>) {
        self.notice.set(Some(Notice {
            kind,
            text: text.into(),
        }));
    }

    pub fn dismiss_notice(&self) {
        self.notice.set(None);
    }

    /// Unwraps `result`; on error shows it in the notification bar and returns `None`.
    pub fn report<T>(&self, result: Result<T>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) => {
                self.notify(NoticeKind::Error, error.to_string());
                None
            }
        }
    }

    pub fn fmt_date(&self, iso: &str) -> String {
        display_date(iso, self.prefs.get().date_format)
    }

    /// `date time` for a stored UTC timestamp.
    pub fn fmt_timestamp(&self, timestamp: &str) -> String {
        let prefs = self.prefs.get();
        format!(
            "{} {}",
            display_date(timestamp, prefs.date_format),
            display_time(timestamp, prefs.time_format)
        )
    }

    /// Changes preferences, persists them and applies the theme.
    pub fn update_prefs(&self, change: impl FnOnce(&mut Preferences)) {
        let mut prefs = self.prefs.get();
        change(&mut prefs);
        if self.report(self.services.settings.save(prefs)).is_some() {
            self.theme.set(theme_for(prefs.theme));
            self.prefs.set(prefs);
        }
    }

    pub fn set_theme(&self, mode: ThemeMode) {
        self.update_prefs(|prefs| prefs.theme = mode);
    }

    /// Controller for opening dialogs; entries inherit the current theme.
    pub fn overlay(&self) -> OverlayController {
        let scope = Scope::new();
        scope.provide(self.theme.get());
        OverlayController::current(&scope).expect("a UI runtime exists once the app is running")
    }
}

/// The root widget: theme scope around the shell.
pub fn root(app: Shared) -> ThemeScope {
    ThemeScope::reactive(app.theme.clone()).child_builder(move || AppShell { app: app.clone() })
}

/// Sidebar + (navbar, page, notification bar).
struct AppShell {
    app: Shared,
}

impl Widget for AppShell {
    fn build(&self, context: &mut BuildContext) -> Vec<Child> {
        // Resolve theme-dependent defaults against the scoped theme.
        context.theme().with(|| self.children())
    }

    fn children(&self) -> Vec<Child> {
        let app = &self.app;
        let page = app.page.get();
        let mut main: Vec<Child> = vec![
            Box::new(navbar(app, page)),
            Box::new(expanded_page(app, page)),
        ];
        if let Some(bar) = notification_bar(app) {
            main.push(Box::new(bar));
        }
        vec![Box::new(
            Container::new()
                .background(Theme::current().colors().background)
                .child(
                    Row::new()
                        .child(sidebar(app, page))
                        .child(Expanded::new().child(Column::new().children(main))),
                ),
        )]
    }
}

fn expanded_page(app: &Shared, page: Page) -> Expanded {
    let app = app.clone();
    let expanded = Expanded::new();
    match page {
        Page::Dashboard => expanded.child(pages::dashboard::DashboardPage::new(app)),
        Page::Tasks => expanded.child(pages::tasks::TasksPage::new(app)),
        Page::Calendar => expanded.child(pages::calendar::CalendarPage::new(app)),
        Page::Categories => expanded.child(pages::categories::CategoriesPage::new(app)),
        Page::Analytics => expanded.child(pages::analytics::AnalyticsPage::new(app)),
        Page::Settings => expanded.child(pages::settings::SettingsPage::new(app)),
    }
}
