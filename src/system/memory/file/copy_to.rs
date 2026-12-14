use crate::system::memory::MemoryEntry;
use crate::system::{MemoryPath, MemoryStore};
use crate::Operation::Copy;
use crate::Reason::FileNotFound;
use crate::{Error, Headers};
use std::sync::Arc;

impl<'a> MemoryPath<'a> {
    //! Copy To

    /// See `FilePath::copy_to_if_not_exists` and `FilePath::copy_to_overwrite`.
    pub(crate) fn copy_to(self, target: MemoryPath, replace: bool) -> Result<bool, Error> {
        if self.store == target.store {
            let Some(handle) = MemoryStore::get(self.store) else {
                return Err(Error::new(self.path.clone(), Copy, FileNotFound));
            };
            let mut map = MemoryStore::write_lock(&handle);
            let Some(source) = map.get(self.key) else {
                return Err(Error::new(self.path.clone(), Copy, FileNotFound));
            };
            if !replace && map.contains_key(target.key) {
                return Ok(false);
            }
            if self.key == target.key {
                return Ok(true);
            }
            let entry: MemoryEntry =
                MemoryEntry::new(Arc::clone(&source.data), source.headers.clone());
            map.insert(target.key.to_string(), entry);
            return Ok(true);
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
        if !replace && target_map.contains_key(target.key) {
            return Ok(false);
        }
        target_map.insert(target.key.to_string(), MemoryEntry::new(data, headers));
        Ok(true)
    }
}
