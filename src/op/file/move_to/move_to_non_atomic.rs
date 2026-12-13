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
}
