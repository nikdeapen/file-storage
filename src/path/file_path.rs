use crate::StoragePath;

/// A file path.
#[must_use]
#[derive(Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub struct FilePath {
    path: StoragePath,
}

impl FilePath {
    //! Construction

    /// Creates the [FilePath].
    ///
    /// # Contract
    /// - The `path` must be a file path. See `StoragePath::is_file`.
    pub(crate) fn new(path: StoragePath) -> Self {
        debug_assert!(path.is_file());
        Self { path }
    }
}

impl FilePath {
    //! Storage Path

    /// Gets the storage path.
    #[must_use]
    pub fn path(&self) -> &StoragePath {
        &self.path
    }

    /// Converts the file path to a storage path.
    pub fn into_path(self) -> StoragePath {
        self.path
    }
}
