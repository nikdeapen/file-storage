use crate::system::r2::folder::R2ListOp;
use crate::system::r2::r2_path::RUNTIME;
use crate::system::R2Path;
use crate::Error;

impl<'a> R2Path<'a> {
    //! List

    /// See `FolderPath::list`.
    pub(crate) fn list(self) -> Result<R2ListOp, Error> {
        RUNTIME.block_on(R2ListOp::from_async(self))
    }
}
