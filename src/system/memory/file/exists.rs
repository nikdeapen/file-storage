use crate::system::{MemoryPath, MemoryStore};
use crate::Error;

impl<'a> MemoryPath<'a> {
    //! Exists

    /// See `FilePath::exists`.
    pub(crate) fn exists(self) -> Result<bool, Error> {
        let Some(handle) = MemoryStore::get(self.store) else {
            return Ok(false);
        };
        let map = MemoryStore::read_lock(&handle);
        Ok(map.contains_key(self.key))
    }
}
