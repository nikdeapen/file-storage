use crate::op::file::read::read_op::ReadOp;
#[cfg(feature = "r2")]
use crate::op::file::read::read_op::ReadOpInner;
use crate::Operation::Read;
use crate::Reason::{UnknownFileSystem, UnsupportedOperation};
#[cfg(feature = "r2")]
use crate::{ByteRange, R2Path};
use crate::{Error, FilePath, FileVersion, LocalPath};
use std::ops::RangeBounds;

impl FilePath {
    //! Read Range If Unchanged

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
    #[cfg_attr(not(feature = "r2"), allow(unused_variables))]
    pub fn read_range_if_unchanged<R>(
        &self,
        range: R,
        version: &FileVersion,
    ) -> Result<Option<ReadOp>, Error>
    where
        R: RangeBounds<u64>,
    {
        if LocalPath::new(self.path()).is_some() {
            return Err(Error::new(self.clone(), Read, UnsupportedOperation));
        }

        #[cfg(feature = "r2")]
        if let Some(path) = R2Path::new(self.path()) {
            let range: ByteRange = ByteRange::from_bounds(&range);
            return path.read_range_if_unchanged(range, version).map(|op| {
                op.map(|op| ReadOp {
                    inner: ReadOpInner::R2(Box::new(op)),
                })
            });
        }

        Err(Error::new(self.clone(), Read, UnknownFileSystem))
    }
}
