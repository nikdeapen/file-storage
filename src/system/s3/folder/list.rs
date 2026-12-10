use crate::system::s3::folder::S3ListOp;
use crate::system::s3::s3_path::RUNTIME;
use crate::system::S3Path;
use crate::Error;

impl<'a> S3Path<'a> {
    //! List

    /// See `FolderPath::list`.
    pub(crate) fn list(self) -> Result<S3ListOp, Error> {
        RUNTIME.block_on(S3ListOp::from_async(self, "", true))
    }
}
