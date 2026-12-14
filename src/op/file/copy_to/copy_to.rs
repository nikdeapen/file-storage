#[cfg(feature = "memory")]
use crate::MemoryPath;
#[cfg(any(feature = "r2", feature = "s3"))]
use crate::S3Path;
use crate::{Backend, Error, FilePath, Operation, ReadOp, WriteOp};
use std::io::{Read, Write};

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
    /// - Within one Cloudflare R2 account and jurisdiction, the data stays in R2.
    /// - Within AWS S3, including across regions with the same credentials, the data stays in S3.
    /// - Objects over 5 GiB use multipart server-side copies where supported.
    /// - Any other copy streams the data through this process.
    /// - S3 headers are copied. A local copy is a new file with default permissions.
    pub fn copy_to(&self, target: &FilePath) -> Result<(), Error> {
        Backend::of(self.path(), Operation::Copy)?;
        Backend::of(target.path(), Operation::Copy)?;
        #[cfg(feature = "memory")]
        if let (Some(path), Some(target)) =
            (MemoryPath::new(self.path()), MemoryPath::new(target.path()))
        {
            return path.copy_to(target);
        }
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
        let mut read: ReadOp = self
            .read()
            .map_err(|error| error.with_operation(Operation::Copy))?;
        let mut write: WriteOp = target
            .write()
            .map_err(|error| error.with_operation(Operation::Copy))?;
        if let Some(size) = read.size() {
            write.set_size_hint(size);
        }
        if !read.headers().is_empty() {
            write.set_headers(read.headers());
        }
        let mut buffer: [u8; 8 * 1024] = [0; 8 * 1024];
        loop {
            let count: usize = match read.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => count,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    return Err(Error::from_source(self.clone(), Operation::Copy, error));
                }
            };
            write
                .write_all(&buffer[..count])
                .map_err(|error| Error::from_source(target.clone(), Operation::Copy, error))?;
        }
        write
            .close()
            .map_err(|error| error.with_operation(Operation::Copy))
    }
}
