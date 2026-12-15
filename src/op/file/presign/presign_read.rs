use crate::Operation::Presign;
use crate::Reason::UnsupportedOperation;
use crate::{Backend, Error, FilePath};
use std::time::Duration;

impl FilePath {
    //! Presign Read

    /// Creates a URL that reads the file without credentials until it `expires`.
    ///
    /// # Note
    /// - Only S3 files can be presigned. Other files fail with `UnsupportedOperation`.
    /// - S3 limits `expires` to 7 days.
    /// - It doesn't check that the file exists. A missing file fails when the URL is read.
    /// - The URL also stops working when the credentials that signed it expire.
    #[cfg_attr(not(any(feature = "r2", feature = "s3")), allow(unused_variables))]
    pub fn presign_read(&self, expires: Duration) -> Result<String, Error> {
        match Backend::of(self.path(), Presign)? {
            Backend::Local(_) => Err(Error::new(self.clone(), Presign, UnsupportedOperation)),
            #[cfg(feature = "memory")]
            Backend::Memory(_) => Err(Error::new(self.clone(), Presign, UnsupportedOperation)),
            #[cfg(any(feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.presign_read(expires),
        }
    }
}
