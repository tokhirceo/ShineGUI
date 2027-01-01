//! Business rules on top of the repositories: validation, status transitions, statistics.

pub mod category_service;
pub mod settings_service;
pub mod statistics_service;
pub mod tag_service;
pub mod task_service;

use std::rc::Rc;

pub use category_service::CategoryService;
pub use settings_service::{Preferences, SettingsService, ThemeMode};
pub use statistics_service::{DashboardStats, Period, SeriesPoint, StatisticsService};
pub use tag_service::TagService;
pub use task_service::TaskService;

use crate::{
    database::Database,
    utils::date::{Date, now_timestamp},
};

/// The source of "now". Injected so tests can pin the date.
#[derive(Clone)]
pub struct Clock(Rc<dyn Fn() -> (Date, String)>);

impl Clock {
    /// The system clock (UTC).
    pub fn system() -> Self {
        Self(Rc::new(|| (Date::today(), now_timestamp())))
    }

    /// A clock stuck at `date` and `time` (`HH:MM:SS`).
    pub fn fixed(date: Date, time: &str) -> Self {
        let timestamp = format!("{} {time}", date.to_iso());
        Self(Rc::new(move || (date, timestamp.clone())))
    }

    pub fn today(&self) -> Date {
        (self.0)().0
    }

    /// The current UTC timestamp, `YYYY-MM-DD HH:MM:SS`.
    pub fn now(&self) -> String {
        (self.0)().1
    }
}

/// Every service, sharing one database and one clock.
pub struct Services {
    pub db: Rc<Database>,
    pub clock: Clock,
    pub tasks: TaskService,
    pub categories: CategoryService,
    pub tags: TagService,
    pub stats: StatisticsService,
    pub settings: SettingsService,
}

impl Services {
    pub fn new(db: Rc<Database>, clock: Clock) -> Self {
        Self {
            tasks: TaskService::new(db.clone(), clock.clone()),
            categories: CategoryService::new(db.clone(), clock.clone()),
            tags: TagService::new(db.clone()),
            stats: StatisticsService::new(db.clone(), clock.clone()),
            settings: SettingsService::new(db.clone(), clock.clone()),
            db,
            clock,
        }
    }
}
