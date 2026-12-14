use crate::system::{MemoryPath, MemoryStore};
use crate::Error;

impl<'a> MemoryPath<'a> {
    //! Delete

    /// See `FilePath::delete_if_exists`.
    pub(crate) fn delete_if_exists(self) -> Result<bool, Error> {
        let Some(handle) = MemoryStore::get(self.store) else {
            return Ok(false);
        };
        let mut map = MemoryStore::write_lock(&handle);
        Ok(map.remove(self.key).is_some())
    }
}
