use crate::{FilePath, FolderPath, StoragePath};
use std::cmp::Ordering;

/// A file or folder directly in a folder.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub enum FolderEntry {
    /// A file.
    File(FilePath),

    /// A folder.
    Folder(FolderPath),
}

impl Ord for FolderEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        self.path().cmp(other.path())
    }
}

impl PartialOrd for FolderEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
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

    /// Converts the entry into its storage path.
    pub fn into_path(self) -> StoragePath {
        match self {
            Self::File(file) => file.into_path(),
            Self::Folder(folder) => folder.into_path(),
        }
    }

    /// Checks if the entry is a file.
    #[must_use]
    pub fn is_file(&self) -> bool {
        matches!(self, Self::File(_))
    }

    /// Checks if the entry is a folder.
    #[must_use]
    pub fn is_folder(&self) -> bool {
        matches!(self, Self::Folder(_))
    }

    /// Gets the file path if the entry is a file.
    #[must_use]
    pub fn as_file(&self) -> Option<&FilePath> {
        match self {
            Self::File(file) => Some(file),
            Self::Folder(_) => None,
        }
    }

    /// Gets the folder path if the entry is a folder.
    #[must_use]
    pub fn as_folder(&self) -> Option<&FolderPath> {
        match self {
            Self::File(_) => None,
            Self::Folder(folder) => Some(folder),
        }
    }

    /// Converts the entry into its file path if it is a file.
    #[must_use]
    pub fn into_file(self) -> Option<FilePath> {
        match self {
            Self::File(file) => Some(file),
            Self::Folder(_) => None,
        }
    }

    /// Converts the entry into its folder path if it is a folder.
    #[must_use]
    pub fn into_folder(self) -> Option<FolderPath> {
        match self {
            Self::File(_) => None,
            Self::Folder(folder) => Some(folder),
        }
    }
}

impl AsRef<StoragePath> for FolderEntry {
    fn as_ref(&self) -> &StoragePath {
        self.path()
    }
}

impl From<FolderEntry> for StoragePath {
    fn from(entry: FolderEntry) -> Self {
        entry.into_path()
    }
}

#[cfg(test)]
mod tests {
    use crate::{FolderEntry, StoragePath};

    #[test]
    fn ord_compares_by_path_bytes() {
        let a: FolderEntry =
            FolderEntry::File(StoragePath::parse("/a").unwrap().into_file().unwrap());
        let b_txt: FolderEntry =
            FolderEntry::File(StoragePath::parse("/b.txt").unwrap().into_file().unwrap());
        let b_dir: FolderEntry =
            FolderEntry::Folder(StoragePath::parse("/b/").unwrap().into_folder().unwrap());
        let c: FolderEntry =
            FolderEntry::File(StoragePath::parse("/c").unwrap().into_file().unwrap());

        let mut entries: Vec<FolderEntry> =
            vec![c.clone(), b_dir.clone(), a.clone(), b_txt.clone()];
        entries.sort();
        assert_eq!(entries, [a, b_txt, b_dir, c]);
    }
}
