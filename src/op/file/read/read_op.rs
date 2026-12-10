#[cfg(feature = "r2")]
use crate::R2ReadOp;
use crate::{FileVersion, Headers, LocalReadOp};
use std::fmt::{Debug, Formatter};
use std::io::Read;

/// A read operation.
pub struct ReadOp {
    pub(in crate::op) inner: ReadOpInner,
}

/// A file-system-specific read operation.
pub(in crate::op) enum ReadOpInner {
    /// A local read operation.
    Local(LocalReadOp),

    /// A Cloudflare R2 read operation.
    #[cfg(feature = "r2")]
    R2(Box<R2ReadOp>),
}

impl Debug for ReadOp {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadOp").finish_non_exhaustive()
    }
}

impl ReadOp {
    //! Version

    /// Gets the version of the file being read.
    ///
    /// # Note
    /// - It is the version of the data this operation reads.
    /// - See `FilePath::overwrite_with_headers_if_unchanged`.
    /// - It is `None` if the file system has no versions, like the local one.
    /// - It is `None` for a Cloudflare R2 range that starts past the end of the file.
    #[must_use]
    pub fn version(&self) -> Option<&FileVersion> {
        match &self.inner {
            ReadOpInner::Local(_) => None,
            #[cfg(feature = "r2")]
            ReadOpInner::R2(op) => op.version(),
        }
    }
}

impl ReadOp {
    //! Headers

    /// Gets the headers of the file, if the backend keeps them.
    pub(crate) fn headers(&self) -> Option<&Headers> {
        match &self.inner {
            ReadOpInner::Local(_) => None,
            #[cfg(feature = "r2")]
            ReadOpInner::R2(op) => Some(op.headers()),
        }
    }
}

impl ReadOp {
    //! Size

    /// Gets the size of the data this operation reads, if the backend knows it.
    pub(crate) fn size(&self) -> Option<u64> {
        match &self.inner {
            ReadOpInner::Local(op) => op.size(),
            #[cfg(feature = "r2")]
            ReadOpInner::R2(op) => op.size(),
        }
    }
}

impl Read for ReadOp {
    fn read(&mut self, target: &mut [u8]) -> std::io::Result<usize> {
        match &mut self.inner {
            ReadOpInner::Local(op) => op.read(target),
            #[cfg(feature = "r2")]
            ReadOpInner::R2(op) => op.read(target),
        }
    }
}
