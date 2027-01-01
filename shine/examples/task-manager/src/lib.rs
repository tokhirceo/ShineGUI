//! An offline desktop task manager built with the Shine GUI framework and SQLite.
//!
//! The data layer (`database`, `models`, `repositories`, `services`) has no GUI dependency and
//! is tested on its own; `pages` and `components` build the interface from Shine widgets.

pub mod app;
pub mod components;
pub mod config;
pub mod database;
pub mod error;
pub mod models;
pub mod pages;
pub mod repositories;
pub mod services;
pub mod utils;
