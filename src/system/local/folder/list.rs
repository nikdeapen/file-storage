use crate::system::{LocalListOp, LocalPath};
use crate::Error;

impl<'a> LocalPath<'a> {
    //! List

    /// See `FolderPath::list`.
    pub(crate) fn list(self) -> Result<LocalListOp, Error> {
        LocalListOp::new(self.path.clone_make_folder())
    }
}
