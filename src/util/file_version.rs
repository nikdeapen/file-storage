use std::fmt::{Display, Formatter};

/// The version of a file, such as a Cloudflare R2 ETag.
///
/// # Note
/// - A version changes when the file's content changes. It is opaque.
/// - Local files have no versions.
#[must_use]
#[derive(Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub struct FileVersion {
    version: String,
}

impl FileVersion {
    //! Construction

    /// Creates the [FileVersion], such as from a version saved earlier.
    pub fn new<S>(version: S) -> Self
    where
        S: Into<String>,
    {
        Self {
            version: version.into(),
        }
    }
}

impl FileVersion {
    //! Properties

    /// Gets the version as a string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.version
    }
}

impl Display for FileVersion {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.version)
    }
}
