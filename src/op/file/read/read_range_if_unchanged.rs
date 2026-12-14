use crate::Operation::Read;
use crate::Reason::UnsupportedOperation;
use crate::{Backend, ByteRange, Error, FilePath, FileVersion, ReadOp};
use std::ops::RangeBounds;

impl FilePath {
    //! Read If Unchanged

    /// Opens a read operation to the file, if it is still at the `version`.
    ///
    /// # Note
    /// - This is `read_range_if_unchanged` over the whole file.
    pub fn read_if_unchanged(&self, version: &FileVersion) -> Result<Option<ReadOp>, Error> {
        self.read_range_if_unchanged(.., version)
    }

    /// Opens a read operation to the bytes in the `range`, if the file is still at the `version`.
    ///
    /// # Atomic
    /// - The check and the read are one step. The bytes are from the `version`.
    /// - It is `None` if the file changed or was deleted since the `version`.
    /// - Reading each range this way keeps them all from one version.
    ///
    /// # Note
    /// - The range stops at the end of the file, like in `read_range`.
    /// - Local files have no versions. It fails with `UnsupportedOperation`.
    #[cfg_attr(
        not(any(feature = "memory", feature = "minio", feature = "r2", feature = "s3")),
        allow(unused_variables)
    )]
    pub fn read_range_if_unchanged<R>(
        &self,
        range: R,
        version: &FileVersion,
    ) -> Result<Option<ReadOp>, Error>
    where
        R: RangeBounds<u64>,
    {
        let range: ByteRange = ByteRange::from_bounds(&range);
        match Backend::of(self.path(), Read)? {
            Backend::Local(_) => Err(Error::new(self.clone(), Read, UnsupportedOperation)),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => Ok(path
                .read_range_if_unchanged(range, version)?
                .map(|op| ReadOp::new(self.clone(), op))),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => Ok(path
                .read_range_if_unchanged(range, version)?
                .map(|op| ReadOp::new(self.clone(), op))),
        }
    }
}
