use crate::system::memory::MemoryEntry;
use crate::system::{MemoryPath, MemoryStore};
use crate::Operation::Copy;
use crate::Reason::{FileAlreadyExists, FileNotFound};
use crate::{Error, Headers};
use std::sync::Arc;

impl<'a> MemoryPath<'a> {
    //! Copy To

    /// See `FilePath::copy_to`.
    pub(crate) fn copy_to(self, target: MemoryPath) -> Result<(), Error> {
        if self.store == target.store {
            let Some(handle) = MemoryStore::get(self.store) else {
                return Err(Error::new(self.path.clone(), Copy, FileNotFound));
            };
            let mut map = MemoryStore::write_lock(&handle);
            let Some(source) = map.get(self.key) else {
                return Err(Error::new(self.path.clone(), Copy, FileNotFound));
            };
            if map.contains_key(target.key) {
                return Err(Error::new(target.path.clone(), Copy, FileAlreadyExists));
            }
            let entry: MemoryEntry =
                MemoryEntry::new(Arc::clone(&source.data), source.headers.clone());
            map.insert(target.key.to_string(), entry);
            return Ok(());
        }

        let (data, headers): (Arc<[u8]>, Headers) = {
            let Some(handle) = MemoryStore::get(self.store) else {
                return Err(Error::new(self.path.clone(), Copy, FileNotFound));
            };
            let map = MemoryStore::read_lock(&handle);
            let Some(source) = map.get(self.key) else {
                return Err(Error::new(self.path.clone(), Copy, FileNotFound));
            };
            (Arc::clone(&source.data), source.headers.clone())
        };

        let target_handle = MemoryStore::get_or_create(target.store);
        let mut target_map = MemoryStore::write_lock(&target_handle);
        if target_map.contains_key(target.key) {
            return Err(Error::new(target.path.clone(), Copy, FileAlreadyExists));
        }
        target_map.insert(target.key.to_string(), MemoryEntry::new(data, headers));
        Ok(())
    }
}
