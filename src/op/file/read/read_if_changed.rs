use crate::op::file::read::read_op::ReadOp;
#[cfg(feature = "r2")]
use crate::op::file::read::read_op::ReadOpInner;
use crate::Operation::Read;
#[cfg(feature = "r2")]
use crate::R2Path;
use crate::Reason::{UnknownFileSystem, UnsupportedOperation};
use crate::{Error, FilePath, FileVersion, LocalPath};

impl FilePath {
    //! Read If Changed

    /// Opens a read operation to the file, if it is no longer at the `version`.
    ///
    /// # Atomic
    /// - The check and the read are one step. What is read is never the `version`.
    /// - It is `None` if the file is still at the `version`. Nothing is read.
    ///
    /// # Note
    /// - It makes polling a file cheap. Keep the `ReadOp::version` of each read for the next.
    /// - A missing file fails with `FileNotFound`.
    /// - Local files have no versions. It fails with `UnsupportedOperation`.
    #[cfg_attr(not(feature = "r2"), allow(unused_variables))]
    pub fn read_if_changed(&self, version: &FileVersion) -> Result<Option<ReadOp>, Error> {
        if LocalPath::new(self.path()).is_some() {
            return Err(Error::new(self.clone(), Read, UnsupportedOperation));
        }

        #[cfg(feature = "r2")]
        if let Some(path) = R2Path::new(self.path()) {
            return path.read_if_changed(version).map(|op| {
                op.map(|op| ReadOp {
                    inner: ReadOpInner::R2(Box::new(op)),
                })
            });
        }

        Err(Error::new(self.clone(), Read, UnknownFileSystem))
    }
}
