use crate::LocalListOp;
#[cfg(feature = "memory")]
use crate::MemoryListOp;
#[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
use crate::S3ListOp;
use crate::{Error, FolderEntry, GlobFilter};
use std::fmt::{Debug, Formatter};
use std::iter::FusedIterator;

/// A list operation.
#[must_use]
pub struct ListOp {
    inner: ListOpInner,
    filter: Option<GlobFilter>,
}

/// A file-system-specific list operation.
pub(in crate::op) enum ListOpInner {
    /// A local list operation.
    Local(LocalListOp),

    /// An in-memory list operation.
    #[cfg(feature = "memory")]
    Memory(MemoryListOp),

    /// An S3 API list operation, such as on Cloudflare R2 or AWS S3.
    #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
    S3(S3ListOp),
}

impl ListOp {
    //! Construction

    /// Creates the [ListOp] from a file-system-specific `list` operation.
    pub(in crate::op) fn new<I>(op: I) -> Self
    where
        I: Into<ListOpInner>,
    {
        Self {
            inner: op.into(),
            filter: None,
        }
    }

    /// Attaches a glob `filter` to this [ListOp].
    pub(in crate::op) fn with_filter(mut self, filter: GlobFilter) -> Self {
        self.filter = Some(filter);
        self
    }
}

impl From<LocalListOp> for ListOpInner {
    fn from(op: LocalListOp) -> Self {
        Self::Local(op)
    }
}

#[cfg(feature = "memory")]
impl From<MemoryListOp> for ListOpInner {
    fn from(op: MemoryListOp) -> Self {
        Self::Memory(op)
    }
}

#[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
impl From<S3ListOp> for ListOpInner {
    fn from(op: S3ListOp) -> Self {
        Self::S3(op)
    }
}

impl Debug for ListOp {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let folder = match &self.inner {
            ListOpInner::Local(op) => op.root(),
            #[cfg(feature = "memory")]
            ListOpInner::Memory(op) => op.root(),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            ListOpInner::S3(op) => op.root(),
        };
        f.debug_struct("ListOp")
            .field("folder", folder)
            .finish_non_exhaustive()
    }
}

impl Iterator for ListOp {
    type Item = Result<FolderEntry, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let item = match &mut self.inner {
                ListOpInner::Local(op) => op.next(),
                #[cfg(feature = "memory")]
                ListOpInner::Memory(op) => op.next(),
                #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
                ListOpInner::S3(op) => op.next(),
            }?;
            match (&self.filter, &item) {
                (Some(filter), Ok(FolderEntry::File(file)))
                    if !filter.matches_file(file.as_str()) => {}
                (Some(filter), Ok(FolderEntry::Folder(folder)))
                    if !filter.matches_folder(folder.as_str()) => {}
                _ => return Some(item),
            }
        }
    }
}

impl FusedIterator for ListOp {}

#[cfg(test)]
mod tests {
    use crate::ListOp;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn list_op_is_send_and_sync() {
        assert_send_sync::<ListOp>();
    }
}
