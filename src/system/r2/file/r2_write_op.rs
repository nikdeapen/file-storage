use crate::system::r2::r2_path::RUNTIME;
use crate::system::r2::{sdk_message, R2Headers};
use crate::system::R2Path;
use crate::Headers;
use aws_sdk_s3::error::ProvideErrorMetadata;
use aws_sdk_s3::operation::upload_part::UploadPartOutput;
use aws_sdk_s3::primitives::ByteStream;
use aws_sdk_s3::types::{CompletedMultipartUpload, CompletedPart};
use bytes::Bytes;
use std::io;

/// An R2 write operation.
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
pub(crate) struct R2WriteOp {
    endpoint: String,
    bucket: String,
    key: String,
    upload_id: Option<String>,
    headers: Headers,

    /// The next part. It never holds more than `part_size` bytes.
    buffer: Vec<u8>,

    part_size: usize,
    part_number: i32,
    completed_parts: Vec<CompletedPart>,
    completed: bool,
    failed: bool,
}

impl R2WriteOp {
    //! Constants

    /// The minimum part size for multipart uploads.
    const MIN_PART_SIZE: usize = 5 * 1024 * 1024;

    /// The maximum part size for multipart uploads.
    const MAX_PART_SIZE: u64 = 5 * 1024 * 1024 * 1024;

    /// The most parts a multipart upload can hold.
    const MAX_PARTS: i32 = 10_000;
}

impl R2WriteOp {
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

impl R2WriteOp {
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
        let output: UploadPartOutput = R2Path::get_client(&self.endpoint)
            .await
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

impl R2WriteOp {
    //! Start

    /// Starts the multipart upload with the headers, unless it has started.
    async fn start_upload(&mut self) -> Result<String, io::Error> {
        if let Some(upload_id) = &self.upload_id {
            return Ok(upload_id.clone());
        }
        let headers: R2Headers = R2Headers::from(&std::mem::take(&mut self.headers));
        let response = R2Path::get_client(&self.endpoint)
            .await
            .create_multipart_upload()
            .bucket(&self.bucket)
            .key(&self.key)
            .set_content_type(headers.content_type)
            .set_cache_control(headers.cache_control)
            .set_content_encoding(headers.content_encoding)
            .set_content_disposition(headers.content_disposition)
            .set_content_language(headers.content_language)
            .set_metadata(headers.metadata)
            .send()
            .await
            .map_err(|e| io::Error::other(sdk_message(&e)))?;

        let upload_id: String = response
            .upload_id()
            .ok_or_else(|| io::Error::other("R2 sent no upload id"))?
            .to_string();
        self.upload_id = Some(upload_id.clone());
        Ok(upload_id)
    }
}

impl R2WriteOp {
    //! Construction

    /// Creates the [R2WriteOp]. The upload starts with the first part.
    pub(in crate::system::r2) fn new(endpoint: &str, bucket: &str, key: &str) -> Self {
        Self {
            endpoint: endpoint.to_string(),
            bucket: bucket.to_string(),
            key: key.to_string(),
            upload_id: None,
            headers: Headers::new(),
            buffer: Vec::new(),
            part_size: Self::MIN_PART_SIZE,
            part_number: 1,
            completed_parts: Vec::new(),
            completed: false,
            failed: false,
        }
    }
}

impl R2WriteOp {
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

impl R2WriteOp {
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

impl R2WriteOp {
    //! Close

    /// Completes the multipart upload to R2, creating the object.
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

    /// Uploads the last part and completes the upload if the file does not exist.
    async fn close_async(&mut self) -> Result<(), io::Error> {
        // An empty file still needs one part.
        if !self.buffer.is_empty() || self.completed_parts.is_empty() {
            let data: Vec<u8> = std::mem::take(&mut self.buffer);
            self.upload_part_async(data).await?;
        }

        let upload_id: String = self.start_upload().await?;
        let parts: Vec<CompletedPart> = std::mem::take(&mut self.completed_parts);
        let upload: CompletedMultipartUpload = CompletedMultipartUpload::builder()
            .set_parts(Some(parts))
            .build();
        let result = R2Path::get_client(&self.endpoint)
            .await
            .complete_multipart_upload()
            .bucket(&self.bucket)
            .key(&self.key)
            .upload_id(upload_id)
            .multipart_upload(upload)
            .if_none_match("*")
            .send()
            .await;
        match result {
            Ok(_output) => Ok(()),
            Err(error) if error.code() == Some("PreconditionFailed") => Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "the file already exists",
            )),
            Err(error) => Err(io::Error::other(sdk_message(&error))),
        }
    }
}

impl io::Write for R2WriteOp {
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

impl Drop for R2WriteOp {
    /// Aborts the multipart upload unless it was completed by `close`.
    ///
    /// # Note
    /// - The abort blocks until R2 answers.
    /// - Inside an async runtime or while panicking it runs in the background instead.
    /// - A background abort may not finish before the process exits.
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        let Some(upload_id) = self.upload_id.take() else {
            return;
        };
        let endpoint: String = std::mem::take(&mut self.endpoint);
        let bucket: String = std::mem::take(&mut self.bucket);
        let key: String = std::mem::take(&mut self.key);
        let abort = async move {
            let _result = R2Path::get_client(&endpoint)
                .await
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
    use super::R2WriteOp;
    use crate::Headers;
    use std::io::Write;

    /// Creates an operation that never reaches R2.
    ///
    /// # Note
    /// - It is marked completed so dropping it does not abort an upload.
    fn offline_op() -> R2WriteOp {
        R2WriteOp {
            endpoint: String::default(),
            bucket: String::default(),
            key: String::default(),
            upload_id: None,
            headers: Headers::default(),
            buffer: Vec::default(),
            part_size: R2WriteOp::MIN_PART_SIZE,
            part_number: 1,
            completed_parts: Vec::default(),
            completed: true,
            failed: false,
        }
    }

    #[test]
    fn write_takes_at_most_one_part() {
        let mut op: R2WriteOp = offline_op();
        let data: Vec<u8> = vec![0u8; R2WriteOp::MIN_PART_SIZE + 10];

        assert_eq!(op.write(&data[..10]).unwrap(), 10);
        assert_eq!(op.write(&data).unwrap(), R2WriteOp::MIN_PART_SIZE - 10);
        assert_eq!(op.buffer.len(), R2WriteOp::MIN_PART_SIZE);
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
            (u64::MAX, 5 * 1024 * MIB),
        ];
        for (size, expected) in test_cases {
            let mut op: R2WriteOp = offline_op();
            op.set_size_hint(size);
            assert_eq!(op.part_size as u64, expected, "{size}");
        }
    }

    #[test]
    fn size_hint_is_ignored_after_a_write() {
        let mut op: R2WriteOp = offline_op();
        op.write_all(b"data").unwrap();
        op.set_size_hint(u64::MAX);
        assert_eq!(op.part_size, R2WriteOp::MIN_PART_SIZE);
    }

    #[test]
    fn write_takes_at_most_one_hinted_part() {
        let mut op: R2WriteOp = offline_op();
        op.set_size_hint(10_000 * 6 * 1024 * 1024);
        let data: Vec<u8> = vec![0u8; 7 * 1024 * 1024];

        assert_eq!(op.write(&data).unwrap(), 6 * 1024 * 1024);
        assert_eq!(op.buffer.len(), op.part_size);
    }

    #[test]
    fn headers_are_ignored_after_a_write() {
        let headers: Headers = Headers::new().with_header("Content-Type", "text/plain");
        let mut op: R2WriteOp = offline_op();
        op.set_headers(&headers);
        assert_eq!(op.headers, headers);

        let mut op: R2WriteOp = offline_op();
        op.write_all(b"data").unwrap();
        op.set_headers(&headers);
        assert!(op.headers.is_empty());
    }

    #[test]
    fn failed_op_rejects_everything() {
        let mut op: R2WriteOp = offline_op();
        op.failed = true;

        assert!(op.write(b"data").is_err());
        assert!(op.flush().is_err());
        assert!(op.buffer.is_empty());
    }

    #[test]
    fn too_many_parts_fails() {
        let mut op: R2WriteOp = offline_op();
        op.part_number = R2WriteOp::MAX_PARTS + 1;
        op.buffer = vec![0u8; R2WriteOp::MIN_PART_SIZE];

        assert!(op.write(b"data").is_err());
        assert!(op.failed);
    }
}
