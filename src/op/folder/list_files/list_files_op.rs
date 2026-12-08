use crate::LocalListFilesOp;
#[cfg(feature = "r2")]
use crate::R2ListFilesOp;
use crate::{Error, FilePath};
use std::fmt::{Debug, Formatter};

/// A list-files operation.
pub struct ListFilesOp {
    pub(in crate::op) inner: ListFilesOpInner,
}

/// A file-system-specific list-files operation.
pub(in crate::op) enum ListFilesOpInner {
    /// A local list-files operation.
    Local(LocalListFilesOp),

    /// A Cloudflare R2 list-files operation.
    #[cfg(feature = "r2")]
    R2(R2ListFilesOp),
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
            #[cfg(feature = "r2")]
            ListFilesOpInner::R2(op) => op.next(),
        }
    }
}
