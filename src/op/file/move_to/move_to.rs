use crate::Operation::Move;
#[cfg(any(feature = "memory", feature = "r2", feature = "s3"))]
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
        let source: Backend = Backend::of(self.path(), Move)?;
        match (source, Backend::of(target.path(), Move)?) {
            (Backend::Local(source), Backend::Local(target)) => source.move_to(target),
            #[cfg(feature = "memory")]
            (Backend::Memory(source), Backend::Memory(target)) => source.move_to(target),
            #[cfg(any(feature = "memory", feature = "r2", feature = "s3"))]
            _ => Err(Error::new(self.clone(), Move, UnsupportedOperation)),
        }
    }
}
