use crate::system::local::is_not_found;
use crate::system::LocalListFilesOp;
use crate::Operation::List;
use crate::{Error, FilePath, FolderEntry, FolderPath, StoragePath};
use std::ffi::OsString;
use std::fs::{DirEntry, Metadata};

/// A local list operation.
///
/// # Note
/// - Entries that disappear during the listing are skipped.
/// - Symlinks are followed. A link to a folder is a folder.
/// - Entries that are neither files nor folders, such as sockets, are skipped.
pub(crate) struct LocalListOp {
    root: FolderPath,

    /// The entries left to list, in reverse order.
    entries: Vec<DirEntry>,
}

impl LocalListOp {
    //! Construction

    /// Creates the [LocalListOp].
    pub(crate) fn new(root: FolderPath) -> Result<Self, Error> {
        let entries: Vec<DirEntry> =
            LocalListFilesOp::read_dir(&root, root.path().path(), true, List)?;
        Ok(Self { root, entries })
    }
}

impl LocalListOp {
    //! Entries

    /// Gets the next file or folder.
    fn next_inner(&mut self) -> Option<Result<FolderEntry, Error>> {
        loop {
            let entry: DirEntry = self.entries.pop()?;
            // Windows caches `DirEntry::metadata` from the listing. It would keep a deleted file.
            let metadata: std::io::Result<Metadata> = std::fs::metadata(entry.path());
            match metadata {
                Ok(metadata) if metadata.is_file() || metadata.is_dir() => {
                    return Some(self.to_entry(&entry, metadata.is_dir()));
                }
                // Other entries, such as sockets and FIFOs, are not files. They are skipped.
                Ok(_metadata) => continue,
                Err(e) if is_not_found(&e) => continue,
                Err(e) => return Some(Err(Error::from_source(self.root.clone(), List, e))),
            }
        }
    }

    /// Converts the `entry` to a file or a folder.
    fn to_entry(&self, entry: &DirEntry, is_folder: bool) -> Result<FolderEntry, Error> {
        let name: OsString = entry.file_name();
        let name: &str = name.to_str().ok_or_else(|| {
            Error::from_message(self.root.clone(), List, "the listed name is not UTF-8")
        })?;
        let path: StoragePath = self.root.clone_append(name);
        if is_folder {
            return Ok(FolderEntry::Folder(path.make_folder()));
        }
        let file: FilePath = path.to_file().map_err(|error| {
            Error::from_message(
                self.root.clone(),
                List,
                format!("the listed path is a folder path: {}", error.path()),
            )
        })?;
        Ok(FolderEntry::File(file))
    }
}

impl Iterator for LocalListOp {
    type Item = Result<FolderEntry, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        let next: Option<Result<FolderEntry, Error>> = self.next_inner();
        if matches!(next, Some(Err(_))) {
            self.entries.clear();
        }
        next
    }
}
