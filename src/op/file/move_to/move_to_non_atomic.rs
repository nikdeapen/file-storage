#[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
use crate::S3Path;
use crate::{Error, FilePath, Operation, Reason};

impl FilePath {
    //! Move To Non Atomic

    /// Moves the file to the `target`, in two steps where one is not possible.
    ///
    /// # Not Atomic
    /// - Where `move_to` works, this is `move_to`.
    /// - Anywhere else it copies the file with `copy_to`, then deletes it.
    /// - Between the two steps both files exist. A crash there leaves both.
    /// - A change to the file between the two steps is lost.
    ///
    /// # Note
    /// - It fails with `FileAlreadyExists` if the target exists. The file is then kept.
    /// - Where it falls back to `copy_to`, a local symlink is followed and copied as a regular file.
    pub fn move_to_non_atomic(&self, target: &FilePath) -> Result<(), Error> {
        match self.move_to(target) {
            Err(error) if error.reason() == Reason::UnsupportedOperation => {
                self.copy_to(target)
                    .map_err(|error| error.with_operation(Operation::Move))?;
                self.delete()
                    .map_err(|error| error.with_operation(Operation::Move))
            }
            result => result,
        }
    }

    /// Moves the file to the `target` if the target does not exist, in two steps where needed.
    ///
    /// # Not Atomic
    /// - Where `move_to_if_not_exists` works, this is `move_to_if_not_exists`.
    /// - Anywhere else it copies the file with `copy_to_if_not_exists`, then deletes it if copied.
    ///
    /// # Note
    /// - It is `true` if the file was moved. It is `false` if the target already exists.
    pub fn move_to_non_atomic_if_not_exists(&self, target: &FilePath) -> Result<bool, Error> {
        match self.move_to_if_not_exists(target) {
            Err(error) if error.reason() == Reason::UnsupportedOperation => {
                let copied: bool = self
                    .copy_to_if_not_exists(target)
                    .map_err(|error| error.with_operation(Operation::Move))?;
                if copied {
                    self.delete()
                        .map_err(|error| error.with_operation(Operation::Move))?;
                }
                Ok(copied)
            }
            result => result,
        }
    }

    /// Moves the file to the `target`, replacing the target if it exists, in two steps where needed.
    ///
    /// # Not Atomic
    /// - Where `move_to_overwrite` works, this is `move_to_overwrite`.
    /// - Anywhere else it copies the file with `copy_to_overwrite`, then deletes the source.
    ///
    /// # Note
    /// - Moving a file onto itself leaves it in place.
    pub fn move_to_non_atomic_overwrite(&self, target: &FilePath) -> Result<(), Error> {
        match self.move_to_overwrite(target) {
            Err(error) if error.reason() == Reason::UnsupportedOperation => {
                self.copy_to_overwrite(target)
                    .map_err(|error| error.with_operation(Operation::Move))?;
                if !self.is_same_target(target) {
                    self.delete()
                        .map_err(|error| error.with_operation(Operation::Move))?;
                }
                Ok(())
            }
            result => result,
        }
    }

    /// Checks if `self` and `target` refer to the exact same object path.
    fn is_same_target(&self, target: &FilePath) -> bool {
        #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
        if let (Some(a), Some(b)) = (S3Path::new(self.path()), S3Path::new(target.path())) {
            return a.is_same_object(b);
        }
        self == target
    }
}
