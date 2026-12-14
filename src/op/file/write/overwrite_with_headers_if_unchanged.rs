use crate::Operation::Write;
use crate::Reason::UnsupportedOperation;
use crate::{Backend, Error, FilePath, FileVersion, Headers};

impl FilePath {
    //! Overwrite With Headers If Unchanged

    /// Overwrites the file like `overwrite_with_headers`, if it is still at the `version`.
    ///
    /// # Atomic
    /// - The check and the write are one step. A change in between makes it `None`.
    /// - It is `None` if the file changed or was deleted since the `version`.
    /// - Otherwise it is the new version, for the next overwrite.
    /// - Get the version from the read with `ReadOp::version`, or before it with `metadata`.
    ///
    /// # Note
    /// - Local files have no versions. It fails with `UnsupportedOperation`.
    #[cfg_attr(
        not(any(feature = "memory", feature = "minio", feature = "r2", feature = "s3")),
        allow(unused_variables)
    )]
    pub fn overwrite_with_headers_if_unchanged<D>(
        &self,
        data: D,
        headers: &Headers,
        version: &FileVersion,
    ) -> Result<Option<FileVersion>, Error>
    where
        D: AsRef<[u8]>,
    {
        match Backend::of(self.path(), Write)? {
            Backend::Local(_) => Err(Error::new(self.clone(), Write, UnsupportedOperation)),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => {
                path.overwrite_with_headers_if_unchanged(data.as_ref(), headers, version)
            }
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => {
                path.overwrite_with_headers_if_unchanged(data.as_ref(), headers, version)
            }
        }
    }
}
