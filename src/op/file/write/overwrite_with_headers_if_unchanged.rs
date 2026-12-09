use crate::Operation::Write;
#[cfg(feature = "r2")]
use crate::R2Path;
use crate::Reason::{UnknownFileSystem, UnsupportedOperation};
use crate::{Error, FilePath, FileVersion, Headers, LocalPath};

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
    #[cfg_attr(not(feature = "r2"), allow(unused_variables))]
    pub fn overwrite_with_headers_if_unchanged<D>(
        &self,
        data: D,
        headers: &Headers,
        version: &FileVersion,
    ) -> Result<Option<FileVersion>, Error>
    where
        D: AsRef<[u8]>,
    {
        if LocalPath::new(self.path()).is_some() {
            return Err(Error::new(self.clone(), Write, UnsupportedOperation));
        }

        #[cfg(feature = "r2")]
        if let Some(path) = R2Path::new(self.path()) {
            return path.overwrite_with_headers_if_unchanged(data.as_ref(), headers, version);
        }

        Err(Error::new(self.clone(), Write, UnknownFileSystem))
    }
}
