use crate::system::LocalPath;
use crate::Operation::Metadata;
use crate::{Error, FileMetadata, Headers};

impl<'a> LocalPath<'a> {
    //! Metadata

    /// See `FilePath::metadata_if_exists`.
    pub(crate) fn metadata_if_exists(self) -> Result<Option<FileMetadata>, Error> {
        let metadata: Option<std::fs::Metadata> = self.file_metadata(Metadata)?;
        Ok(metadata.map(|metadata| {
            FileMetadata::new(
                metadata.len(),
                metadata.modified().ok(),
                Headers::new(),
                None,
            )
        }))
    }
}
