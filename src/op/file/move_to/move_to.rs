#[cfg(feature = "r2")]
use crate::R2Path;
use crate::{Error, FilePath, LocalPath, Operation, Reason};

impl FilePath {
    //! Move To

    /// Moves the file to the `target`.
    ///
    /// # Atomic
    /// - The file is renamed in one step. Nothing sees both files, or neither.
    /// - It fails with `FileAlreadyExists` if the target exists.
    /// - Only a move within one local file system is atomic.
    /// - Any other move fails with `UnsupportedOperation`. See `move_to_non_atomic`.
    ///
    /// # Note
    /// - A missing file fails with `FileNotFound`, like in `exists`.
    /// - The target's missing folders are created.
    /// - A local symlink at the path is moved itself, not its target.
    pub fn move_to(&self, target: &FilePath) -> Result<(), Error> {
        for path in [self, target] {
            if !path.is_known_file_system() {
                let reason: Reason = Reason::UnknownFileSystem;
                return Err(Error::new(path.clone(), Operation::Move, reason));
            }
        }
        match (LocalPath::new(self.path()), LocalPath::new(target.path())) {
            (Some(source), Some(target)) => source.move_to(target),
            _ => Err(Error::new(
                self.clone(),
                Operation::Move,
                Reason::UnsupportedOperation,
            )),
        }
    }

    /// Checks if a backend on this host handles the path.
    fn is_known_file_system(&self) -> bool {
        #[cfg(feature = "r2")]
        if R2Path::new(self.path()).is_some() {
            return true;
        }
        LocalPath::new(self.path()).is_some()
    }
}
