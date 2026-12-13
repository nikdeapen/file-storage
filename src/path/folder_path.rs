use crate::StoragePath;

/// A folder path.
///
/// # Example
/// ```
/// use file_storage::FolderPath;
///
/// let folder = FolderPath::temp()?;
/// folder.clone_append("a.txt").into_file()?.write_data("a")?;
/// folder.clone_append("sub/b.txt").into_file()?.write_data("b")?;
///
/// let entries = folder.list_as_vec()?;
/// assert_eq!(entries.len(), 2);
/// assert!(entries[0].is_file());
/// assert!(entries[1].is_folder());
///
/// let files = folder.list_files_as_vec()?;
/// assert_eq!(files.len(), 2);
///
/// folder.delete_files()?;
/// std::fs::remove_dir(folder.as_str())?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
#[derive(Clone, Ord, PartialOrd, Eq, PartialEq, Hash)]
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
