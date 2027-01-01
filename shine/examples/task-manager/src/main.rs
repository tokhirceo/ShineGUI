//! Task Management — an offline desktop task manager built with the Shine GUI framework.

use std::{error::Error, rc::Rc};

use shine::prelude::{App, Size};
use task_management::{
    app::{self, AppState},
    config::{APP_NAME, AppConfig},
    database::{Database, seed},
    services::{Clock, Services},
};

fn main() -> Result<(), Box<dyn Error>> {
    let config = AppConfig::load();
    let database = Rc::new(Database::open(&config.database_path())?);
    let clock = Clock::system();
    seed::seed_defaults(&database, clock.today(), &clock.now())?;
    let state = AppState::new(Services::new(database, clock), config);

    App::new()
        .title(APP_NAME)
        .window_size(Size::new(1200.0, 780.0))
        .min_window_size(Size::new(900.0, 700.0))
        .root(app::root(state))
        .run()?;
    Ok(())
}
