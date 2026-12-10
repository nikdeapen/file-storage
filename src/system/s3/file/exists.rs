use crate::system::s3::s3_path::RUNTIME;
use crate::system::S3Path;
use crate::Operation::Exists;
use crate::{Error, Operation};
use aws_sdk_s3::error::SdkError;
use aws_sdk_s3::operation::head_object::HeadObjectOutput;

impl<'a> S3Path<'a> {
    //! Exists

    /// See `FilePath::exists`.
    pub(crate) fn exists(self) -> Result<bool, Error> {
        RUNTIME.block_on(self.has_file(Exists))
    }

    /// Checks if the file exists, as part of the `operation`.
    ///
    /// # Note
    /// - R2 answers HEAD for a missing bucket with the same 404 as a missing key. Both are `false`.
    pub(in crate::system::s3) async fn has_file(self, operation: Operation) -> Result<bool, Error> {
        Ok(self.head_object(operation).await?.is_some())
    }

    /// Sends a HEAD for the file, as part of the `operation`.
    ///
    /// # Note
    /// - It is `None` for a missing file or bucket. R2 answers both with the same 404.
    pub(in crate::system::s3) async fn head_object(
        self,
        operation: Operation,
    ) -> Result<Option<HeadObjectOutput>, Error> {
        let response = Self::get_client(self.endpoint)
            .await
            .head_object()
            .bucket(self.bucket)
            .key(self.key)
            .send()
            .await;
        match response {
            Ok(output) => Ok(Some(output)),
            Err(SdkError::ServiceError(e)) if e.err().is_not_found() => Ok(None),
            Err(error) => Err(self.sdk_error(operation, error)),
        }
    }
}
