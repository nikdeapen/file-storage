use crate::system::{MemoryPath, MemoryStore};
use crate::{Error, FileMetadata};

impl<'a> MemoryPath<'a> {
    //! Metadata

    /// See `FilePath::metadata_if_exists`.
    pub(crate) fn metadata_if_exists(self) -> Result<Option<FileMetadata>, Error> {
        let Some(handle) = MemoryStore::get(self.store) else {
            return Ok(None);
        };
        let map = MemoryStore::read_lock(&handle);
        let Some(entry) = map.get(self.key) else {
            return Ok(None);
        };
        Ok(Some(FileMetadata::new(
            entry.data.len() as u64,
            Some(entry.last_modified),
            entry.headers.clone(),
            Some(entry.version.clone()),
        )))
    }
}
