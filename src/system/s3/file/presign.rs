use crate::system::s3::s3_path::RUNTIME;
use crate::system::S3Path;
use crate::Error;
use crate::Operation::Presign;
use aws_sdk_s3::presigning::{PresignedRequest, PresigningConfig};
use aws_sdk_s3::Client;
use std::time::Duration;

impl<'a> S3Path<'a> {
    //! Presign

    /// See `FilePath::presign_read`.
    pub(crate) fn presign_read(self, expires: Duration) -> Result<String, Error> {
        let config: PresigningConfig = PresigningConfig::expires_in(expires)
            .map_err(|error| Error::from_message(self.path.clone(), Presign, error.to_string()))?;
        let request: PresignedRequest = RUNTIME
            .block_on(async {
                let client: Client = self.client().await;
                client
                    .get_object()
                    .bucket(self.bucket)
                    .key(self.key)
                    .presigned(config)
                    .await
            })
            .map_err(|error| self.sdk_error(Presign, error))?;
        Ok(request.uri().to_string())
    }
}
