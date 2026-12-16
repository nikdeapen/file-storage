use crate::Operation::Read;
use crate::{Backend, Error, FilePath};

impl FilePath {
    //! Read Vec

    /// Reads the file as a `Vec`.
    ///
    /// # Note
    /// - A missing file fails with `FileNotFound`. See `read_if_exists` for what counts as missing.
    pub fn read_as_vec(&self) -> Result<Vec<u8>, Error> {
        self.expect_found(Read, self.read_as_vec_if_exists()?)
    }

    /// Reads the file as a `Vec` if it exists.
    ///
    /// # Note
    /// - It is `None` if the file does not exist. See `read_if_exists` for what counts as missing.
    pub fn read_as_vec_if_exists(&self) -> Result<Option<Vec<u8>>, Error> {
        let mut target: Vec<u8> = Vec::default();
        if let Some(content_len) = self.read_to_vec_if_exists(&mut target)? {
            debug_assert_eq!(content_len, target.len());
            Ok(Some(target))
        } else {
            Ok(None)
        }
    }

    /// Reads the file to the end of the `target` `Vec`.
    ///
    /// # Note
    /// - It returns the number of bytes read.
    /// - A missing file fails with `FileNotFound`. See `read_if_exists` for what counts as missing.
    /// - On error the `target` is left as it was.
    pub fn read_to_vec(&self, target: &mut Vec<u8>) -> Result<usize, Error> {
        self.expect_found(Read, self.read_to_vec_if_exists(target)?)
    }

    /// Reads the file to the end of the `target` `Vec` if it exists.
    ///
    /// # Note
    /// - It returns the number of bytes read. It is `None` if the file does not exist.
    /// - See `read_if_exists` for what counts as missing.
    /// - On error the `target` is left as it was.
    pub fn read_to_vec_if_exists(&self, target: &mut Vec<u8>) -> Result<Option<usize>, Error> {
        let original_len: usize = target.len();
        let result: Result<Option<usize>, Error> = self.read_to_vec_from_backend(target);
        if result.is_err() {
            target.truncate(original_len);
        }
        result
    }

    /// Reads the file to the `target` `Vec` from its backend.
    fn read_to_vec_from_backend(&self, target: &mut Vec<u8>) -> Result<Option<usize>, Error> {
        match Backend::of(self.path(), Read)? {
            Backend::Local(path) => path.read_to_vec_if_exists(target),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => path.read_to_vec_if_exists(target),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.read_to_vec_if_exists(target),
        }
    }
}
