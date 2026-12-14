use crate::{Backend, Error, FileMetadata, FilePath, Operation};

impl FilePath {
    //! Metadata

    /// Gets the metadata of the file.
    ///
    /// # Note
    /// - A missing file fails with `FileNotFound`.
    /// - See `metadata_if_exists` for what counts as missing.
    pub fn metadata(&self) -> Result<FileMetadata, Error> {
        self.expect_found(Operation::Metadata, self.metadata_if_exists()?)
    }

    /// Gets the metadata of the file if it exists.
    ///
    /// # Note
    /// - It is `None` if the file does not exist, like in `exists`.
    /// - A local folder at the path is not a file. It is `None`.
    /// - On S3 a missing bucket looks like a missing file. It is `None`.
    /// - Anything else at a local path, such as a FIFO or a device, is an error.
    pub fn metadata_if_exists(&self) -> Result<Option<FileMetadata>, Error> {
        match Backend::of(self.path(), Operation::Metadata)? {
            Backend::Local(path) => path.metadata_if_exists(),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => path.metadata_if_exists(),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.metadata_if_exists(),
        }
    }
}
