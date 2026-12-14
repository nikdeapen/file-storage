use crate::system::{MemoryPath, MemoryStore};
use crate::Error;
use crate::Operation::Move;
use crate::Reason::{FileAlreadyExists, FileNotFound, UnsupportedOperation};

impl<'a> MemoryPath<'a> {
    //! Move To

    /// See `FilePath::move_to` and `FilePath::move_to_overwrite`.
    ///
    /// # Note
    /// - A move within one in-memory store is atomic.
    /// - A move across different stores fails with `UnsupportedOperation`.
    pub(crate) fn move_to(self, target: MemoryPath, replace: bool) -> Result<(), Error> {
        if self.store != target.store {
            return Err(Error::new(self.path.clone(), Move, UnsupportedOperation));
        }
        let Some(handle) = MemoryStore::get(self.store) else {
            return Err(Error::new(self.path.clone(), Move, FileNotFound));
        };
        let mut map = MemoryStore::write_lock(&handle);
        if !map.contains_key(self.key) {
            return Err(Error::new(self.path.clone(), Move, FileNotFound));
        }
        if !replace && map.contains_key(target.key) {
            return Err(Error::new(target.path.clone(), Move, FileAlreadyExists));
        }
        if self.key != target.key {
            if let Some(entry) = map.remove(self.key) {
                map.insert(target.key.to_string(), entry);
            }
        }
        Ok(())
    }
}
