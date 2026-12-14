use crate::{Error, FilePath, FolderPath};

/// An in-memory list-files operation.
pub(crate) struct MemoryListFilesOp {
    root: FolderPath,
    files: std::vec::IntoIter<FilePath>,
}

impl MemoryListFilesOp {
    //! Construction

    /// Creates a [MemoryListFilesOp] yielding the sorted `files` of `root`.
    pub(crate) fn new(root: FolderPath, files: Vec<FilePath>) -> Self {
        Self {
            root,
            files: files.into_iter(),
        }
    }

    /// Gets the folder being listed.
    pub(crate) fn root(&self) -> &FolderPath {
        &self.root
    }
}

impl Iterator for MemoryListFilesOp {
    type Item = Result<FilePath, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        self.files.next().map(Ok)
    }
}
