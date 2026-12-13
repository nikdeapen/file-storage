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
        match Backend::of(self.path(), List)? {
            Backend::Local(path) => path.list().map(ListOp::new),
            #[cfg(any(feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.list().map(ListOp::new),
        }
    }
}
