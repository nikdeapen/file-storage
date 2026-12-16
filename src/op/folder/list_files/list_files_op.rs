use crate::LocalListFilesOp;
#[cfg(feature = "memory")]
use crate::MemoryListFilesOp;
#[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
use crate::S3ListFilesOp;
use crate::{Error, FilePath, GlobFilter};
use std::fmt::{Debug, Formatter};
use std::iter::FusedIterator;

/// A list-files operation.
#[must_use]
pub struct ListFilesOp {
    inner: ListFilesOpInner,
    filter: Option<GlobFilter>,
}

/// A file-system-specific list-files operation.
pub(in crate::op) enum ListFilesOpInner {
    /// A local list-files operation.
    Local(LocalListFilesOp),

    /// An in-memory list-files operation.
    #[cfg(feature = "memory")]
    Memory(MemoryListFilesOp),

    /// An S3 API list-files operation, such as on Cloudflare R2 or AWS S3.
    #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
    S3(S3ListFilesOp),
}

impl ListFilesOp {
    //! Construction

    /// Creates the [ListFilesOp] from a file-system-specific `list_files` operation.
    pub(in crate::op) fn new<I>(op: I) -> Self
    where
        I: Into<ListFilesOpInner>,
    {
        Self {
            inner: op.into(),
            filter: None,
        }
    }

    /// Attaches a glob `filter` to this [ListFilesOp].
    pub(in crate::op) fn with_filter(mut self, filter: GlobFilter) -> Self {
        self.filter = Some(filter);
        self
    }
}

impl From<LocalListFilesOp> for ListFilesOpInner {
    fn from(op: LocalListFilesOp) -> Self {
        Self::Local(op)
    }
}

#[cfg(feature = "memory")]
impl From<MemoryListFilesOp> for ListFilesOpInner {
    fn from(op: MemoryListFilesOp) -> Self {
        Self::Memory(op)
    }
}

#[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
impl From<S3ListFilesOp> for ListFilesOpInner {
    fn from(op: S3ListFilesOp) -> Self {
        Self::S3(op)
    }
}

impl Debug for ListFilesOp {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let folder = match &self.inner {
            ListFilesOpInner::Local(op) => op.root(),
            #[cfg(feature = "memory")]
            ListFilesOpInner::Memory(op) => op.root(),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            ListFilesOpInner::S3(op) => op.root(),
        };
        f.debug_struct("ListFilesOp")
            .field("folder", folder)
            .finish_non_exhaustive()
    }
}

impl Iterator for ListFilesOp {
    type Item = Result<FilePath, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let item = match &mut self.inner {
                ListFilesOpInner::Local(op) => op.next(),
                #[cfg(feature = "memory")]
                ListFilesOpInner::Memory(op) => op.next(),
                #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
                ListFilesOpInner::S3(op) => op.next(),
            }?;
            match (&self.filter, &item) {
                (Some(filter), Ok(file)) if !filter.matches_file(file.as_str()) => {}
                _ => return Some(item),
            }
        }
    }
}

impl FusedIterator for ListFilesOp {}

#[cfg(test)]
mod tests {
    use crate::ListFilesOp;

    fn assert_send_sync<T: Send + Sync>() {}

    #[test]
    fn list_files_op_is_send_and_sync() {
        assert_send_sync::<ListFilesOp>();
    }
}
