//! SQLite access: connection, migrations and first-run seed data.

mod connection;
pub mod migrations;
pub mod seed;

pub use connection::Database;
