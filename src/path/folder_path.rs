use crate::StoragePath;

/// A folder path.
#[must_use]
#[derive(Clone, Ord, PartialOrd, Eq, PartialEq, Hash, Debug)]
pub struct FolderPath {
    path: StoragePath,
}

impl FolderPath {
    //! Construction

    /// Creates the [FolderPath].
    ///
    /// # Contract
    /// - The `path` must be a folder path. See `StoragePath::is_folder`.
    pub(crate) fn new(path: StoragePath) -> Self {
        debug_assert!(path.is_folder());
        Self { path }
    }
}

impl FolderPath {
    //! Storage Path

    /// Gets the storage path.
    #[must_use]
    pub fn path(&self) -> &StoragePath {
        &self.path
    }

    /// Converts the folder path to a storage path.
    pub fn into_path(self) -> StoragePath {
        self.path
    }
}
