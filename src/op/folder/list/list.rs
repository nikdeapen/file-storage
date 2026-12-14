use crate::Operation::List;
use crate::{Backend, Error, FolderPath, ListOp};

impl FolderPath {
    //! List

    /// Creates a list operation on the folder.
    ///
    /// # Note
    /// - Only the files and folders directly in the folder are listed. See `list_files`.
    /// - They are sorted by the bytes of their paths. A folder's path ends with its separator.
    /// - A missing folder lists nothing. On S3 a missing bucket is an error.
    /// - The listing ends after its first error.
    /// - On S3 a folder is the start of a key, up to a `/`, that some key shares.
    /// - Local symlinks are followed. A link to a folder is listed as a folder.
    /// - Local entries that are neither files nor folders, such as sockets, are skipped.
    /// - A local name that is not UTF-8 is an error.
    pub fn list(&self) -> Result<ListOp, Error> {
        self.list_with_prefix("")
    }

    /// Creates a list operation on the entries whose paths start with the `prefix`.
    ///
    /// # Note
    /// - The `prefix` is matched to the path after the folder, such as `logs/2026-`.
    /// - Its separators must be the folder's `file_separator`.
    /// - It lists like `list` otherwise.
    pub fn list_with_prefix<S>(&self, prefix: S) -> Result<ListOp, Error>
    where
        S: AsRef<str>,
    {
        let prefix: &str = prefix.as_ref();
        match Backend::of(self.path(), List)? {
            Backend::Local(path) => path.list(prefix).map(ListOp::new),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => path.list(prefix).map(ListOp::new),
            #[cfg(any(feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.list(prefix).map(ListOp::new),
        }
    }
}
