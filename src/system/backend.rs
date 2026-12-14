#[cfg(feature = "memory")]
use crate::MemoryPath;
use crate::Reason::UnknownFileSystem;
#[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
use crate::S3Path;
use crate::{Error, LocalPath, Operation, StoragePath};

/// The backend that handles a path.
#[derive(Copy, Clone, Debug)]
pub(crate) enum Backend<'a> {
    /// A local file system.
    Local(LocalPath<'a>),

    /// An in-memory file system.
    #[cfg(feature = "memory")]
    Memory(MemoryPath<'a>),

    /// An object store with the S3 API, such as Cloudflare R2, AWS S3 or MinIO.
    #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
    S3(S3Path<'a>),
}

impl<'a> Backend<'a> {
    //! Construction

    /// Gets the backend that handles the `path`, as part of the `operation`.
    ///
    /// # Note
    /// - It fails with `UnknownFileSystem` if no backend on this host handles the `path`.
    pub(crate) fn of(path: &'a StoragePath, operation: Operation) -> Result<Self, Error> {
        if let Some(local) = LocalPath::new(path) {
            return Ok(Self::Local(local));
        }

        #[cfg(feature = "memory")]
        if let Some(memory) = MemoryPath::new(path) {
            return Ok(Self::Memory(memory));
        }

        #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
        if let Some(s3) = S3Path::new(path) {
            return Ok(Self::S3(s3));
        }

        Err(Error::new(path.clone(), operation, UnknownFileSystem))
    }
}
