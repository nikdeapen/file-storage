use crate::system::memory::MemoryEntry;
use crate::system::{MemoryPath, MemoryStore, MemoryWriteOp};
use crate::{Error, FileVersion, Headers};
use std::sync::Arc;

impl<'a> MemoryPath<'a> {
    //! Write

    /// See `FilePath::write_if_not_exists`.
    pub(crate) fn write_if_not_exists(self) -> Result<Option<MemoryWriteOp>, Error> {
        if self.exists()? {
            return Ok(None);
        }
        Ok(Some(MemoryWriteOp::new(self.store, self.key, false)))
    }

    /// See `FilePath::overwrite`.
    pub(crate) fn overwrite_op(self) -> MemoryWriteOp {
        MemoryWriteOp::new(self.store, self.key, true)
    }

    /// See `FilePath::write_with_headers_if_not_exists`.
    pub(crate) fn write_with_headers_if_not_exists(
        self,
        data: &[u8],
        headers: &Headers,
    ) -> Result<bool, Error> {
        let handle = MemoryStore::get_or_create(self.store);
        let mut map = MemoryStore::write_lock(&handle);
        if map.contains_key(self.key) {
            return Ok(false);
        }
        let entry: MemoryEntry = MemoryEntry::new(Arc::from(data), headers.clone());
        map.insert(self.key.to_string(), entry);
        Ok(true)
    }

    /// See `FilePath::overwrite_with_headers`.
    pub(crate) fn overwrite_with_headers(
        self,
        data: &[u8],
        headers: &Headers,
    ) -> Result<(), Error> {
        let handle = MemoryStore::get_or_create(self.store);
        let mut map = MemoryStore::write_lock(&handle);
        let entry: MemoryEntry = MemoryEntry::new(Arc::from(data), headers.clone());
        map.insert(self.key.to_string(), entry);
        Ok(())
    }

    /// See `FilePath::overwrite_with_headers_if_unchanged`.
    pub(crate) fn overwrite_with_headers_if_unchanged(
        self,
        data: &[u8],
        headers: &Headers,
        version: &FileVersion,
    ) -> Result<Option<FileVersion>, Error> {
        let Some(handle) = MemoryStore::get(self.store) else {
            return Ok(None);
        };
        let mut map = MemoryStore::write_lock(&handle);
        let Some(existing) = map.get(self.key) else {
            return Ok(None);
        };
        if &existing.version != version {
            return Ok(None);
        }
        let entry: MemoryEntry = MemoryEntry::new(Arc::from(data), headers.clone());
        let new_version: FileVersion = entry.version.clone();
        map.insert(self.key.to_string(), entry);
        Ok(Some(new_version))
    }
}
