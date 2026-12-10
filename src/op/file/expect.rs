use crate::Reason::{FileAlreadyExists, FileNotFound};
use crate::{Error, FilePath, Operation};

impl FilePath {
    //! Expect

    /// Gets the `value` of the `operation`, which is `None` if the file does not exist.
    ///
    /// # Note
    /// - It fails with `FileNotFound` for `None`.
    pub(in crate::op) fn expect_found<T>(
        &self,
        operation: Operation,
        value: Option<T>,
    ) -> Result<T, Error> {
        value.ok_or_else(|| Error::new(self.clone(), operation, FileNotFound))
    }

    /// Gets the `value` of the `operation`, which is `None` if the file already exists.
    ///
    /// # Note
    /// - It fails with `FileAlreadyExists` for `None`.
    pub(in crate::op) fn expect_created<T>(
        &self,
        operation: Operation,
        value: Option<T>,
    ) -> Result<T, Error> {
        value.ok_or_else(|| Error::new(self.clone(), operation, FileAlreadyExists))
    }
}
