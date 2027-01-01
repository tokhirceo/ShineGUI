//! Loading and caching of application assets.

use std::{
    cell::RefCell,
    collections::HashMap,
    error::Error as StdError,
    fmt,
    path::{Path, PathBuf},
    rc::Rc,
};

/// A source of asset bytes loaded from disk or embedded in the binary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssetSource {
    /// Reads bytes from a filesystem path.
    Path(PathBuf),
    /// Uses a compile-time embedded byte slice.
    Embedded(&'static [u8]),
}

impl AssetSource {
    /// Reads the asset contents into memory.
    pub fn read_bytes(&self) -> Result<Vec<u8>, AssetError> {
        match self {
            Self::Path(path) => std::fs::read(path).map_err(AssetError::from),
            Self::Embedded(bytes) => Ok(bytes.to_vec()),
        }
    }
}

/// Asset-related errors surfaced to callers.
#[derive(Debug)]
pub struct AssetError {
    message: String,
    source: Option<Box<dyn StdError + Send + Sync + 'static>>,
}

impl AssetError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            source: None,
        }
    }
}

impl fmt::Display for AssetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl StdError for AssetError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source.as_deref().map(|source| source as _)
    }
}

impl From<std::io::Error> for AssetError {
    fn from(error: std::io::Error) -> Self {
        let mut asset_error = Self::new("asset IO error");
        asset_error.source = Some(Box::new(error));
        asset_error
    }
}

/// A loaded font asset with its raw bytes and a family label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontAsset {
    bytes: Vec<u8>,
    family_name: String,
}

impl FontAsset {
    /// Creates a new font asset from raw byte data.
    pub fn new(bytes: Vec<u8>, family_name: impl Into<String>) -> Self {
        Self {
            bytes,
            family_name: family_name.into(),
        }
    }

    /// Loads a font from a filesystem path.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, AssetError> {
        let path = path.as_ref();
        let bytes = AssetSource::Path(path.to_path_buf()).read_bytes()?;
        let family_name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Embedded Font")
            .to_string();
        Ok(Self::new(bytes, family_name))
    }

    /// Loads a font from embedded bytes.
    pub fn from_bytes(bytes: &'static [u8]) -> Result<Self, AssetError> {
        Ok(Self::new(bytes.to_vec(), "Embedded Font"))
    }

    /// Overrides the displayed family name used by the client app.
    pub fn with_family_name(mut self, family_name: impl Into<String>) -> Self {
        self.family_name = family_name.into();
        self
    }

    /// Returns the raw font bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Returns the font family label.
    pub fn family_name(&self) -> &str {
        &self.family_name
    }

    /// Registers the font into a `fontdb::Database` so a `FontSystem` can use it.
    pub fn register(&self, database: &mut cosmic_text::fontdb::Database) -> Result<(), AssetError> {
        database.load_font_data(self.bytes.clone());
        Ok(())
    }
}

/// A simple cache for source bytes and font assets.
#[derive(Clone, Debug, Default)]
pub struct AssetCache {
    cache: Rc<RefCell<HashMap<String, Vec<u8>>>>,
}

impl AssetCache {
    /// Creates an empty asset cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads a source into the cache and returns its bytes.
    pub fn load(&self, source: AssetSource) -> Result<Vec<u8>, AssetError> {
        let key = match &source {
            AssetSource::Path(path) => path.to_string_lossy().into_owned(),
            AssetSource::Embedded(bytes) => format!("embedded:{:p}", bytes.as_ptr()),
        };

        if let Some(bytes) = self.cache.borrow().get(&key).cloned() {
            return Ok(bytes);
        }

        let bytes = source.read_bytes()?;
        self.cache.borrow_mut().insert(key, bytes.clone());
        Ok(bytes)
    }

    /// Loads and caches a font asset from a source.
    pub fn load_font(&self, source: AssetSource) -> Result<FontAsset, AssetError> {
        let bytes = self.load(source.clone())?;
        let family_name = match source {
            AssetSource::Path(path) => path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("Embedded Font")
                .to_string(),
            AssetSource::Embedded(_) => "Embedded Font".to_string(),
        };
        Ok(FontAsset::new(bytes, family_name))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{AssetCache, AssetSource, FontAsset};

    #[test]
    fn asset_source_reads_embedded_or_path_data() {
        let embedded = AssetSource::Embedded(b"embedded-font-data");
        let bytes = embedded.read_bytes().unwrap();
        assert_eq!(bytes, b"embedded-font-data");

        let path = PathBuf::from("tests/fonts/FiraMono-Medium.ttf");
        let from_path = AssetSource::Path(path);
        let loaded = from_path.read_bytes().unwrap();
        assert!(!loaded.is_empty());
    }

    #[test]
    fn font_asset_loads_and_registers_local_font_data() {
        let asset = FontAsset::from_path("tests/fonts/FiraMono-Medium.ttf")
            .unwrap()
            .with_family_name("Fira Mono");
        let mut database = cosmic_text::fontdb::Database::new();

        asset.register(&mut database).unwrap();
        assert!(!asset.bytes().is_empty());
        assert_eq!(asset.family_name(), "Fira Mono");

        let cache = AssetCache::new();
        let cached = cache.load_font(AssetSource::Path("tests/fonts/FiraMono-Medium.ttf".into()));
        assert!(cached.is_ok());
    }
}
