#[cfg(feature = "memory")]
use crate::MemoryReadOp;
#[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
use crate::S3ReadOp;
use crate::{FilePath, FileVersion, Headers, LocalReadOp};
use std::fmt::{Debug, Formatter};
use std::io::Read;

/// Empty headers returned for backends that do not store object headers.
static EMPTY_HEADERS: Headers = Headers::new();

/// A read operation.
pub struct ReadOp {
    file: FilePath,
    inner: ReadOpInner,
}

/// A file-system-specific read operation.
pub(in crate::op) enum ReadOpInner {
    /// A local read operation.
    Local(LocalReadOp),

    /// An in-memory read operation.
    #[cfg(feature = "memory")]
    Memory(MemoryReadOp),

    /// An S3 API read operation, such as on Cloudflare R2 or AWS S3.
    #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
    S3(Box<S3ReadOp>),
}

impl ReadOp {
    //! Construction

    /// Creates the [ReadOp] of the `file` from a file-system-specific `read` operation.
    pub(in crate::op) fn new<I>(file: FilePath, op: I) -> Self
    where
        I: Into<ReadOpInner>,
    {
        Self {
            file,
            inner: op.into(),
        }
    }
}

impl From<LocalReadOp> for ReadOpInner {
    fn from(op: LocalReadOp) -> Self {
        Self::Local(op)
    }
}

#[cfg(feature = "memory")]
impl From<MemoryReadOp> for ReadOpInner {
    fn from(op: MemoryReadOp) -> Self {
        Self::Memory(op)
    }
}

#[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
impl From<S3ReadOp> for ReadOpInner {
    fn from(op: S3ReadOp) -> Self {
        Self::S3(Box::new(op))
    }
}

impl Debug for ReadOp {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadOp")
            .field("file", &self.file)
            .finish_non_exhaustive()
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
            #[cfg(feature = "memory")]
            ReadOpInner::Memory(op) => op.version(),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            ReadOpInner::S3(op) => op.version(),
        }
    }
}

impl ReadOp {
    //! Headers

    /// Gets the headers of the file.
    ///
    /// # Note
    /// - Local files have no headers, so this returns empty headers.
    #[must_use]
    pub fn headers(&self) -> &Headers {
        match &self.inner {
            ReadOpInner::Local(_) => &EMPTY_HEADERS,
            #[cfg(feature = "memory")]
            ReadOpInner::Memory(op) => op.headers(),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            ReadOpInner::S3(op) => op.headers(),
        }
    }
}

impl ReadOp {
    //! Size

    /// Gets the size of the data this operation reads, if the backend knows it.
    #[must_use]
    pub fn size(&self) -> Option<u64> {
        match &self.inner {
            ReadOpInner::Local(op) => op.size(),
            #[cfg(feature = "memory")]
            ReadOpInner::Memory(op) => op.size(),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            ReadOpInner::S3(op) => op.size(),
        }
    }
}

impl Read for ReadOp {
    fn read(&mut self, target: &mut [u8]) -> std::io::Result<usize> {
        match &mut self.inner {
            ReadOpInner::Local(op) => op.read(target),
            #[cfg(feature = "memory")]
            ReadOpInner::Memory(op) => op.read(target),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            ReadOpInner::S3(op) => op.read(target),
        }
    }
}
