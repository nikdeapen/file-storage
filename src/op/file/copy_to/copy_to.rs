use crate::{Error, FilePath, Operation, ReadOp, WriteOp};

impl FilePath {
    //! Copy To

    /// Copies the file to the `target`.
    ///
    /// # Atomic
    /// - The target is created like `write` creates a file. It appears whole or not at all.
    /// - It fails with `FileAlreadyExists` if the target exists.
    ///
    /// # Note
    /// - A missing file fails with `FileNotFound`, like in `read`.
    /// - The data streams through this process, even between two Cloudflare R2 paths.
    /// - Cloudflare R2 headers are copied. A local copy is a new file with default permissions.
    pub fn copy_to(&self, target: &FilePath) -> Result<(), Error> {
        let mut read: ReadOp = self.read()?;
        let mut write: WriteOp = target.write()?;
        if let Some(size) = read.size() {
            write.set_size_hint(size);
        }
        if let Some(headers) = read.headers() {
            write.set_headers(headers);
        }
        std::io::copy(&mut read, &mut write)
            .map_err(|error| Error::from_source(self.clone(), Operation::Copy, error))?;
        write.close()
    }
}
