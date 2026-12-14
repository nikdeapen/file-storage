use crate::Operation::Write;
use crate::{Backend, Error, FilePath, Headers};

impl FilePath {
    //! Overwrite With Headers

    /// Writes the `data` to the file with the `headers`, replacing the file if it exists.
    ///
    /// # Note
    /// - Backends with object metadata, such as S3, apply the headers. See `Headers`.
    /// - The local file system ignores the headers.
    /// - Readers see the old file or the new one, never part of one.
    /// - A local symlink at the path is followed. Its target is replaced.
    /// - A local overwrite makes a new file. It has default permissions.
    /// - Hard links to the old local file keep the old data.
    /// - A local folder at the path is an error.
    #[cfg_attr(
        not(any(feature = "memory", feature = "minio", feature = "r2", feature = "s3")),
        allow(unused_variables)
    )]
    pub fn overwrite_with_headers<D>(&self, data: D, headers: &Headers) -> Result<(), Error>
    where
        D: AsRef<[u8]>,
    {
        match Backend::of(self.path(), Write)? {
            Backend::Local(path) => path.overwrite(data.as_ref()),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => path.overwrite_with_headers(data.as_ref(), headers),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.overwrite_with_headers(data, headers),
        }
    }
}
