use crate::op::ListOpInner;
use crate::Operation::List;
#[cfg(feature = "r2")]
use crate::R2Path;
use crate::Reason::UnknownFileSystem;
use crate::{Error, FolderPath, ListOp, LocalPath};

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
        if let Some(path) = LocalPath::new(self.path()) {
            return path.list().map(|op| ListOp {
                inner: ListOpInner::Local(op),
            });
        }

        #[cfg(feature = "r2")]
        if let Some(path) = R2Path::new(self.path()) {
            return path.list().map(|op| ListOp {
                inner: ListOpInner::R2(op),
            });
        }

        Err(Error::new(self.clone(), List, UnknownFileSystem))
    }
}
