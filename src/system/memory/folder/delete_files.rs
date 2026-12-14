use crate::system::{MemoryPath, MemoryStore};
use crate::Error;

impl<'a> MemoryPath<'a> {
    //! Delete Files

    /// See `FolderPath::delete_files`.
    pub(crate) fn delete_files(self) -> Result<(), Error> {
        let Some(handle) = MemoryStore::get(self.store) else {
            return Ok(());
        };
        let mut map = MemoryStore::write_lock(&handle);
        if self.key.is_empty() {
            map.clear();
        } else {
            map.retain(|key, _| !key.starts_with(self.key));
        }
        Ok(())
    }
}
