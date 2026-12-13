use crate::LocalListFilesOp;
#[cfg(any(feature = "r2", feature = "s3"))]
use crate::S3ListFilesOp;
use crate::{Error, FilePath};
use std::fmt::{Debug, Formatter};

/// A list-files operation.
pub struct ListFilesOp {
    inner: ListFilesOpInner,
}

/// A file-system-specific list-files operation.
pub(in crate::op) enum ListFilesOpInner {
    /// A local list-files operation.
    Local(LocalListFilesOp),

    /// An S3 API list-files operation, such as on Cloudflare R2 or AWS S3.
    #[cfg(any(feature = "r2", feature = "s3"))]
    S3(S3ListFilesOp),
}

impl ListFilesOp {
    //! Construction

    /// Creates the [ListFilesOp] from a file-system-specific `list_files` operation.
    pub(in crate::op) fn new<I>(op: I) -> Self
    where
        I: Into<ListFilesOpInner>,
    {
        Self { inner: op.into() }
    }
}

impl From<LocalListFilesOp> for ListFilesOpInner {
    fn from(op: LocalListFilesOp) -> Self {
        Self::Local(op)
    }
}

#[cfg(any(feature = "r2", feature = "s3"))]
impl From<S3ListFilesOp> for ListFilesOpInner {
    fn from(op: S3ListFilesOp) -> Self {
        Self::S3(op)
    }
}

impl Debug for ListFilesOp {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListFilesOp").finish_non_exhaustive()
    }
}

impl Iterator for ListFilesOp {
    type Item = Result<FilePath, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        match &mut self.inner {
            ListFilesOpInner::Local(op) => op.next(),
            #[cfg(any(feature = "r2", feature = "s3"))]
            ListFilesOpInner::S3(op) => op.next(),
        }
    }
}
