#[cfg(feature = "memory")]
use crate::Headers;
use crate::Operation::Write;
use crate::{Backend, Error, FilePath};

impl FilePath {
    //! Write Data

    /// Writes the `data` to a new file.
    ///
    /// # Note
    /// - It fails with `FileAlreadyExists` if the file already exists.
    /// - The file is created atomically. See `write_data_if_not_exists`.
    pub fn write_data<D>(&self, data: D) -> Result<(), Error>
    where
        D: AsRef<[u8]>,
    {
        self.expect_created(Write, self.write_data_if_not_exists(data)?.then_some(()))
    }

    /// Writes the `data` to a new file if the file does not exist.
    ///
    /// # Atomic
    /// - Only one writer can create the file. The others get `false`.
    ///
    /// # Note
    /// - It is `true` if the file was written. It is `false` if the file already exists.
    /// - A local folder at the path is an error.
    pub fn write_data_if_not_exists<D>(&self, data: D) -> Result<bool, Error>
    where
        D: AsRef<[u8]>,
    {
        match Backend::of(self.path(), Write)? {
            Backend::Local(path) => path.write_data_if_not_exists(data.as_ref()),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => {
                path.write_with_headers_if_not_exists(data.as_ref(), &Headers::new())
            }
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.write_data_if_not_exists(data),
        }
    }
}
