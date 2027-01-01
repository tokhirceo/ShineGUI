//! The application error type.

use std::{error::Error as StdError, fmt, io};

use rusqlite::ErrorCode;

use crate::utils::validation::ValidationErrors;

/// Everything that can go wrong below the UI.
#[derive(Debug)]
pub enum AppError {
    /// Input rejected before reaching the database; shown next to form fields.
    Validation(ValidationErrors),
    /// The record does not exist (any more).
    NotFound(&'static str),
    /// A uniqueness or reference rule was violated.
    Conflict(String),
    /// A database failure.
    Database(rusqlite::Error),
    /// A file-system failure (backup, restore, data directory).
    Io(io::Error),
    /// A backup or restore file is not usable.
    InvalidBackup(String),
}

pub type Result<T> = std::result::Result<T, AppError>;

impl fmt::Display for AppError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(errors) => {
                let messages: Vec<_> = errors.iter().map(|(_, message)| message).collect();
                write!(formatter, "Invalid input: {}", messages.join("; "))
            }
            Self::NotFound(what) => write!(formatter, "{what} was not found"),
            Self::Conflict(message) => formatter.write_str(message),
            Self::Database(error) => write!(formatter, "Database error: {error}"),
            Self::Io(error) => write!(formatter, "File error: {error}"),
            Self::InvalidBackup(message) => write!(formatter, "Invalid backup: {message}"),
        }
    }
}

impl StdError for AppError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Database(error) => Some(error),
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        if let rusqlite::Error::SqliteFailure(failure, _) = &error
            && failure.code == ErrorCode::ConstraintViolation
        {
            return match failure.extended_code {
                2067 | 1555 => Self::Conflict("An item with this name already exists".into()),
                787 => Self::Conflict("This item refers to something that does not exist".into()),
                _ => Self::Database(error),
            };
        }
        Self::Database(error)
    }
}

impl From<io::Error> for AppError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<ValidationErrors> for AppError {
    fn from(errors: ValidationErrors) -> Self {
        Self::Validation(errors)
    }
}
