#[cfg(any(feature = "r2", feature = "s3"))]
use crate::S3ReadOp;
use crate::{FileVersion, Headers, LocalReadOp};
use std::fmt::{Debug, Formatter};
use std::io::Read;

/// A read operation.
pub struct ReadOp {
    inner: ReadOpInner,
}

/// A file-system-specific read operation.
pub(in crate::op) enum ReadOpInner {
    /// A local read operation.
    Local(LocalReadOp),

    /// An S3 API read operation, such as on Cloudflare R2 or AWS S3.
    #[cfg(any(feature = "r2", feature = "s3"))]
    S3(Box<S3ReadOp>),
}

impl ReadOp {
    //! Construction

    /// Creates the [ReadOp] from a file-system-specific `read` operation.
    pub(in crate::op) fn new<I>(op: I) -> Self
    where
        I: Into<ReadOpInner>,
    {
        Self { inner: op.into() }
    }
}

impl From<LocalReadOp> for ReadOpInner {
    fn from(op: LocalReadOp) -> Self {
        Self::Local(op)
    }
}

#[cfg(any(feature = "r2", feature = "s3"))]
impl From<S3ReadOp> for ReadOpInner {
    fn from(op: S3ReadOp) -> Self {
        Self::S3(Box::new(op))
    }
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
    /// - It is `None` for an S3 range that starts past the end of the file.
    #[must_use]
    pub fn version(&self) -> Option<&FileVersion> {
        match &self.inner {
            ReadOpInner::Local(_) => None,
            #[cfg(any(feature = "r2", feature = "s3"))]
            ReadOpInner::S3(op) => op.version(),
        }
    }
}

impl ReadOp {
    //! Headers

    /// Gets the headers of the file, if the backend keeps them.
    pub(crate) fn headers(&self) -> Option<&Headers> {
        match &self.inner {
            ReadOpInner::Local(_) => None,
            #[cfg(any(feature = "r2", feature = "s3"))]
            ReadOpInner::S3(op) => Some(op.headers()),
        }
    }
}

impl ReadOp {
    //! Size

    /// Gets the size of the data this operation reads, if the backend knows it.
    pub(crate) fn size(&self) -> Option<u64> {
        match &self.inner {
            ReadOpInner::Local(op) => op.size(),
            #[cfg(any(feature = "r2", feature = "s3"))]
            ReadOpInner::S3(op) => op.size(),
        }
    }
}

impl Read for ReadOp {
    fn read(&mut self, target: &mut [u8]) -> std::io::Result<usize> {
        match &mut self.inner {
            ReadOpInner::Local(op) => op.read(target),
            #[cfg(any(feature = "r2", feature = "s3"))]
            ReadOpInner::S3(op) => op.read(target),
        }
    }
}
