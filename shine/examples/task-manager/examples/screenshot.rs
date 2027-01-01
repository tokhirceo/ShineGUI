//! Renders a page headlessly to a PPM image (for documentation and visual checks).
//!
//! `cargo run --example screenshot -- <page> <out.ppm> [dark] [task-modal|category-modal|confirm]`
//! Pages: dashboard, tasks, calendar, categories, analytics, settings.

use std::{fs, rc::Rc};

use shine::{
    core::{Element, Size},
    render::{RenderTarget, Renderer, SoftwareRenderer},
    runtime::UiRuntime,
};
use task_management::{
    app::{self, AppState, Page},
    components::{category_modal, confirmation_modal, task_modal},
    config::AppConfig,
    database::{Database, seed},
    services::{Clock, Services, ThemeMode},
    utils::{animation, date::Date},
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let page = match args.first().map(String::as_str) {
        Some("tasks") => Page::Tasks,
        Some("calendar") => Page::Calendar,
        Some("categories") => Page::Categories,
        Some("analytics") => Page::Analytics,
        Some("settings") => Page::Settings,
        _ => Page::Dashboard,
    };
    let out = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "screenshot.ppm".into());
    let flags: Vec<&str> = args.iter().skip(2).map(String::as_str).collect();

    animation::set_enabled(false);
    let today = Date::new(2025, 3, 31).unwrap();
    let clock = Clock::fixed(today, "09:00:00");
    let db = Rc::new(Database::open_in_memory().unwrap());
    seed::seed_defaults(&db, today, &clock.now()).unwrap();
    let state = AppState::new(
        Services::new(db, clock),
        AppConfig::with_data_dir(std::env::temp_dir().join("tm-shot")),
    );
    state.navigate(page);
    if flags.contains(&"dark") {
        state.set_theme(ThemeMode::Dark);
    }

    let (width, height) = (1200_u32, 780_u32);
    let mut runtime = UiRuntime::new(Element::new(app::root(state.clone())));
    runtime.set_viewport(Size::new(width as f32, height as f32));
    runtime.frame().unwrap();
    if flags.contains(&"task-modal") {
        task_modal::open(&state, None, None);
    } else if flags.contains(&"category-modal") {
        category_modal::open(&state, None);
    } else if flags.contains(&"confirm") {
        confirmation_modal::confirm(
            &state,
            "Delete task?",
            "\"Buy groceries\" will be permanently deleted.".into(),
            "Delete",
            || {},
        );
    }
    let frame = runtime.frame().unwrap().expect("a frame");

    let mut target = RenderTarget::new(width, height).unwrap();
    SoftwareRenderer
        .render(frame.display_list(), &mut target, 1.0)
        .expect("render");
    let mut data = format!("P6\n{width} {height}\n255\n").into_bytes();
    for pixel in target.pixels() {
        data.extend_from_slice(&[pixel.r, pixel.g, pixel.b]);
    }
    fs::write(&out, data).unwrap();
    println!("wrote {out}");
}
