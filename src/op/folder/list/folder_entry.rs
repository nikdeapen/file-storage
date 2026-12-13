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
