use crate::system::r2::r2_path::RUNTIME;
use crate::system::r2::R2Headers;
use crate::system::{R2Path, R2WriteOp};
use crate::Operation::Write;
use crate::{Error, FileVersion, Headers};
use aws_sdk_s3::error::{ProvideErrorMetadata, SdkError};
use aws_sdk_s3::operation::put_object::builders::PutObjectFluentBuilder;
use aws_sdk_s3::primitives::ByteStream;
use bytes::Bytes;

impl<'a> R2Path<'a> {
    //! Write

    /// See `FilePath::write_if_not_exists`.
    pub(crate) fn write_if_not_exists(self) -> Result<Option<R2WriteOp>, Error> {
        RUNTIME.block_on(self.write_if_not_exists_async())
    }

    /// See `FilePath::write_data_if_not_exists`.
    pub(crate) fn write_data_if_not_exists<D>(self, data: D) -> Result<bool, Error>
    where
        D: AsRef<[u8]>,
    {
        self.write_with_headers_if_not_exists(data, &Headers::new())
    }

    /// See `FilePath::write_if_not_exists`.
    ///
    /// # Note
    /// - The check here only finds an existing file early. The atomic step is in `close`.
    /// - `close` completes the upload only if the file still does not exist.
    async fn write_if_not_exists_async(self) -> Result<Option<R2WriteOp>, Error> {
        if self.has_file(Write).await? {
            return Ok(None);
        }
        Ok(Some(R2WriteOp::new(self.endpoint, self.bucket, self.key)))
    }
}

impl<'a> R2Path<'a> {
    //! Write With Headers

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
    /// - R2 answers a changed file with `PreconditionFailed` and a deleted one with `NoSuchKey`.
    /// - The new version is the ETag R2 answers a write with.
    async fn overwrite_with_headers_if_unchanged_async(
        self,
        data: &[u8],
        headers: &Headers,
        version: &FileVersion,
    ) -> Result<Option<FileVersion>, Error> {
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
                    "R2 sent no version for the write",
                )),
            },
            Err(SdkError::ServiceError(error))
                if matches!(error.err().code(), Some("PreconditionFailed" | "NoSuchKey")) =>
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
        let request: PutObjectFluentBuilder =
            self.put_request(data, headers).await.if_none_match("*");
        match request.send().await {
            Ok(_output) => Ok(true),
            Err(SdkError::ServiceError(error))
                if error.err().code() == Some("PreconditionFailed") =>
            {
                Ok(false)
            }
            Err(error) => Err(self.sdk_error(Write, error)),
        }
    }

    /// Builds a `put_object` request with the `data` body and the `headers`.
    async fn put_request(self, data: &[u8], headers: &Headers) -> PutObjectFluentBuilder {
        let body: ByteStream = ByteStream::from(Bytes::copy_from_slice(data));
        let headers: R2Headers = R2Headers::from(headers);
        Self::get_client(self.endpoint)
            .await
            .put_object()
            .bucket(self.bucket)
            .key(self.key)
            .body(body)
            .set_content_type(headers.content_type)
            .set_cache_control(headers.cache_control)
            .set_content_encoding(headers.content_encoding)
            .set_content_disposition(headers.content_disposition)
            .set_content_language(headers.content_language)
            .set_metadata(headers.metadata)
    }
}
