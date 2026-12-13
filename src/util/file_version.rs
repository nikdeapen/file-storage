use std::borrow::Borrow;
use std::fmt::{Display, Formatter};

/// The version of a file, such as an S3 ETag.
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

impl AsRef<str> for FileVersion {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl Borrow<str> for FileVersion {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl From<String> for FileVersion {
    fn from(version: String) -> Self {
        Self { version }
    }
}

impl From<&str> for FileVersion {
    fn from(version: &str) -> Self {
        Self::new(version)
    }
}

impl From<FileVersion> for String {
    fn from(version: FileVersion) -> Self {
        version.version
    }
}

impl Display for FileVersion {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.version)
    }
}

#[cfg(test)]
mod tests {
    use crate::FileVersion;
    use std::collections::HashSet;

    #[test]
    fn conversions_and_borrow() {
        let from_str: FileVersion = FileVersion::from("\"v1\"");
        let from_string: FileVersion = FileVersion::from("\"v1\"".to_string());
        assert_eq!(from_str, from_string);
        assert_eq!(from_str.as_ref(), "\"v1\"");

        let mut set: HashSet<FileVersion> = HashSet::default();
        set.insert(from_str.clone());
        assert!(set.contains("\"v1\""));

        assert_eq!(String::from(from_str), "\"v1\"");
    }
}
