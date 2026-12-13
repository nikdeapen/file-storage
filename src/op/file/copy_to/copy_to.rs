#[cfg(any(feature = "r2", feature = "s3"))]
use crate::S3Path;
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
    /// - Within one Cloudflare R2 account and jurisdiction, the data never leaves R2.
    /// - Within one AWS S3 region, the data never leaves S3.
    /// - Any other copy streams the data through this process.
    /// - S3 headers are copied. A local copy is a new file with default permissions.
    pub fn copy_to(&self, target: &FilePath) -> Result<(), Error> {
        #[cfg(any(feature = "r2", feature = "s3"))]
        if let (Some(path), Some(target)) = (S3Path::new(self.path()), S3Path::new(target.path())) {
            if path.copy_to(target)? {
                return Ok(());
            }
        }
        self.stream_to(target)
    }

    /// Copies the file to the `target` by streaming the data through this process.
    fn stream_to(&self, target: &FilePath) -> Result<(), Error> {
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
