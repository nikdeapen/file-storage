use crate::op::file::read::read_op::{ReadOp, ReadOpInner};
#[cfg(feature = "r2")]
use crate::R2Path;
use crate::{ByteRange, Error, FilePath, LocalPath, Operation, Reason};
use std::ops::RangeBounds;

impl FilePath {
    //! Read Range

    /// Opens a read operation to the bytes of the file in the `range`.
    ///
    /// # Note
    /// - The range stops at the end of the file. A range past the end reads nothing.
    /// - A missing file fails with `FileNotFound`. See `read_if_exists` for what counts as missing.
    pub fn read_range<R>(&self, range: R) -> Result<ReadOp, Error>
    where
        R: RangeBounds<u64>,
    {
        if let Some(read) = self.read_range_if_exists(range)? {
            Ok(read)
        } else {
            Err(Error::new(
                self.clone(),
                Operation::Read,
                Reason::FileNotFound,
            ))
        }
    }

    /// Opens a read operation to the bytes of the file in the `range` if it exists.
    ///
    /// # Note
    /// - It is `None` if the file does not exist. See `read_if_exists` for what counts as missing.
    /// - The range stops at the end of the file. A range past the end reads nothing.
    pub fn read_range_if_exists<R>(&self, range: R) -> Result<Option<ReadOp>, Error>
    where
        R: RangeBounds<u64>,
    {
        let range: ByteRange = ByteRange::from_bounds(&range);
        if let Some(path) = LocalPath::new(self.path()) {
            return path.read_range_if_exists(range).map(|op| {
                op.map(|op| ReadOp {
                    inner: ReadOpInner::Local(op),
                })
            });
        }

        #[cfg(feature = "r2")]
        if let Some(path) = R2Path::new(self.path()) {
            return path.read_range_if_exists(range).map(|op| {
                op.map(|op| ReadOp {
                    inner: ReadOpInner::R2(Box::new(op)),
                })
            });
        }

        Err(Error::new(
            self.clone(),
            Operation::Read,
            Reason::UnknownFileSystem,
        ))
    }
}
