use crate::Operation::Write;
use crate::{Backend, Error, FilePath, Headers};

impl FilePath {
    //! Write With Headers

    /// Writes the `data` to a new file with the `headers`.
    ///
    /// # Note
    /// - It fails with `FileAlreadyExists` if the file already exists.
    /// - The file is created atomically. See `write_with_headers_if_not_exists`.
    /// - Backends with object metadata, such as S3, apply the headers. See `Headers`.
    /// - The local file system ignores the headers.
    pub fn write_with_headers<D>(&self, data: D, headers: &Headers) -> Result<(), Error>
    where
        D: AsRef<[u8]>,
    {
        self.expect_created(
            Write,
            self.write_with_headers_if_not_exists(data, headers)?
                .then_some(()),
        )
    }

    /// Writes the `data` to a new file with the `headers` if the file does not exist.
    ///
    /// # Atomic
    /// - Only one writer can create the file. The others get `false`.
    ///
    /// # Note
    /// - It is `true` if the file was written. It is `false` if the file already exists.
    /// - Backends with object metadata, such as S3, apply the headers. See `Headers`.
    /// - The local file system ignores the headers.
    /// - A local folder at the path is an error.
    #[cfg_attr(
        not(any(feature = "memory", feature = "minio", feature = "r2", feature = "s3")),
        allow(unused_variables)
    )]
    pub fn write_with_headers_if_not_exists<D>(
        &self,
        data: D,
        headers: &Headers,
    ) -> Result<bool, Error>
    where
        D: AsRef<[u8]>,
    {
        match Backend::of(self.path(), Write)? {
            Backend::Local(path) => path.write_data_if_not_exists(data.as_ref()),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => path.write_with_headers_if_not_exists(data.as_ref(), headers),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.write_with_headers_if_not_exists(data, headers),
        }
    }
}
