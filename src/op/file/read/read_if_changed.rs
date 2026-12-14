use crate::Operation::Read;
use crate::Reason::UnsupportedOperation;
use crate::{Backend, Error, FilePath, FileVersion, ReadOp};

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
    #[cfg_attr(
        not(any(feature = "memory", feature = "minio", feature = "r2", feature = "s3")),
        allow(unused_variables)
    )]
    pub fn read_if_changed(&self, version: &FileVersion) -> Result<Option<ReadOp>, Error> {
        match Backend::of(self.path(), Read)? {
            Backend::Local(_) => Err(Error::new(self.clone(), Read, UnsupportedOperation)),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => Ok(path
                .read_if_changed(version)?
                .map(|op| ReadOp::new(self.clone(), op))),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => Ok(path
                .read_if_changed(version)?
                .map(|op| ReadOp::new(self.clone(), op))),
        }
    }
}
