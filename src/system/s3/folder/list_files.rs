use crate::system::s3::folder::{S3ListFilesOp, S3ListOp};
use crate::system::s3::s3_path::RUNTIME;
use crate::system::S3Path;
use crate::Error;

impl<'a> S3Path<'a> {
    //! List Files

    /// See `FolderPath::list_files_with_prefix`.
    pub(crate) fn list_files(self, prefix: &str) -> Result<S3ListFilesOp, Error> {
        RUNTIME
            .block_on(S3ListOp::from_async(self, prefix, false))
            .map(S3ListFilesOp::from)
    }
}
