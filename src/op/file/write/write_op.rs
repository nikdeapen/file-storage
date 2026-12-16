#[cfg(feature = "memory")]
use crate::MemoryWriteOp;
use crate::Operation;
use crate::Reason::FileAlreadyExists;
#[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
use crate::S3WriteOp;
use crate::{Error, FilePath, Headers, LocalWriteOp};
use std::fmt::{Debug, Formatter};
use std::io;

/// A write operation.
///
/// # Close
/// - `write` may take only part of the buffer. Use `write_all` to write everything.
/// - The file only appears when `close` succeeds. `flush` is not a durability point.
/// - Dropping the operation without calling `close` discards the write.
///
/// # Local File Systems
/// - The data goes to a hidden temp file in the same folder until `close`.
/// - Listing the folder shows the temp file.
/// - A crash can leave the temp file behind. It is named `.file-storage-{uuid}.tmp`.
/// - Creating a file needs hard links. File systems without them, such as FAT, fail at `close`.
/// - On Unix `close` syncs the file's folders after moving it into place.
/// - If that sync fails, the file is in place but `close` still returns the error.
///
/// # S3
/// - Small writes that fit in one part use a single upload at `close`.
/// - Without a size hint, an object can hold at most about 48.8 GiB. See `set_size_hint`.
#[must_use]
pub struct WriteOp {
    /// The file being written.
    pub(in crate::op) file: FilePath,

    inner: WriteOpInner,
}

/// A file-system-specific write operation.
pub(in crate::op) enum WriteOpInner {
    /// A local write operation.
    Local(LocalWriteOp),

    /// An in-memory write operation.
    #[cfg(feature = "memory")]
    Memory(MemoryWriteOp),

    /// An S3 API write operation, such as on Cloudflare R2 or AWS S3.
    #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
    S3(S3WriteOp),
}

impl WriteOp {
    //! Construction

    /// Creates the [WriteOp] of the `file` from a file-system-specific write operation.
    pub(in crate::op) fn new<I>(file: FilePath, op: I) -> Self
    where
        I: Into<WriteOpInner>,
    {
        Self {
            file,
            inner: op.into(),
        }
    }
}

impl From<LocalWriteOp> for WriteOpInner {
    fn from(op: LocalWriteOp) -> Self {
        Self::Local(op)
    }
}

#[cfg(feature = "memory")]
impl From<MemoryWriteOp> for WriteOpInner {
    fn from(op: MemoryWriteOp) -> Self {
        Self::Memory(op)
    }
}

#[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
impl From<S3WriteOp> for WriteOpInner {
    fn from(op: S3WriteOp) -> Self {
        Self::S3(op)
    }
}

impl Debug for WriteOp {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WriteOp")
            .field("file", &self.file)
            .finish_non_exhaustive()
    }
}

impl io::Write for WriteOp {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match &mut self.inner {
            WriteOpInner::Local(op) => op.write(buf),
            #[cfg(feature = "memory")]
            WriteOpInner::Memory(op) => op.write(buf),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            WriteOpInner::S3(op) => op.write(buf),
        }
    }

    /// Flushes what the backend is able to commit before the operation is closed.
    ///
    /// # Note
    /// - This is not a durability point. See the `Close` section on `WriteOp`.
    fn flush(&mut self) -> io::Result<()> {
        match &mut self.inner {
            WriteOpInner::Local(op) => op.flush(),
            #[cfg(feature = "memory")]
            WriteOpInner::Memory(op) => op.flush(),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            WriteOpInner::S3(op) => op.flush(),
        }
    }
}

impl WriteOp {
    //! Headers

    /// Sets the headers of the file.
    ///
    /// # Note
    /// - Set them before writing. They are ignored once data has been written.
    /// - S3 stores them with the object. Local writes ignore them. See `Headers`.
    pub fn set_headers(&mut self, headers: &Headers) {
        match &mut self.inner {
            WriteOpInner::Local(_) => {
                let _ = headers;
            }
            #[cfg(feature = "memory")]
            WriteOpInner::Memory(op) => op.set_headers(headers),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            WriteOpInner::S3(op) => op.set_headers(headers),
        }
    }

    /// Sets the headers of the file. See `set_headers`.
    pub fn with_headers(mut self, headers: &Headers) -> Self {
        self.set_headers(headers);
        self
    }
}

impl WriteOp {
    //! Size Hint

    /// Sets the expected size of the file in bytes.
    ///
    /// # Note
    /// - Set it before writing. It is ignored once data has been written.
    /// - An S3 write picks its part size from it, so an object can grow past about 48.8 GiB.
    /// - Local writes ignore it.
    pub fn set_size_hint(&mut self, size: u64) {
        match &mut self.inner {
            WriteOpInner::Local(_) => {
                let _ = size;
            }
            #[cfg(feature = "memory")]
            WriteOpInner::Memory(op) => op.set_size_hint(size),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            WriteOpInner::S3(op) => op.set_size_hint(size),
        }
    }

    /// Sets the expected size of the file in bytes. See `set_size_hint`.
    pub fn with_size_hint(mut self, size: u64) -> Self {
        self.set_size_hint(size);
        self
    }
}

impl WriteOp {
    //! Close

    /// Ensures the file has been completely written and closes the file.
    ///
    /// # Note
    /// - This must be called. Dropping the operation instead discards the write.
    /// - It fails with `FileAlreadyExists` if another writer created the file first.
    pub fn close(self) -> Result<(), Error> {
        let result: io::Result<()> = match self.inner {
            WriteOpInner::Local(op) => op.close(),
            #[cfg(feature = "memory")]
            WriteOpInner::Memory(op) => op.close(),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            WriteOpInner::S3(op) => op.close(),
        };
        result.map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                Error::new(self.file, Operation::Write, FileAlreadyExists)
            } else {
                Error::from_source(self.file, Operation::Write, error)
            }
        })
    }
}
