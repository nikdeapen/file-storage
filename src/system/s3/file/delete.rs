use crate::system::s3::s3_path::RUNTIME;
use crate::system::S3Path;
use crate::Error;
use crate::Operation::Delete;

impl<'a> S3Path<'a> {
    //! Delete

    /// See `FilePath::delete`.
    pub(crate) fn delete(self) -> Result<(), Error> {
        RUNTIME.block_on(self.delete_async())
    }

    /// See `FilePath::delete`.
    async fn delete_async(self) -> Result<(), Error> {
        let response = Self::get_client(self.endpoint)
            .await
            .delete_object()
            .bucket(self.bucket)
            .key(self.key)
            .send()
            .await;
        match response {
            Ok(_response) => Ok(()),
            Err(error) => Err(self.sdk_error(Delete, error)),
        }
    }
}
