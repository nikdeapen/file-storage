use crate::system::{MemoryPath, MemoryReadOp, MemoryStore};
use crate::Operation::Read;
use crate::Reason::FileNotFound;
use crate::{ByteRange, Error, FileVersion};

impl<'a> MemoryPath<'a> {
    //! Read

    /// See `FilePath::read_range_if_exists`.
    pub(crate) fn read_range(self, range: ByteRange) -> Result<Option<MemoryReadOp>, Error> {
        let Some(handle) = MemoryStore::get(self.store) else {
            return Ok(None);
        };
        let map = MemoryStore::read_lock(&handle);
        Ok(map
            .get(self.key)
            .map(|entry| MemoryReadOp::from_range(entry, range)))
    }

    /// See `FilePath::read_if_changed`.
    pub(crate) fn read_if_changed(
        self,
        version: &FileVersion,
    ) -> Result<Option<MemoryReadOp>, Error> {
        let Some(handle) = MemoryStore::get(self.store) else {
            return Err(Error::new(self.path.clone(), Read, FileNotFound));
        };
        let map = MemoryStore::read_lock(&handle);
        let Some(entry) = map.get(self.key) else {
            return Err(Error::new(self.path.clone(), Read, FileNotFound));
        };
        if &entry.version == version {
            return Ok(None);
        }
        Ok(Some(MemoryReadOp::from_range(
            entry,
            ByteRange::from_bounds(&(..)),
        )))
    }

    /// See `FilePath::read_range_if_unchanged`.
    pub(crate) fn read_range_if_unchanged(
        self,
        range: ByteRange,
        version: &FileVersion,
    ) -> Result<Option<MemoryReadOp>, Error> {
        let Some(handle) = MemoryStore::get(self.store) else {
            return Ok(None);
        };
        let map = MemoryStore::read_lock(&handle);
        let Some(entry) = map.get(self.key) else {
            return Ok(None);
        };
        if &entry.version != version {
            return Ok(None);
        }
        Ok(Some(MemoryReadOp::from_range(entry, range)))
    }

    /// See `FilePath::read_to_vec_if_exists`.
    pub(crate) fn read_to_vec_if_exists(
        self,
        target: &mut Vec<u8>,
    ) -> Result<Option<usize>, Error> {
        let Some(handle) = MemoryStore::get(self.store) else {
            return Ok(None);
        };
        let map = MemoryStore::read_lock(&handle);
        let Some(entry) = map.get(self.key) else {
            return Ok(None);
        };
        target.extend_from_slice(&entry.data);
        Ok(Some(entry.data.len()))
    }
}
