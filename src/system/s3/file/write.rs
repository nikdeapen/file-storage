use crate::system::s3::s3_path::RUNTIME;
use crate::system::s3::{with_s3_headers, S3Headers};
use crate::system::{S3Path, S3WriteOp};
use crate::Operation::Write;
use crate::{Error, FileVersion, Headers};
use aws_sdk_s3::error::{ProvideErrorMetadata, SdkError};
use aws_sdk_s3::operation::put_object::builders::PutObjectFluentBuilder;
use aws_sdk_s3::primitives::ByteStream;
use aws_sdk_s3::Client;
use bytes::Bytes;

impl<'a> S3Path<'a> {
    //! Write

    /// See `FilePath::write_if_not_exists`.
    pub(crate) fn write_if_not_exists(self) -> Result<Option<S3WriteOp>, Error> {
        RUNTIME.block_on(self.write_if_not_exists_async())
    }

    /// See `FilePath::write_data_if_not_exists`.
    pub(crate) fn write_data_if_not_exists<D>(self, data: D) -> Result<bool, Error>
    where
        D: AsRef<[u8]>,
    {
        self.write_with_headers_if_not_exists(data, &Headers::new())
    }

    /// See `FilePath::overwrite`.
    pub(crate) fn overwrite_op(self) -> S3WriteOp {
        let client: Client = RUNTIME.block_on(self.client());
        S3WriteOp::new(client, self.bucket, self.key, true)
    }

    /// See `FilePath::write_if_not_exists`.
    ///
    /// # Note
    /// - The check here only finds an existing file early. The atomic step is in `close`.
    /// - `close` completes the upload only if the file still does not exist.
    async fn write_if_not_exists_async(self) -> Result<Option<S3WriteOp>, Error> {
        if self.has_file(Write).await? {
            return Ok(None);
        }
        let client: Client = self.client().await;
        Ok(Some(S3WriteOp::new(client, self.bucket, self.key, false)))
    }
}

impl<'a> S3Path<'a> {
    //! Write With Headers

    /// The maximum payload size S3 accepts in a single `PutObject` request.
    const MAX_PUT_SIZE: u64 = 5 * 1024 * 1024 * 1024;

    /// See `FilePath::overwrite_with_headers`.
    pub(crate) fn overwrite_with_headers<D>(self, data: D, headers: &Headers) -> Result<(), Error>
    where
        D: AsRef<[u8]>,
    {
        RUNTIME.block_on(self.overwrite_with_headers_async(data.as_ref(), headers))
    }

    /// See `FilePath::write_with_headers_if_not_exists`.
    pub(crate) fn write_with_headers_if_not_exists<D>(
        self,
        data: D,
        headers: &Headers,
    ) -> Result<bool, Error>
    where
        D: AsRef<[u8]>,
    {
        RUNTIME.block_on(self.write_with_headers_if_not_exists_async(data.as_ref(), headers))
    }

    /// See `FilePath::overwrite_with_headers_if_unchanged`.
    pub(crate) fn overwrite_with_headers_if_unchanged(
        self,
        data: &[u8],
        headers: &Headers,
        version: &FileVersion,
    ) -> Result<Option<FileVersion>, Error> {
        RUNTIME.block_on(self.overwrite_with_headers_if_unchanged_async(data, headers, version))
    }

    /// See `FilePath::overwrite_with_headers_if_unchanged`.
    ///
    /// # Note
    /// - S3 answers a changed file with `PreconditionFailed` or `ConditionalRequestConflict`.
    /// - S3 answers a deleted file with `NoSuchKey`.
    /// - The new version is the ETag S3 answers a write with.
    async fn overwrite_with_headers_if_unchanged_async(
        self,
        data: &[u8],
        headers: &Headers,
        version: &FileVersion,
    ) -> Result<Option<FileVersion>, Error> {
        if (data.len() as u64) > Self::MAX_PUT_SIZE {
            let op: S3WriteOp = S3WriteOp::new(self.client().await, self.bucket, self.key, true);
            return match op
                .write_all_async(data, headers, Some(version.as_str()))
                .await
            {
                Ok(Some(e_tag)) => Ok(Some(FileVersion::new(e_tag))),
                Ok(None) => Err(Error::from_message(
                    self.path.clone(),
                    Write,
                    "S3 sent no version for the write",
                )),
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::AlreadyExists | std::io::ErrorKind::NotFound
                    ) =>
                {
                    Ok(None)
                }
                Err(error) => Err(Error::from_source(self.path.clone(), Write, error)),
            };
        }
        let request: PutObjectFluentBuilder = self
            .put_request(data, headers)
            .await
            .if_match(version.as_str());
        match request.send().await {
            Ok(output) => match output.e_tag() {
                Some(e_tag) => Ok(Some(FileVersion::new(e_tag))),
                None => Err(Error::from_message(
                    self.path.clone(),
                    Write,
                    "S3 sent no version for the write",
                )),
            },
            Err(SdkError::ServiceError(error))
                if matches!(
                    error.err().code(),
                    Some("PreconditionFailed" | "ConditionalRequestConflict" | "NoSuchKey")
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(self.sdk_error(Write, error)),
        }
    }

    /// See `FilePath::overwrite_with_headers`.
    async fn overwrite_with_headers_async(
        self,
        data: &[u8],
        headers: &Headers,
    ) -> Result<(), Error> {
        if (data.len() as u64) > Self::MAX_PUT_SIZE {
            let op: S3WriteOp = S3WriteOp::new(self.client().await, self.bucket, self.key, true);
            return op
                .write_all_async(data, headers, None)
                .await
                .map(|_| ())
                .map_err(|error| Error::from_source(self.path.clone(), Write, error));
        }
        match self.put_request(data, headers).await.send().await {
            Ok(_output) => Ok(()),
            Err(error) => Err(self.sdk_error(Write, error)),
        }
    }

    /// See `FilePath::write_with_headers_if_not_exists`.
    async fn write_with_headers_if_not_exists_async(
        self,
        data: &[u8],
        headers: &Headers,
    ) -> Result<bool, Error> {
        if (data.len() as u64) > Self::MAX_PUT_SIZE {
            let op: S3WriteOp = S3WriteOp::new(self.client().await, self.bucket, self.key, false);
            return match op.write_all_async(data, headers, None).await {
                Ok(_) => Ok(true),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
                Err(error) => Err(Error::from_source(self.path.clone(), Write, error)),
            };
        }
        let request: PutObjectFluentBuilder =
            self.put_request(data, headers).await.if_none_match("*");
        match request.send().await {
            Ok(_output) => Ok(true),
            Err(SdkError::ServiceError(error))
                if matches!(
                    error.err().code(),
                    Some("PreconditionFailed" | "ConditionalRequestConflict")
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(self.sdk_error(Write, error)),
        }
    }

    /// Builds a `put_object` request with the `data` body and the `headers`.
    async fn put_request(self, data: &[u8], headers: &Headers) -> PutObjectFluentBuilder {
        let body: ByteStream = ByteStream::from(Bytes::copy_from_slice(data));
        let request: PutObjectFluentBuilder = self
            .client()
            .await
            .put_object()
            .bucket(self.bucket)
            .key(self.key)
            .body(body);
        with_s3_headers!(request, S3Headers::from(headers))
    }
}
