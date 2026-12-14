use crate::system::s3::s3_path::RUNTIME;
use crate::system::s3::{sdk_message, with_s3_headers, S3Headers};
use crate::Headers;
use aws_sdk_s3::error::ProvideErrorMetadata;
use aws_sdk_s3::operation::upload_part::UploadPartOutput;
use aws_sdk_s3::primitives::ByteStream;
use aws_sdk_s3::types::{CompletedMultipartUpload, CompletedPart};
use aws_sdk_s3::Client;
use bytes::Bytes;
use std::io;

/// An S3 write operation.
///
/// # Size
/// - Every part but the last holds `part_size` bytes. R2 needs them to be the same size.
/// - The part size is `MIN_PART_SIZE` unless a size hint makes it bigger.
/// - An object can hold at most `MAX_PARTS` parts.
/// - Writing past that returns an error and marks the operation as failed.
///
/// # Upload
/// - The multipart upload starts with the first part, or at `close` for a small file.
/// - Headers set before writing go with it.
///
/// # Close
/// - The object is only created by `close`. It is not created if the file exists by then.
/// - A partial last part can only be sent by `close`. `flush` is not a durability point.
/// - Dropping the operation without calling `close` aborts the upload.
///
/// # Failure
/// - Once a part fails to upload, every later call returns an error.
/// - The object is never created with a part missing. Dropping the operation aborts the upload.
pub(crate) struct S3WriteOp {
    client: Client,
    bucket: String,
    key: String,
    upload_id: Option<String>,
    headers: Headers,

    /// The next part. It never holds more than `part_size` bytes.
    buffer: Vec<u8>,

    part_size: usize,
    part_number: i32,
    completed_parts: Vec<CompletedPart>,

    /// Whether `close` replaces the target. Otherwise it only creates the target.
    replace: bool,
    completed: bool,
    failed: bool,
}

impl S3WriteOp {
    //! Constants

    /// The minimum part size for multipart uploads.
    const MIN_PART_SIZE: usize = 5 * 1024 * 1024;

    /// The maximum part size for multipart uploads.
    const MAX_PART_SIZE: u64 = 5 * 1024 * 1024 * 1024;

    /// The most parts a multipart upload can hold.
    const MAX_PARTS: i32 = 10_000;
}

impl S3WriteOp {
    //! Failure

    /// Checks that no part has failed to upload.
    fn check_not_failed(&self) -> io::Result<()> {
        if self.failed {
            Err(io::Error::other("an earlier part failed to upload"))
        } else {
            Ok(())
        }
    }
}

impl S3WriteOp {
    //! Upload

    /// Uploads the buffer if it holds a full part.
    ///
    /// # Note
    /// - A failed upload marks the operation as failed. The part's data is gone with it.
    fn upload_full_part(&mut self) -> io::Result<()> {
        if self.buffer.len() < self.part_size {
            return Ok(());
        }
        let data: Vec<u8> = std::mem::take(&mut self.buffer);
        let result: io::Result<()> = RUNTIME.block_on(self.upload_part_async(data));
        if result.is_err() {
            self.failed = true;
        }
        result
    }

    /// Uploads the next part.
    async fn upload_part_async(&mut self, data: Vec<u8>) -> Result<(), io::Error> {
        if self.part_number > Self::MAX_PARTS {
            return Err(io::Error::other(
                "the object is too large for a multipart upload",
            ));
        }
        let upload_id: String = self.start_upload().await?;
        let body: ByteStream = ByteStream::from(Bytes::from(data));
        let output: UploadPartOutput = self
            .client
            .upload_part()
            .bucket(&self.bucket)
            .key(&self.key)
            .upload_id(upload_id)
            .part_number(self.part_number)
            .body(body)
            .send()
            .await
            .map_err(|e| io::Error::other(sdk_message(&e)))?;

        self.completed_parts.push(
            CompletedPart::builder()
                .part_number(self.part_number)
                .set_e_tag(output.e_tag().map(|s| s.to_string()))
                .build(),
        );
        self.part_number += 1;
        Ok(())
    }
}

impl S3WriteOp {
    //! Start

    /// Starts the multipart upload with the headers, unless it has started.
    async fn start_upload(&mut self) -> Result<String, io::Error> {
        if let Some(upload_id) = &self.upload_id {
            return Ok(upload_id.clone());
        }
        let headers: S3Headers = S3Headers::from(&std::mem::take(&mut self.headers));
        let request = self
            .client
            .create_multipart_upload()
            .bucket(&self.bucket)
            .key(&self.key);
        let response = with_s3_headers!(request, headers)
            .send()
            .await
            .map_err(|e| io::Error::other(sdk_message(&e)))?;

        let upload_id: String = response
            .upload_id()
            .ok_or_else(|| io::Error::other("S3 sent no upload id"))?
            .to_string();
        self.upload_id = Some(upload_id.clone());
        Ok(upload_id)
    }
}

impl S3WriteOp {
    //! Construction

    /// Creates the [S3WriteOp]. The upload starts with the first part.
    pub(in crate::system::s3) fn new(
        client: Client,
        bucket: &str,
        key: &str,
        replace: bool,
    ) -> Self {
        Self {
            client,
            bucket: bucket.to_string(),
            key: key.to_string(),
            upload_id: None,
            headers: Headers::new(),
            buffer: Vec::new(),
            part_size: Self::MIN_PART_SIZE,
            part_number: 1,
            completed_parts: Vec::new(),
            replace,
            completed: false,
            failed: false,
        }
    }
}

impl S3WriteOp {
    //! Size Hint

    /// Sets the part size so an object of the `size` fits in `MAX_PARTS` parts.
    ///
    /// # Note
    /// - It is ignored once data has been written, since every part needs the same size.
    /// - The part size stays between `MIN_PART_SIZE` and `MAX_PART_SIZE`.
    pub(crate) fn set_size_hint(&mut self, size: u64) {
        if !self.buffer.is_empty() || !self.completed_parts.is_empty() {
            return;
        }
        let part_size: u64 = size
            .div_ceil(Self::MAX_PARTS as u64)
            .clamp(Self::MIN_PART_SIZE as u64, Self::MAX_PART_SIZE);
        self.part_size = usize::try_from(part_size).unwrap_or(usize::MAX);
    }
}

impl S3WriteOp {
    //! Headers

    /// Sets the `headers` the object is created with.
    ///
    /// # Note
    /// - It is ignored once data has been written, like the size hint.
    pub(crate) fn set_headers(&mut self, headers: &Headers) {
        if self.buffer.is_empty() && self.completed_parts.is_empty() {
            self.headers = headers.clone();
        }
    }
}

impl S3WriteOp {
    //! Close

    /// Completes the upload to S3, creating the object.
    ///
    /// # Note
    /// - This must be called. Dropping the operation instead aborts the upload.
    /// - It fails with `AlreadyExists` if the file was created after the operation was opened.
    pub(crate) fn close(mut self) -> Result<(), io::Error> {
        self.check_not_failed()?;
        let result: Result<(), io::Error> = RUNTIME.block_on(self.close_async());
        if result.is_ok() {
            self.completed = true;
        }
        result
    }

    /// Uploads the remaining data and creates the object if the file does not exist.
    ///
    /// # Note
    /// - When no multipart upload has started, a single `PutObject` creates the object directly.
    async fn close_async(&mut self) -> Result<(), io::Error> {
        if self.upload_id.is_none() {
            return self.put_single_async().await;
        }
        if !self.buffer.is_empty() {
            let data: Vec<u8> = std::mem::take(&mut self.buffer);
            self.upload_part_async(data).await?;
        }

        let upload_id: String = self.start_upload().await?;
        let parts: Vec<CompletedPart> = std::mem::take(&mut self.completed_parts);
        let upload: CompletedMultipartUpload = CompletedMultipartUpload::builder()
            .set_parts(Some(parts))
            .build();
        let mut request = self
            .client
            .complete_multipart_upload()
            .bucket(&self.bucket)
            .key(&self.key)
            .upload_id(upload_id)
            .multipart_upload(upload);
        if !self.replace {
            request = request.if_none_match("*");
        }
        let result = request.send().await;
        match result {
            Ok(_output) => Ok(()),
            Err(error)
                if matches!(
                    error.code(),
                    Some("PreconditionFailed" | "ConditionalRequestConflict")
                ) =>
            {
                Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "the file already exists",
                ))
            }
            Err(error) => Err(io::Error::other(sdk_message(&error))),
        }
    }

    /// Uploads the entire `data` slice as a multipart upload, returning the new ETag.
    ///
    /// # Note
    /// - Used by one-shot writes whose payload exceeds the 5 GiB single `PutObject` limit.
    /// - Aborts the multipart upload before returning if any step fails.
    pub(in crate::system::s3) async fn write_all_async(
        mut self,
        data: &[u8],
        headers: &Headers,
        if_match: Option<&str>,
    ) -> Result<Option<String>, io::Error> {
        self.set_size_hint(data.len() as u64);
        self.set_headers(headers);
        let result: Result<Option<String>, io::Error> =
            self.write_all_parts_async(data, if_match).await;
        if result.is_ok() {
            self.completed = true;
        } else if let Some(upload_id) = self.upload_id.take() {
            let _ignored = self
                .client
                .abort_multipart_upload()
                .bucket(&self.bucket)
                .key(&self.key)
                .upload_id(&upload_id)
                .send()
                .await;
        }
        result
    }

    /// Uploads each chunk of `data` and completes the multipart upload.
    async fn write_all_parts_async(
        &mut self,
        data: &[u8],
        if_match: Option<&str>,
    ) -> Result<Option<String>, io::Error> {
        for chunk in data.chunks(self.part_size) {
            self.upload_part_async(chunk.to_vec()).await?;
        }
        let upload_id: String = self.start_upload().await?;
        let parts: Vec<CompletedPart> = std::mem::take(&mut self.completed_parts);
        let upload: CompletedMultipartUpload = CompletedMultipartUpload::builder()
            .set_parts(Some(parts))
            .build();
        let mut request = self
            .client
            .complete_multipart_upload()
            .bucket(&self.bucket)
            .key(&self.key)
            .upload_id(upload_id)
            .multipart_upload(upload);
        if let Some(version) = if_match {
            request = request.if_match(version);
        } else if !self.replace {
            request = request.if_none_match("*");
        }
        match request.send().await {
            Ok(output) => Ok(output.e_tag().map(String::from)),
            Err(error)
                if matches!(
                    error.code(),
                    Some("PreconditionFailed" | "ConditionalRequestConflict")
                ) =>
            {
                Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "the file already exists",
                ))
            }
            Err(error) if error.code() == Some("NoSuchKey") => Err(io::Error::new(
                io::ErrorKind::NotFound,
                "the file is missing",
            )),
            Err(error) => Err(io::Error::other(sdk_message(&error))),
        }
    }

    /// Creates a small object in a single `PutObject` request if the file does not exist.
    async fn put_single_async(&mut self) -> Result<(), io::Error> {
        let data: Vec<u8> = std::mem::take(&mut self.buffer);
        let headers: S3Headers = S3Headers::from(&std::mem::take(&mut self.headers));
        let mut request = self
            .client
            .put_object()
            .bucket(&self.bucket)
            .key(&self.key)
            .body(ByteStream::from(Bytes::from(data)));
        if !self.replace {
            request = request.if_none_match("*");
        }
        match with_s3_headers!(request, headers).send().await {
            Ok(_output) => Ok(()),
            Err(error)
                if matches!(
                    error.code(),
                    Some("PreconditionFailed" | "ConditionalRequestConflict")
                ) =>
            {
                Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "the file already exists",
                ))
            }
            Err(error) => Err(io::Error::other(sdk_message(&error))),
        }
    }
}

impl io::Write for S3WriteOp {
    /// Buffers as much of the `buf` as fits in the current part.
    ///
    /// # Note
    /// - A full part is uploaded before taking more data. An upload error takes none of the `buf`.
    /// - Each call takes at most one part. Use `write_all` to write everything.
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.check_not_failed()?;
        if buf.is_empty() {
            return Ok(0);
        }
        self.upload_full_part()?;
        let len: usize = buf.len().min(self.part_size - self.buffer.len());
        self.buffer.extend_from_slice(&buf[..len]);
        Ok(len)
    }

    /// Uploads the buffer if it holds a full part.
    ///
    /// # Note
    /// - This is not a durability point. A partial last part can only be sent by `close`.
    fn flush(&mut self) -> io::Result<()> {
        self.check_not_failed()?;
        self.upload_full_part()
    }
}

impl Drop for S3WriteOp {
    /// Aborts the multipart upload unless it was completed by `close`.
    ///
    /// # Note
    /// - The abort blocks until S3 answers.
    /// - Inside an async runtime or while panicking it runs in the background instead.
    /// - A background abort may not finish before the process exits.
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        let Some(upload_id) = self.upload_id.take() else {
            return;
        };
        let client: Client = self.client.clone();
        let bucket: String = std::mem::take(&mut self.bucket);
        let key: String = std::mem::take(&mut self.key);
        let abort = async move {
            let _result = client
                .abort_multipart_upload()
                .bucket(&bucket)
                .key(&key)
                .upload_id(&upload_id)
                .send()
                .await;
        };
        let in_runtime: bool = tokio::runtime::Handle::try_current().is_ok();
        if in_runtime || std::thread::panicking() {
            RUNTIME.spawn(abort);
        } else {
            RUNTIME.block_on(abort);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::S3WriteOp;
    use crate::Headers;
    use aws_config::BehaviorVersion;
    use aws_sdk_s3::{Client, Config};
    use std::io::Write;

    /// Creates an operation that never sends a request.
    ///
    /// # Note
    /// - It is marked completed so dropping it does not abort an upload.
    fn offline_op() -> S3WriteOp {
        S3WriteOp {
            client: Client::from_conf(
                Config::builder()
                    .behavior_version(BehaviorVersion::latest())
                    .build(),
            ),
            bucket: String::default(),
            key: String::default(),
            upload_id: None,
            headers: Headers::default(),
            buffer: Vec::default(),
            part_size: S3WriteOp::MIN_PART_SIZE,
            part_number: 1,
            completed_parts: Vec::default(),
            replace: false,
            completed: true,
            failed: false,
        }
    }

    #[test]
    fn write_takes_at_most_one_part() {
        let mut op: S3WriteOp = offline_op();
        let data: Vec<u8> = vec![0u8; S3WriteOp::MIN_PART_SIZE + 10];

        assert_eq!(op.write(&data[..10]).unwrap(), 10);
        assert_eq!(op.write(&data).unwrap(), S3WriteOp::MIN_PART_SIZE - 10);
        assert_eq!(op.buffer.len(), S3WriteOp::MIN_PART_SIZE);
        assert_eq!(op.write(&[]).unwrap(), 0);
    }

    #[test]
    fn size_hint_sets_the_part_size() {
        const MIB: u64 = 1024 * 1024;
        let test_cases: [(u64, u64); 5] = [
            (0, 5 * MIB),
            (10_000 * 5 * MIB, 5 * MIB),
            (10_000 * 5 * MIB + 1, 5 * MIB + 1),
            (10_000 * 64 * MIB, 64 * MIB),
            (u64::MAX, (5 * 1024 * MIB).min(usize::MAX as u64)),
        ];
        for (size, expected) in test_cases {
            let mut op: S3WriteOp = offline_op();
            op.set_size_hint(size);
            assert_eq!(op.part_size as u64, expected, "{size}");
        }
    }

    #[test]
    fn size_hint_is_ignored_after_a_write() {
        let mut op: S3WriteOp = offline_op();
        op.write_all(b"data").unwrap();
        op.set_size_hint(u64::MAX);
        assert_eq!(op.part_size, S3WriteOp::MIN_PART_SIZE);
    }

    #[test]
    fn write_takes_at_most_one_hinted_part() {
        let mut op: S3WriteOp = offline_op();
        op.set_size_hint(10_000 * 6 * 1024 * 1024);
        let data: Vec<u8> = vec![0u8; 7 * 1024 * 1024];

        assert_eq!(op.write(&data).unwrap(), 6 * 1024 * 1024);
        assert_eq!(op.buffer.len(), op.part_size);
    }

    #[test]
    fn headers_are_ignored_after_a_write() {
        let headers: Headers = Headers::new().with_header("Content-Type", "text/plain");
        let mut op: S3WriteOp = offline_op();
        op.set_headers(&headers);
        assert_eq!(op.headers, headers);

        let mut op: S3WriteOp = offline_op();
        op.write_all(b"data").unwrap();
        op.set_headers(&headers);
        assert!(op.headers.is_empty());
    }

    #[test]
    fn failed_op_rejects_everything() {
        let mut op: S3WriteOp = offline_op();
        op.failed = true;

        assert!(op.write(b"data").is_err());
        assert!(op.flush().is_err());
        assert!(op.buffer.is_empty());
    }

    #[test]
    fn too_many_parts_fails() {
        let mut op: S3WriteOp = offline_op();
        op.part_number = S3WriteOp::MAX_PARTS + 1;
        op.buffer = vec![0u8; S3WriteOp::MIN_PART_SIZE];

        assert!(op.write(b"data").is_err());
        assert!(op.failed);
    }
}
