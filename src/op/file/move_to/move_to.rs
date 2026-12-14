use crate::Operation::Move;
use crate::Reason::FileAlreadyExists;
#[cfg(any(feature = "memory", feature = "minio", feature = "r2", feature = "s3"))]
use crate::Reason::UnsupportedOperation;
use crate::{Backend, Error, FilePath};

impl FilePath {
    //! Move To

    /// Moves the file to the `target`.
    ///
    /// # Atomic
    /// - The file is renamed in one step. Nothing sees both files, or neither.
    /// - It fails with `FileAlreadyExists` if the target exists.
    /// - A move within one local file system or one in-memory store is atomic.
    /// - Any other move fails with `UnsupportedOperation`. See `move_to_non_atomic`.
    ///
    /// # Note
    /// - A missing file fails with `FileNotFound`, like in `exists`.
    /// - The target's missing folders are created.
    /// - A local symlink to a file is moved itself, not its target.
    /// - A broken symlink or a symlink to a folder fails with `FileNotFound`, like in `exists`.
    pub fn move_to(&self, target: &FilePath) -> Result<(), Error> {
        self.move_to_inner(target, false)
    }

    /// Moves the file to the `target` if the target does not exist.
    ///
    /// # Atomic
    /// - The file is renamed in one step. Nothing sees both files, or neither.
    /// - A move within one local file system or one in-memory store is atomic.
    /// - Any other move fails with `UnsupportedOperation`. See `move_to_non_atomic_if_not_exists`.
    ///
    /// # Note
    /// - It is `true` if the file was moved. It is `false` if the target already exists.
    /// - A missing source file fails with `FileNotFound`.
    pub fn move_to_if_not_exists(&self, target: &FilePath) -> Result<bool, Error> {
        match self.move_to_inner(target, false) {
            Ok(()) => Ok(true),
            Err(error) if error.reason() == FileAlreadyExists => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Moves the file to the `target`, replacing the target if it already exists.
    ///
    /// # Atomic
    /// - The file is renamed in one step, replacing any existing file at `target`.
    /// - A move within one local file system or one in-memory store is atomic.
    /// - Any other move fails with `UnsupportedOperation`. See `move_to_non_atomic_overwrite`.
    ///
    /// # Note
    /// - A missing source file fails with `FileNotFound`.
    /// - A local folder at the target path is an error.
    pub fn move_to_overwrite(&self, target: &FilePath) -> Result<(), Error> {
        self.move_to_inner(target, true)
    }

    /// Dispatches an atomic move to the matching backend.
    fn move_to_inner(&self, target: &FilePath, replace: bool) -> Result<(), Error> {
        let source: Backend = Backend::of(self.path(), Move)?;
        match (source, Backend::of(target.path(), Move)?) {
            (Backend::Local(source), Backend::Local(target)) => source.move_to(target, replace),
            #[cfg(feature = "memory")]
            (Backend::Memory(source), Backend::Memory(target)) => source.move_to(target, replace),
            #[cfg(any(feature = "memory", feature = "minio", feature = "r2", feature = "s3"))]
            _ => Err(Error::new(self.clone(), Move, UnsupportedOperation)),
        }
    }
}
