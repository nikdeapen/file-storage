use crate::LocalListOp;
#[cfg(feature = "r2")]
use crate::R2ListOp;
use crate::{Error, FolderEntry};
use std::fmt::{Debug, Formatter};

/// A list operation.
pub struct ListOp {
    pub(in crate::op) inner: ListOpInner,
}

/// A file-system-specific list operation.
pub(in crate::op) enum ListOpInner {
    /// A local list operation.
    Local(LocalListOp),

    /// A Cloudflare R2 list operation.
    #[cfg(feature = "r2")]
    R2(R2ListOp),
}

impl Debug for ListOp {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListOp").finish_non_exhaustive()
    }
}

impl Iterator for ListOp {
    type Item = Result<FolderEntry, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        match &mut self.inner {
            ListOpInner::Local(op) => op.next(),
            #[cfg(feature = "r2")]
            ListOpInner::R2(op) => op.next(),
        }
    }
}
