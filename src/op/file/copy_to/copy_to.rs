#[cfg(feature = "memory")]
use crate::MemoryPath;
use crate::{Backend, Error, FilePath, Operation, ReadOp, Reason, WriteOp};
#[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
use crate::{S3CopyResult, S3Path};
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
        target.expect_created(
            Operation::Copy,
            self.copy_to_if_not_exists(target)?.then_some(()),
        )
    }

    /// Copies the file to the `target` if the target does not exist.
    ///
    /// # Atomic
    /// - The target is created like `write_if_not_exists` creates a file.
    /// - Only one writer can create the target. Others get `Ok(false)`.
    ///
    /// # Note
    /// - It is `true` if the file was copied. It is `false` if the target already exists.
    /// - A missing source file fails with `FileNotFound`.
    pub fn copy_to_if_not_exists(&self, target: &FilePath) -> Result<bool, Error> {
        Backend::of(self.path(), Operation::Copy)?;
        Backend::of(target.path(), Operation::Copy)?;
        #[cfg(feature = "memory")]
        if let (Some(path), Some(target)) =
            (MemoryPath::new(self.path()), MemoryPath::new(target.path()))
        {
            return path.copy_to(target, false);
        }
        #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
        if let (Some(path), Some(target)) = (S3Path::new(self.path()), S3Path::new(target.path())) {
            match path.copy_to(target, false)? {
                S3CopyResult::Copied => return Ok(true),
                S3CopyResult::AlreadyExists => return Ok(false),
                S3CopyResult::Stream => {}
            }
        }
        self.stream_to_if_not_exists(target)
    }

    /// Copies the file to the `target`, replacing the target if it already exists.
    ///
    /// # Atomic
    /// - The target is replaced whole, like `overwrite`. Readers never see part of a file.
    ///
    /// # Note
    /// - A missing source file fails with `FileNotFound`.
    /// - S3 headers are copied. A local copy is a new file with default permissions.
    pub fn copy_to_overwrite(&self, target: &FilePath) -> Result<(), Error> {
        Backend::of(self.path(), Operation::Copy)?;
        Backend::of(target.path(), Operation::Copy)?;
        #[cfg(feature = "memory")]
        if let (Some(path), Some(target)) =
            (MemoryPath::new(self.path()), MemoryPath::new(target.path()))
        {
            path.copy_to(target, true)?;
            return Ok(());
        }
        #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
        if let (Some(path), Some(target)) = (S3Path::new(self.path()), S3Path::new(target.path())) {
            if matches!(path.copy_to(target, true)?, S3CopyResult::Copied) {
                return Ok(());
            }
        }
        self.stream_to_overwrite(target)
    }

    /// Copies the file to a new `target` by streaming the data through this process.
    fn stream_to_if_not_exists(&self, target: &FilePath) -> Result<bool, Error> {
        let read: ReadOp = self
            .read()
            .map_err(|error| error.with_operation(Operation::Copy))?;
        let Some(write) = target
            .write_if_not_exists()
            .map_err(|error| error.with_operation(Operation::Copy))?
        else {
            return Ok(false);
        };
        match self.stream_into(target, read, write) {
            Ok(()) => Ok(true),
            Err(error) if error.reason() == Reason::FileAlreadyExists => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Copies the file over `target` by streaming the data through this process.
    fn stream_to_overwrite(&self, target: &FilePath) -> Result<(), Error> {
        let read: ReadOp = self
            .read()
            .map_err(|error| error.with_operation(Operation::Copy))?;
        let write: WriteOp = target
            .overwrite()
            .map_err(|error| error.with_operation(Operation::Copy))?;
        self.stream_into(target, read, write)
    }

    /// Streams all bytes and metadata from `read` into `write` and closes `write`.
    fn stream_into(
        &self,
        target: &FilePath,
        mut read: ReadOp,
        mut write: WriteOp,
    ) -> Result<(), Error> {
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
        // Close the source handle before replacing the target (required on Windows for self-copy).
        drop(read);
        write
            .close()
            .map_err(|error| error.with_operation(Operation::Copy))
    }
}
