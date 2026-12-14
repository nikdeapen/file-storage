use crate::system::s3::s3_path::RUNTIME;
use crate::system::s3::{s3_headers_of, sdk_message, with_s3_headers, S3Headers};
use crate::system::{S3Path, S3Service};
use crate::Error;
use crate::Operation::Copy;
use crate::Reason::FileNotFound;
use aws_sdk_s3::config::http::HttpResponse;
use aws_sdk_s3::error::{ProvideErrorMetadata, SdkError};
use aws_sdk_s3::operation::copy_object::builders::CopyObjectFluentBuilder;
use aws_sdk_s3::operation::copy_object::{CopyObjectError, CopyObjectOutput};
use aws_sdk_s3::types::{CompletedMultipartUpload, CompletedPart};
use aws_sdk_s3::Client;
use std::fmt::Write;

impl<'a> S3Path<'a> {
    //! Copy Constants

    /// The header that makes a copy fail if its target exists, on Cloudflare R2.
    ///
    /// # Note
    /// - R2 does not document `If-None-Match` for copies. This is its own header for it.
    /// - It is in beta on R2.
    #[cfg(feature = "r2")]
    const R2_COPY_IF_NOT_EXISTS: &'static str = "cf-copy-destination-if-none-match";

    /// The start of the message AWS S3 refuses a copy too large for one request with.
    #[cfg(feature = "s3")]
    const AWS_COPY_TOO_LARGE: &'static str = "The specified copy source is larger than the maximum";

    /// The default part size for multipart server-side copies.
    const DEFAULT_COPY_PART_SIZE: u64 = 64 * 1024 * 1024;

    /// The maximum part size for multipart server-side copies.
    const MAX_COPY_PART_SIZE: u64 = 5 * 1024 * 1024 * 1024;

    /// The most parts a multipart copy can hold.
    const MAX_COPY_PARTS: u64 = 10_000;
}

/// The outcome of a single-request server-side copy attempt.
#[derive(Debug, PartialEq, Eq)]
enum CopyOutcome {
    Done,
    AlreadyExists,
    TooLarge,
}

/// The outcome of an S3 server-side copy attempt.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum S3CopyResult {
    /// The object was copied on the server.
    Copied,

    /// The target already existed and overwrite was not requested.
    AlreadyExists,

    /// The service cannot copy directly, so the data must stream through this process.
    Stream,
}

impl<'a> S3Path<'a> {
    //! Copy To

    /// See `FilePath::copy_to_if_not_exists` and `FilePath::copy_to_overwrite`.
    ///
    /// # Note
    /// - Returns `Stream` if the service cannot do the copy, so the data must stream through here.
    /// - Within one R2 account and jurisdiction, or across AWS S3 regions, the data stays on S3.
    /// - Within one MinIO endpoint, overwriting copies stay on MinIO. Create-only copies stream.
    /// - Objects over 5 GiB fall back to a multipart server-side copy (`UploadPartCopy`).
    pub(crate) fn copy_to(self, target: S3Path, replace: bool) -> Result<S3CopyResult, Error> {
        if !self.can_server_copy(target, replace) {
            return Ok(S3CopyResult::Stream);
        }
        RUNTIME.block_on(self.copy_to_async(target, replace))
    }

    /// Checks if the server can copy `self` to `target` without streaming through this process.
    fn can_server_copy(self, target: S3Path, replace: bool) -> bool {
        #[allow(unreachable_patterns)]
        match (self.service, target.service) {
            #[cfg(feature = "r2")]
            (S3Service::R2 { .. }, S3Service::R2 { .. }) => self.service == target.service,
            #[cfg(feature = "s3")]
            (S3Service::Aws { .. }, S3Service::Aws { .. }) => {
                self.service == target.service
                    || self.service.credentials() == target.service.credentials()
            }
            // MinIO `CopyObject` has historically ignored destination `If-None-Match: *`.
            // Only overwriting copies use server-side `CopyObject` so create-only copies stay atomic.
            #[cfg(feature = "minio")]
            (S3Service::Minio { .. }, S3Service::Minio { .. }) => {
                replace && self.service == target.service
            }
            _ => {
                let _ = replace;
                false
            }
        }
    }

    /// See `FilePath::copy_to_if_not_exists` and `FilePath::copy_to_overwrite`.
    ///
    /// # Note
    /// - The headers are copied, since the copy keeps the metadata by default.
    /// - Cross-region AWS S3 copies send the request to the destination region's client.
    /// - A copy onto the same key checks `head_object` first so AWS S3 does not reject it as `InvalidRequest`.
    async fn copy_to_async(self, target: S3Path<'_>, replace: bool) -> Result<S3CopyResult, Error> {
        if self.service == target.service && self.bucket == target.bucket && self.key == target.key
        {
            if !self.has_file(Copy).await? {
                return Err(Error::new(self.path.clone(), Copy, FileNotFound));
            }
            return Ok(if replace {
                S3CopyResult::Copied
            } else {
                S3CopyResult::AlreadyExists
            });
        }
        let request: CopyObjectFluentBuilder = target
            .client()
            .await
            .copy_object()
            .copy_source(self.copy_source())
            .bucket(target.bucket)
            .key(target.key);
        match self.send_copy(target, request, replace).await? {
            CopyOutcome::Done => Ok(S3CopyResult::Copied),
            CopyOutcome::AlreadyExists => Ok(S3CopyResult::AlreadyExists),
            CopyOutcome::TooLarge => self.copy_multipart_async(target, replace).await,
        }
    }

    /// Sends the copy `request` to the `target`, failing on an existing target unless `replace` is true.
    async fn send_copy(
        self,
        target: S3Path<'_>,
        request: CopyObjectFluentBuilder,
        replace: bool,
    ) -> Result<CopyOutcome, Error> {
        let result: Result<CopyObjectOutput, SdkError<CopyObjectError, HttpResponse>> = if replace {
            request.send().await
        } else {
            match target.service {
                #[cfg(feature = "r2")]
                S3Service::R2 { .. } => {
                    let request = request.customize().mutate_request(|request| {
                        request
                            .headers_mut()
                            .insert(Self::R2_COPY_IF_NOT_EXISTS, "*");
                    });
                    request.send().await
                }
                #[cfg(feature = "s3")]
                S3Service::Aws { .. } => request.if_none_match("*").send().await,
                #[cfg(feature = "minio")]
                S3Service::Minio { .. } => request.if_none_match("*").send().await,
            }
        };
        result
            .map(|_output| CopyOutcome::Done)
            .or_else(|error| self.copy_error(target, error, replace))
    }

    /// Copies a large object on the server using `UploadPartCopy` parts.
    async fn copy_multipart_async(
        self,
        target: S3Path<'_>,
        replace: bool,
    ) -> Result<S3CopyResult, Error> {
        if !replace && target.has_file(Copy).await? {
            return Ok(S3CopyResult::AlreadyExists);
        }
        let Some(head) = self.head_object(Copy).await? else {
            return Err(Error::new(self.path.clone(), Copy, FileNotFound));
        };
        let Some(size) = head.content_length().and_then(|n| u64::try_from(n).ok()) else {
            return Ok(S3CopyResult::Stream);
        };
        let Some(ranges) = Self::copy_part_ranges(size) else {
            return Ok(S3CopyResult::Stream);
        };

        let client: Client = target.client().await;
        let headers: S3Headers = s3_headers_of!(head);
        let create = client
            .create_multipart_upload()
            .bucket(target.bucket)
            .key(target.key);
        let upload_id: String = with_s3_headers!(create, headers)
            .send()
            .await
            .map_err(|error| target.sdk_error(Copy, error))?
            .upload_id()
            .ok_or_else(|| Error::from_message(target.path.clone(), Copy, "S3 sent no upload id"))?
            .to_string();

        let result: Result<S3CopyResult, Error> = self
            .upload_copy_parts(&client, target, &upload_id, &ranges, replace)
            .await;
        if !matches!(result, Ok(S3CopyResult::Copied)) {
            let _ignored = client
                .abort_multipart_upload()
                .bucket(target.bucket)
                .key(target.key)
                .upload_id(&upload_id)
                .send()
                .await;
        }
        result
    }

    /// Copies every byte range part and completes the multipart upload.
    async fn upload_copy_parts(
        self,
        client: &Client,
        target: S3Path<'_>,
        upload_id: &str,
        ranges: &[(i32, u64, u64)],
        replace: bool,
    ) -> Result<S3CopyResult, Error> {
        let copy_source: String = self.copy_source();
        let mut completed_parts: Vec<CompletedPart> = Vec::with_capacity(ranges.len());
        for &(part_number, start, end) in ranges {
            let range: String = format!("bytes={start}-{end}");
            let output = client
                .upload_part_copy()
                .bucket(target.bucket)
                .key(target.key)
                .upload_id(upload_id)
                .part_number(part_number)
                .copy_source(&copy_source)
                .copy_source_range(range)
                .send()
                .await
                .map_err(|error| self.multipart_copy_error(target, error))?;
            let e_tag: Option<String> = output
                .copy_part_result()
                .and_then(|part| part.e_tag())
                .map(String::from);
            completed_parts.push(
                CompletedPart::builder()
                    .part_number(part_number)
                    .set_e_tag(e_tag)
                    .build(),
            );
        }

        let upload: CompletedMultipartUpload = CompletedMultipartUpload::builder()
            .set_parts(Some(completed_parts))
            .build();
        let mut complete = client
            .complete_multipart_upload()
            .bucket(target.bucket)
            .key(target.key)
            .upload_id(upload_id)
            .multipart_upload(upload);
        if !replace {
            complete = complete.if_none_match("*");
        }
        match complete.send().await {
            Ok(_output) => Ok(S3CopyResult::Copied),
            Err(error)
                if !replace
                    && matches!(
                        error.code(),
                        Some("PreconditionFailed" | "ConditionalRequestConflict")
                    ) =>
            {
                Ok(S3CopyResult::AlreadyExists)
            }
            Err(error) => Err(Error::from_message(
                target.path.clone(),
                Copy,
                sdk_message(&error),
            )),
        }
    }

    /// Maps an `UploadPartCopy` SDK error to a storage [Error].
    fn multipart_copy_error<E>(self, target: S3Path<'_>, error: E) -> Error
    where
        E: ProvideErrorMetadata + std::error::Error,
    {
        match error.code() {
            Some("NoSuchKey") => Error::new(self.path.clone(), Copy, FileNotFound),
            _ => target.sdk_error(Copy, error),
        }
    }

    /// Plans inclusive `(part_number, start, end)` byte ranges for a multipart copy of `size` bytes.
    fn copy_part_ranges(size: u64) -> Option<Vec<(i32, u64, u64)>> {
        if size == 0 {
            return None;
        }
        let part_size: u64 = size
            .div_ceil(Self::MAX_COPY_PARTS)
            .max(Self::DEFAULT_COPY_PART_SIZE);
        if part_size > Self::MAX_COPY_PART_SIZE {
            return None;
        }
        let count: usize = usize::try_from(size.div_ceil(part_size)).ok()?;
        let mut ranges: Vec<(i32, u64, u64)> = Vec::with_capacity(count);
        let mut offset: u64 = 0;
        let mut part_number: i32 = 1;
        while offset < size {
            let end: u64 = offset
                .saturating_add(part_size)
                .saturating_sub(1)
                .min(size - 1);
            ranges.push((part_number, offset, end));
            offset = end + 1;
            part_number += 1;
        }
        Some(ranges)
    }

    /// Gets the result of a copy to the `target` that failed with the `error`.
    ///
    /// # Note
    /// - It is `TooLarge` if the file is too large to copy in one request.
    /// - R2 says so with `EntityTooLarge`. AWS S3 says so in the message of an `InvalidRequest`.
    fn copy_error<E>(self, _target: S3Path, error: E, replace: bool) -> Result<CopyOutcome, Error>
    where
        E: ProvideErrorMetadata + std::error::Error,
    {
        match error.code() {
            Some("PreconditionFailed" | "ConditionalRequestConflict") if !replace => {
                Ok(CopyOutcome::AlreadyExists)
            }
            Some("NoSuchKey") => Err(Error::new(self.path.clone(), Copy, FileNotFound)),
            Some("EntityTooLarge") => Ok(CopyOutcome::TooLarge),
            #[cfg(feature = "s3")]
            Some("InvalidRequest")
                if error
                    .message()
                    .is_some_and(|message| message.starts_with(Self::AWS_COPY_TOO_LARGE)) =>
            {
                Ok(CopyOutcome::TooLarge)
            }
            _ => Err(self.sdk_error(Copy, error)),
        }
    }

    /// Gets the file as a copy source, as `{bucket}/{key}` with the key URL-encoded.
    ///
    /// # Note
    /// - Only the unreserved characters and `/` are kept as they are.
    fn copy_source(self) -> String {
        let mut source: String = format!("{}/", self.bucket);
        for b in self.key.bytes() {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
                source.push(b as char);
            } else {
                let _ = write!(source, "%{:02X}", b);
            }
        }
        source
    }
}

#[cfg(test)]
mod tests {
    use super::CopyOutcome;
    #[cfg(feature = "s3")]
    use crate::system::S3Service;
    use crate::{Error, Operation, Reason, S3Path, StoragePath};
    use aws_sdk_s3::error::{ErrorMetadata, ProvideErrorMetadata};
    use std::fmt::{Display, Formatter};

    #[derive(Debug)]
    struct FakeError(ErrorMetadata);

    impl Display for FakeError {
        fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
            f.write_str("service error")
        }
    }

    impl std::error::Error for FakeError {}

    impl ProvideErrorMetadata for FakeError {
        fn meta(&self) -> &ErrorMetadata {
            &self.0
        }
    }

    fn s3_url(key: &str) -> String {
        #[cfg(feature = "r2")]
        {
            format!("https://account.r2.cloudflarestorage.com/bucket/{key}")
        }
        #[cfg(all(not(feature = "r2"), feature = "s3"))]
        {
            format!("https://bucket.s3.us-east-1.amazonaws.com/{key}")
        }
        #[cfg(all(not(feature = "r2"), not(feature = "s3"), feature = "minio"))]
        {
            crate::minio::register_endpoint("http://minio-copy-test.local:9000");
            format!("http://minio-copy-test.local:9000/bucket/{key}")
        }
    }

    fn fake_error(code: &str, message: Option<&str>) -> FakeError {
        let mut builder = ErrorMetadata::builder().code(code);
        if let Some(message) = message {
            builder = builder.message(message);
        }
        FakeError(builder.build())
    }

    #[test]
    fn copy_source() {
        let test_cases: [(&str, &str); 4] = [
            ("folder/file.txt", "bucket/folder/file.txt"),
            ("a b+c%d?.txt", "bucket/a%20b%2Bc%25d%3F.txt"),
            ("hash#frag.txt", "bucket/hash%23frag.txt"),
            ("é~_-.txt", "bucket/%C3%A9~_-.txt"),
        ];
        for (key, expected) in test_cases {
            let path: StoragePath = StoragePath::parse(s3_url(key)).unwrap();
            let path: S3Path = S3Path::new(&path).unwrap();
            assert_eq!(path.copy_source(), expected, "{key}");
        }
    }

    #[test]
    fn copy_error() {
        let src_path: StoragePath = StoragePath::parse(s3_url("src.txt")).unwrap();
        let dst_path: StoragePath = StoragePath::parse(s3_url("dst.txt")).unwrap();
        let src: S3Path = S3Path::new(&src_path).unwrap();
        let dst: S3Path = S3Path::new(&dst_path).unwrap();

        for code in ["PreconditionFailed", "ConditionalRequestConflict"] {
            assert_eq!(
                src.copy_error(dst, fake_error(code, None), false).unwrap(),
                CopyOutcome::AlreadyExists
            );
        }

        let error: Error = src
            .copy_error(dst, fake_error("NoSuchKey", None), false)
            .unwrap_err();
        assert_eq!(error.path(), &src_path);
        assert_eq!(error.operation(), Operation::Copy);
        assert_eq!(error.reason(), Reason::FileNotFound);

        assert_eq!(
            src.copy_error(dst, fake_error("EntityTooLarge", None), false)
                .unwrap(),
            CopyOutcome::TooLarge
        );

        #[cfg(feature = "s3")]
        assert_eq!(
            src.copy_error(
                dst,
                fake_error(
                    "InvalidRequest",
                    Some("The specified copy source is larger than the maximum allowable size"),
                ),
                true,
            )
            .unwrap(),
            CopyOutcome::TooLarge
        );

        let error: Error = src
            .copy_error(dst, fake_error("AccessDenied", Some("denied")), false)
            .unwrap_err();
        assert_eq!(error.path(), &src_path);
        assert_eq!(error.operation(), Operation::Copy);
        assert_eq!(error.reason(), Reason::Other);
    }

    #[test]
    fn copy_part_ranges() {
        const MIB: u64 = 1024 * 1024;
        const GIB: u64 = 1024 * MIB;

        assert!(S3Path::copy_part_ranges(0).is_none());

        let small: Vec<(i32, u64, u64)> = S3Path::copy_part_ranges(100 * MIB).unwrap();
        assert_eq!(small, [(1, 0, 64 * MIB - 1), (2, 64 * MIB, 100 * MIB - 1)]);

        // 5 GiB + 1 byte spans 81 parts of 64 MiB + 1 byte.
        let over_five_gib: Vec<(i32, u64, u64)> = S3Path::copy_part_ranges(5 * GIB + 1).unwrap();
        assert_eq!(over_five_gib.len(), 81);
        assert_eq!(over_five_gib[0], (1, 0, 64 * MIB - 1));
        assert_eq!(over_five_gib[80], (81, 5 * GIB, 5 * GIB));

        // 5 TiB fits within 10,000 parts by raising the part size.
        let five_tib: Vec<(i32, u64, u64)> = S3Path::copy_part_ranges(5 * 1024 * GIB).unwrap();
        assert!(five_tib.len() <= 10_000);
        assert_eq!(five_tib.last().unwrap().2, 5 * 1024 * GIB - 1);

        // Beyond 10,000 * 5 GiB cannot fit.
        assert!(S3Path::copy_part_ranges(50_000 * GIB + 1).is_none());
    }

    #[cfg(feature = "s3")]
    #[test]
    fn aws_cross_region_can_server_copy() {
        let east_path: StoragePath =
            StoragePath::parse("https://src-bucket.s3.ap-south-1.amazonaws.com/a.txt").unwrap();
        let west_path: StoragePath =
            StoragePath::parse("https://dst-bucket.s3.ap-northeast-1.amazonaws.com/b.txt").unwrap();
        let east: S3Path = S3Path::new(&east_path).unwrap();
        let west: S3Path = S3Path::new(&west_path).unwrap();
        assert!(east.can_server_copy(west, false));
        assert!(east.can_server_copy(west, true));

        S3Service::set_aws_credentials("ap-south-1", "key-a", "secret-a", None);
        assert!(!east.can_server_copy(west, false));

        S3Service::set_aws_credentials("ap-northeast-1", "key-a", "secret-a", None);
        assert!(east.can_server_copy(west, false));

        S3Service::clear_aws_credentials("ap-south-1");
        S3Service::clear_aws_credentials("ap-northeast-1");
        assert!(east.can_server_copy(west, false));
    }

    #[cfg(feature = "r2")]
    #[test]
    fn r2_different_account_cannot_server_copy() {
        let a_path: StoragePath =
            StoragePath::parse("https://accounta.r2.cloudflarestorage.com/bucket/a.txt").unwrap();
        let b_path: StoragePath =
            StoragePath::parse("https://accountb.r2.cloudflarestorage.com/bucket/b.txt").unwrap();
        let a: S3Path = S3Path::new(&a_path).unwrap();
        let b: S3Path = S3Path::new(&b_path).unwrap();
        assert!(!a.can_server_copy(b, false));
        assert!(!a.can_server_copy(b, true));
    }

    #[cfg(feature = "minio")]
    #[test]
    fn minio_server_copy_only_when_overwriting_same_endpoint() {
        crate::minio::register_endpoint("http://minio-copy-a.local:9000");
        crate::minio::register_endpoint("http://minio-copy-b.local:9000");
        let a1_path: StoragePath =
            StoragePath::parse("http://minio-copy-a.local:9000/bucket/a.txt").unwrap();
        let a2_path: StoragePath =
            StoragePath::parse("http://minio-copy-a.local:9000/bucket/b.txt").unwrap();
        let b_path: StoragePath =
            StoragePath::parse("http://minio-copy-b.local:9000/bucket/b.txt").unwrap();
        let a1: S3Path = S3Path::new(&a1_path).unwrap();
        let a2: S3Path = S3Path::new(&a2_path).unwrap();
        let b: S3Path = S3Path::new(&b_path).unwrap();

        assert!(!a1.can_server_copy(a2, false));
        assert!(a1.can_server_copy(a2, true));
        assert!(!a1.can_server_copy(b, true));

        crate::minio::unregister_endpoint("http://minio-copy-a.local:9000");
        crate::minio::unregister_endpoint("http://minio-copy-b.local:9000");
    }
}
