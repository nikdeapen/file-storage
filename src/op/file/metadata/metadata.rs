#[cfg(feature = "r2")]
use crate::R2Path;
use crate::{Error, FileMetadata, FilePath, LocalPath, Operation, Reason};

impl FilePath {
    //! Metadata

    /// Gets the metadata of the file.
    ///
    /// # Note
    /// - A missing file fails with `FileNotFound`.
    /// - See `metadata_if_exists` for what counts as missing.
    pub fn metadata(&self) -> Result<FileMetadata, Error> {
        self.metadata_if_exists()?
            .ok_or_else(|| Error::new(self.clone(), Operation::Metadata, Reason::FileNotFound))
    }

    /// Gets the metadata of the file if it exists.
    ///
    /// # Note
    /// - It is `None` if the file does not exist, like in `exists`.
    /// - A local folder at the path is not a file. It is `None`.
    /// - On Cloudflare R2 a missing bucket looks like a missing file. It is `None`.
    /// - Anything else at a local path, such as a FIFO or a device, is an error.
    pub fn metadata_if_exists(&self) -> Result<Option<FileMetadata>, Error> {
        if let Some(path) = LocalPath::new(self.path()) {
            return path.metadata_if_exists();
        }

        #[cfg(feature = "r2")]
        if let Some(path) = R2Path::new(self.path()) {
            return path.metadata_if_exists();
        }

        Err(Error::new(
            self.clone(),
            Operation::Metadata,
            Reason::UnknownFileSystem,
        ))
    }
}
