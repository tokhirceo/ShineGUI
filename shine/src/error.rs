//! Public error type returned by fallible Shine operations.

use std::{error::Error as StdError, fmt};

/// An error returned by a Shine operation.
#[non_exhaustive]
#[derive(Debug)]
pub enum Error {
    /// An error from the platform windowing or rendering backend.
    Platform(Box<dyn StdError>),
    /// An error from a runtime operation such as a rebuild loop.
    Runtime(String),
    /// An optional platform capability is not available.
    Unsupported(crate::platform::Capability),
    /// Loading an asset (font, file) failed.
    Asset(crate::assets::AssetError),
    /// Rendering a frame failed.
    Render(crate::render::RenderError),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Platform(error) => write!(formatter, "platform error: {error}"),
            Self::Runtime(message) => write!(formatter, "runtime error: {message}"),
            Self::Unsupported(capability) => {
                write!(formatter, "{capability} is not supported on this platform")
            }
            Self::Asset(error) => write!(formatter, "asset error: {error}"),
            Self::Render(error) => write!(formatter, "render error: {error}"),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Platform(error) => Some(error.as_ref()),
            Self::Asset(error) => Some(error),
            Self::Render(error) => Some(error),
            Self::Runtime(_) | Self::Unsupported(_) => None,
        }
    }
}

impl From<Box<dyn StdError>> for Error {
    fn from(error: Box<dyn StdError>) -> Self {
        Self::Platform(error)
    }
}

impl From<crate::assets::AssetError> for Error {
    fn from(error: crate::assets::AssetError) -> Self {
        Self::Asset(error)
    }
}

impl From<crate::render::RenderError> for Error {
    fn from(error: crate::render::RenderError) -> Self {
        Self::Render(error)
    }
}

impl From<crate::platform::PlatformError> for Error {
    fn from(error: crate::platform::PlatformError) -> Self {
        match error {
            crate::platform::PlatformError::Unsupported(capability) => {
                Self::Unsupported(capability)
            }
            crate::platform::PlatformError::Failed(message) => Self::Platform(message.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{error::Error as StdError, io};

    use super::Error;

    #[test]
    fn platform_error_preserves_its_message_and_source() {
        let error = Error::from(Box::new(io::Error::other("window failed")) as Box<dyn StdError>);

        assert_eq!(error.to_string(), "platform error: window failed");
        assert!(error.source().is_some());
    }
}
