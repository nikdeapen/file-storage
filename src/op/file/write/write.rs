use crate::Operation::Write;
use crate::{Backend, Error, FilePath, WriteOp};

impl FilePath {
    //! Write

    /// Opens a write operation to create the file.
    ///
    /// # Note
    /// - It fails with `FileAlreadyExists` if the file already exists.
    /// - The file is created atomically. See `write_if_not_exists`.
    /// - The operation must be closed with `WriteOp::close` to commit the write.
    pub fn write(&self) -> Result<WriteOp, Error> {
        self.expect_created(Write, self.write_if_not_exists()?)
    }

    /// Opens a write operation to create the file if it does not exist.
    ///
    /// # Atomic
    /// - Only one writer can create the file.
    /// - The file is created by `WriteOp::close`.
    /// - If another writer created it first, `close` fails with `FileAlreadyExists`.
    ///
    /// # Note
    /// - It is `None` if the file already exists.
    /// - The operation must be closed with `WriteOp::close` to commit the write.
    /// - A local write goes to a temp file in the same folder until then. See `WriteOp`.
    /// - A local symlink at the path is followed. Writing through a broken link creates its target.
    /// - A local folder at the path is an error.
    pub fn write_if_not_exists(&self) -> Result<Option<WriteOp>, Error> {
        match Backend::of(self.path(), Write)? {
            Backend::Local(path) => path
                .write_if_not_exists()
                .map(|op| op.map(|op| WriteOp::new(self.clone(), op))),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => path
                .write_if_not_exists()
                .map(|op| op.map(|op| WriteOp::new(self.clone(), op))),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => path
                .write_if_not_exists()
                .map(|op| op.map(|op| WriteOp::new(self.clone(), op))),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Error, FilePath, Headers, Operation, Reason, StoragePath};

    #[test]
    fn other_hosts_path_is_unknown_file_system() {
        let path: &str = if cfg!(windows) {
            "/folder/file.txt"
        } else {
            "C:\\folder\\file.txt"
        };
        let file: FilePath = StoragePath::parse(path).unwrap().into_file().unwrap();
        let errors: [Error; 3] = [
            file.write().err().unwrap(),
            file.write_data("data").unwrap_err(),
            file.overwrite_with_headers("data", &Headers::new())
                .unwrap_err(),
        ];
        for error in errors {
            assert_eq!(error.operation(), Operation::Write);
            assert_eq!(error.reason(), Reason::UnknownFileSystem);
        }
    }
}
