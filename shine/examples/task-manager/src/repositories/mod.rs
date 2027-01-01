//! SQL access, one repository per aggregate. Repositories know SQL, not business rules.

pub mod category_repository;
pub mod settings_repository;
pub mod statistics_repository;
pub mod tag_repository;
pub mod task_repository;

pub use category_repository::CategoryRepository;
pub use settings_repository::SettingsRepository;
pub use statistics_repository::{Bucket, Counts, StatisticsRepository};
pub use tag_repository::TagRepository;
pub use task_repository::TaskRepository;
