use crate::system::{LocalListFilesOp, LocalPath};
use crate::Error;

impl<'a> LocalPath<'a> {
    //! List Files

    /// See `FolderPath::list_files_with_prefix`.
    pub(crate) fn list_files(self, prefix: &str) -> Result<LocalListFilesOp, Error> {
        LocalListFilesOp::new(self.path.clone_make_folder(), true, prefix)
    }

    /// See `FolderPath::list_files_unsorted`.
    pub(crate) fn list_files_unsorted(self) -> Result<LocalListFilesOp, Error> {
        LocalListFilesOp::new(self.path.clone_make_folder(), false, "")
    }
}
