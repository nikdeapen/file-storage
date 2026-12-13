use crate::system::{LocalListOp, LocalPath};
use crate::Error;

impl<'a> LocalPath<'a> {
    //! List

    /// See `FolderPath::list_with_prefix`.
    pub(crate) fn list(self, prefix: &str) -> Result<LocalListOp, Error> {
        LocalListOp::new(self.path.clone_make_folder(), prefix)
    }
}
