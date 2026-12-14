use crate::Operation::ListFiles;
use crate::{Backend, Error, FolderPath, ListFilesOp};

impl FolderPath {
    //! List Files

    /// Creates a list-files operation on the folder.
    ///
    /// # Note
    /// - Every file beneath the folder is listed, not just the files directly in it.
    /// - The files are sorted by the bytes of their paths.
    /// - A missing folder lists nothing. On S3 a missing bucket is an error.
    /// - The listing ends after its first error.
    /// - S3 keys that end with `/` are folder markers. They are skipped.
    /// - Local symlinks are followed. A file in a linked folder is listed under the link's path.
    /// - A link back to a folder being listed is skipped.
    /// - Local entries that are neither files nor folders, such as sockets, are skipped.
    /// - A local file name that is not UTF-8 is an error.
    pub fn list_files(&self) -> Result<ListFilesOp, Error> {
        self.list_files_with_prefix("")
    }

    /// Creates a list-files operation on the files whose paths start with the `prefix`.
    ///
    /// # Note
    /// - The `prefix` is matched to the path after the folder, such as `logs/2026-`.
    /// - Its separators must be the folder's `file_separator`.
    /// - It lists like `list_files` otherwise.
    /// - S3 sends only the matching files. A local listing skips the other folders.
    pub fn list_files_with_prefix<S>(&self, prefix: S) -> Result<ListFilesOp, Error>
    where
        S: AsRef<str>,
    {
        let prefix: &str = prefix.as_ref();
        match Backend::of(self.path(), ListFiles)? {
            Backend::Local(path) => path.list_files(prefix).map(ListFilesOp::new),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => path.list_files(prefix).map(ListFilesOp::new),
            #[cfg(any(feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.list_files(prefix).map(ListFilesOp::new),
        }
    }

    /// Creates a list-files operation on the folder where the files may be unsorted.
    ///
    /// # Note
    /// - It lists the same files as `list_files`, in any order.
    pub fn list_files_unsorted(&self) -> Result<ListFilesOp, Error> {
        match Backend::of(self.path(), ListFiles)? {
            Backend::Local(path) => path.list_files_unsorted().map(ListFilesOp::new),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => path.list_files("").map(ListFilesOp::new),
            #[cfg(any(feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.list_files("").map(ListFilesOp::new),
        }
    }
}
