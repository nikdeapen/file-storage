use crate::{FilePath, FolderPath, StoragePath};

/// A file or folder directly in a folder.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub enum FolderEntry {
    /// A file.
    File(FilePath),

    /// A folder.
    Folder(FolderPath),
}

impl FolderEntry {
    //! Properties

    /// Gets the path of the entry.
    #[must_use]
    pub fn path(&self) -> &StoragePath {
        match self {
            Self::File(file) => file.path(),
            Self::Folder(folder) => folder.path(),
        }
    }
}
