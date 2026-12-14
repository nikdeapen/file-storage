use crate::{Error, FolderEntry, FolderPath};

/// An in-memory list operation.
pub(crate) struct MemoryListOp {
    root: FolderPath,
    entries: std::vec::IntoIter<FolderEntry>,
}

impl MemoryListOp {
    //! Construction

    /// Creates a [MemoryListOp] yielding the sorted `entries` of `root`.
    pub(crate) fn new(root: FolderPath, entries: Vec<FolderEntry>) -> Self {
        Self {
            root,
            entries: entries.into_iter(),
        }
    }

    /// Gets the folder being listed.
    pub(crate) fn root(&self) -> &FolderPath {
        &self.root
    }
}

impl Iterator for MemoryListOp {
    type Item = Result<FolderEntry, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        self.entries.next().map(Ok)
    }
}
