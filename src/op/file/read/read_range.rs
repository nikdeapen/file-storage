use crate::{Backend, ByteRange, Error, FilePath, Operation, ReadOp};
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
        self.expect_found(Operation::Read, self.read_range_if_exists(range)?)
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
        match Backend::of(self.path(), Operation::Read)? {
            Backend::Local(path) => path
                .read_range_if_exists(range)
                .map(|op| op.map(|op| ReadOp::new(self.clone(), op))),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => path
                .read_range(range)
                .map(|op| op.map(|op| ReadOp::new(self.clone(), op))),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => path
                .read_range_if_exists(range)
                .map(|op| op.map(|op| ReadOp::new(self.clone(), op))),
        }
    }
}
