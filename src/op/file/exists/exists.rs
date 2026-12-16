use crate::Operation::Exists;
use crate::{Backend, Error, FilePath};

impl FilePath {
    //! Exists

    /// Checks if the file exists.
    ///
    /// # Note
    /// - A local file system may ignore letter case and Unicode normalization.
    /// - On macOS and Windows `a.txt` matches `A.txt` by default.
    /// - S3 matches exact bytes.
    /// - On S3 a missing bucket looks like a missing file. It returns `false`.
    /// - A local folder at the path is not a file. It returns `false`.
    /// - Local symlinks are followed. A broken link is not a file.
    /// - Anything else at a local path, such as a FIFO or a device, is an error.
    pub fn exists(&self) -> Result<bool, Error> {
        match Backend::of(self.path(), Exists)? {
            Backend::Local(path) => path.exists(),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => path.exists(),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.exists(),
        }
    }
}
