use crate::Operation::List;
use crate::{Backend, Error, FolderPath, ListOp};

impl FolderPath {
    //! List

    /// Creates a list operation on the folder.
    ///
    /// # Note
    /// - Only the files and folders directly in the folder are listed. See `list_files`.
    /// - They are sorted by the bytes of their paths. A folder's path ends with its separator.
    /// - A missing folder lists nothing. On Cloudflare R2 a missing bucket is an error.
    /// - The listing ends after its first error.
    /// - On Cloudflare R2 a folder is the start of a key, up to a `/`, that some key shares.
    /// - Local symlinks are followed. A link to a folder is listed as a folder.
    /// - Local entries that are neither files nor folders, such as sockets, are skipped.
    /// - A local name that is not UTF-8 is an error.
    pub fn list(&self) -> Result<ListOp, Error> {
        match Backend::of(self.path(), List)? {
            Backend::Local(path) => path.list().map(ListOp::new),
            #[cfg(feature = "s3-api")]
            Backend::S3(path) => path.list().map(ListOp::new),
        }
    }
}
