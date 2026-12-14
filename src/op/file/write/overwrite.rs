use crate::Operation::Write;
use crate::{Backend, Error, FilePath, FileVersion, Headers, WriteOp};

impl FilePath {
    //! Overwrite

    /// Opens a write operation that replaces the file if it exists.
    ///
    /// # Atomic
    /// - The file is replaced when `WriteOp::close` succeeds.
    /// - Readers see the old file or the new one, never part of one.
    /// - Dropping the `WriteOp` without calling `close` discards the write.
    ///
    /// # Note
    /// - A local symlink at the path is followed. Its target is replaced.
    /// - A local overwrite makes a new file. It has default permissions.
    /// - A local folder at the path is an error.
    pub fn overwrite(&self) -> Result<WriteOp, Error> {
        match Backend::of(self.path(), Write)? {
            Backend::Local(path) => path.overwrite_op().map(|op| WriteOp::new(self.clone(), op)),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => Ok(WriteOp::new(self.clone(), path.overwrite_op())),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => Ok(WriteOp::new(self.clone(), path.overwrite_op())),
        }
    }

    /// Writes the `data` to the file, replacing the file if it exists.
    ///
    /// # Note
    /// - This is `overwrite_with_headers` with empty headers.
    pub fn overwrite_data<D>(&self, data: D) -> Result<(), Error>
    where
        D: AsRef<[u8]>,
    {
        self.overwrite_with_headers(data, &Headers::new())
    }

    /// Overwrites the file with the `data` if it is still at the `version`.
    ///
    /// # Note
    /// - This is `overwrite_with_headers_if_unchanged` with empty headers.
    pub fn overwrite_if_unchanged<D>(
        &self,
        data: D,
        version: &FileVersion,
    ) -> Result<Option<FileVersion>, Error>
    where
        D: AsRef<[u8]>,
    {
        self.overwrite_with_headers_if_unchanged(data, &Headers::new(), version)
    }
}
