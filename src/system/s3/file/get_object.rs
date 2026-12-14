use crate::system::s3::{s3_headers_of, S3Headers};
use crate::system::S3Path;
use crate::Operation::Read;
use crate::{Error, FileVersion};
use aws_sdk_s3::error::{ProvideErrorMetadata, SdkError};
use aws_sdk_s3::operation::get_object::{GetObjectError, GetObjectOutput};
use aws_sdk_s3::operation::head_object::HeadObjectOutput;

/// A condition on the version of an object.
#[derive(Copy, Clone, Debug)]
pub(in crate::system::s3) enum Condition<'v> {
    /// There is no condition.
    None,

    /// The object must still be at the version.
    Unchanged(&'v FileVersion),

    /// The object must be at another version.
    Changed(&'v FileVersion),
}

/// The answer to a GET.
pub(in crate::system::s3) enum Got {
    /// The object, or the part of it in the range.
    Object(Box<GetObjectOutput>),

    /// The object does not exist.
    Missing,

    /// The object exists, but its version does not meet the condition.
    NotMet,
}

/// The classification of a GET error before any fallback HEAD check.
enum ErrorKind {
    Missing,
    NotMet,
    InvalidRange,
}

impl Got {
    //! Object

    /// Gets the object.
    ///
    /// # Note
    /// - It is `None` if the object is missing or its version does not meet the condition.
    pub(in crate::system::s3) fn object(self) -> Option<GetObjectOutput> {
        match self {
            Self::Object(object) => Some(*object),
            Self::Missing | Self::NotMet => None,
        }
    }
}

impl<'a> S3Path<'a> {
    //! Get Object

    /// Gets the object, or the `range` of it given as a `Range` header, if the `condition` is met.
    ///
    /// # Note
    /// - On `InvalidRange`, a `Condition::Unchanged` check or a range starting at byte 0 falls back
    ///   to `HEAD` so version checks and 0-byte file metadata stay accurate.
    pub(in crate::system::s3) async fn get_object(
        self,
        range: Option<String>,
        range_starts_at_zero: bool,
        condition: Condition<'_>,
    ) -> Result<Got, Error> {
        let (if_match, if_none_match) = match condition {
            Condition::None => (None, None),
            Condition::Unchanged(version) => (Some(version.as_str().to_string()), None),
            Condition::Changed(version) => (None, Some(version.as_str().to_string())),
        };
        let result: Result<GetObjectOutput, SdkError<GetObjectError>> = self
            .client()
            .await
            .get_object()
            .bucket(self.bucket)
            .key(self.key)
            .set_range(range)
            .set_if_match(if_match)
            .set_if_none_match(if_none_match)
            .send()
            .await;
        match result {
            Ok(object) => Ok(Got::Object(Box::new(object))),
            Err(error) => match self.classify_get_error(error)? {
                ErrorKind::Missing => Ok(Got::Missing),
                ErrorKind::NotMet => Ok(Got::NotMet),
                ErrorKind::InvalidRange => {
                    self.resolve_invalid_range(range_starts_at_zero, condition)
                        .await
                }
            },
        }
    }

    /// Resolves an `InvalidRange` response.
    async fn resolve_invalid_range(
        self,
        range_starts_at_zero: bool,
        condition: Condition<'_>,
    ) -> Result<Got, Error> {
        let expected: Option<&FileVersion> = match condition {
            Condition::Unchanged(version) => Some(version),
            Condition::None | Condition::Changed(_) => None,
        };
        if expected.is_none() && !range_starts_at_zero {
            let empty: GetObjectOutput = GetObjectOutput::builder().content_length(0).build();
            return Ok(Got::Object(Box::new(empty)));
        }
        let Some(head) = self.head_object(Read).await? else {
            return Ok(Got::Missing);
        };
        if let Some(expected) = expected {
            if head.e_tag() != Some(expected.as_str()) {
                return Ok(Got::NotMet);
            }
        }
        Ok(Got::Object(Box::new(Self::empty_object_from_head(head))))
    }

    /// Builds an empty [GetObjectOutput] keeping the headers and ETag from a HEAD response.
    fn empty_object_from_head(head: HeadObjectOutput) -> GetObjectOutput {
        let headers: S3Headers = s3_headers_of!(head);
        GetObjectOutput::builder()
            .content_length(0)
            .set_e_tag(head.e_tag().map(String::from))
            .set_content_type(headers.content_type)
            .set_cache_control(headers.cache_control)
            .set_content_encoding(headers.content_encoding)
            .set_content_disposition(headers.content_disposition)
            .set_content_language(headers.content_language)
            .set_metadata(headers.metadata)
            .build()
    }

    /// Gets what the `error` of a GET means.
    ///
    /// # Note
    /// - S3 answers an unmet `If-Match` with 412 and an unmet `If-None-Match` with 304.
    /// - A missing bucket is an error. A GET tells it apart from a missing key. A HEAD cannot.
    /// - S3 refuses a range that starts past the end with `InvalidRange`.
    fn classify_get_error(self, error: SdkError<GetObjectError>) -> Result<ErrorKind, Error> {
        if matches!(error.as_service_error(), Some(GetObjectError::NoSuchKey(_))) {
            return Ok(ErrorKind::Missing);
        }
        let not_modified: bool = error
            .raw_response()
            .is_some_and(|response| response.status().as_u16() == 304);
        match error.code() {
            _ if not_modified => Ok(ErrorKind::NotMet),
            Some("PreconditionFailed") => Ok(ErrorKind::NotMet),
            Some("InvalidRange") => Ok(ErrorKind::InvalidRange),
            Some("NoSuchBucket") => {
                let message: String = format!("the bucket does not exist: {}", self.bucket);
                Err(Error::from_message(self.path.clone(), Read, message))
            }
            _ => Err(self.sdk_error(Read, error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ErrorKind;
    use crate::{Error, Operation, Reason, S3Path, StoragePath};
    use aws_sdk_s3::config::http::HttpResponse;
    use aws_sdk_s3::error::{ErrorMetadata, SdkError};
    use aws_sdk_s3::operation::get_object::GetObjectError;
    use aws_sdk_s3::primitives::SdkBody;
    use aws_sdk_s3::types::error::NoSuchKey;

    fn test_path() -> StoragePath {
        #[cfg(feature = "r2")]
        let url: &str = "https://account.r2.cloudflarestorage.com/bucket/file.txt";
        #[cfg(all(not(feature = "r2"), feature = "s3"))]
        let url: &str = "https://bucket.s3.us-east-1.amazonaws.com/file.txt";
        #[cfg(all(not(feature = "r2"), not(feature = "s3"), feature = "minio"))]
        let url: &str = {
            crate::minio::register_endpoint("http://minio-get-test.local:9000");
            "http://minio-get-test.local:9000/bucket/file.txt"
        };
        StoragePath::parse(url).unwrap()
    }

    fn service_error(status: u16, err: GetObjectError) -> SdkError<GetObjectError> {
        let response: HttpResponse =
            HttpResponse::new(status.try_into().unwrap(), SdkBody::empty());
        SdkError::service_error(err, response)
    }

    fn unhandled(status: u16, code: &str) -> SdkError<GetObjectError> {
        let meta: ErrorMetadata = ErrorMetadata::builder().code(code).build();
        service_error(status, GetObjectError::generic(meta))
    }

    #[test]
    fn classify_get_error() {
        let storage: StoragePath = test_path();
        let path: S3Path = S3Path::new(&storage).unwrap();

        let missing: SdkError<GetObjectError> =
            service_error(404, GetObjectError::NoSuchKey(NoSuchKey::builder().build()));
        assert!(matches!(
            path.classify_get_error(missing).unwrap(),
            ErrorKind::Missing
        ));

        let not_modified: SdkError<GetObjectError> = unhandled(304, "NotModified");
        assert!(matches!(
            path.classify_get_error(not_modified).unwrap(),
            ErrorKind::NotMet
        ));

        let precondition: SdkError<GetObjectError> = unhandled(412, "PreconditionFailed");
        assert!(matches!(
            path.classify_get_error(precondition).unwrap(),
            ErrorKind::NotMet
        ));

        let invalid_range: SdkError<GetObjectError> = unhandled(416, "InvalidRange");
        assert!(matches!(
            path.classify_get_error(invalid_range).unwrap(),
            ErrorKind::InvalidRange
        ));

        let missing_bucket: Error = path
            .classify_get_error(unhandled(404, "NoSuchBucket"))
            .err()
            .unwrap();
        assert_eq!(missing_bucket.operation(), Operation::Read);
        assert_eq!(missing_bucket.reason(), Reason::Other);
        assert!(missing_bucket
            .to_string()
            .contains("the bucket does not exist: bucket"));

        let other: Error = path
            .classify_get_error(unhandled(403, "AccessDenied"))
            .err()
            .unwrap();
        assert_eq!(other.operation(), Operation::Read);
        assert_eq!(other.reason(), Reason::Other);
        assert!(other.to_string().contains("AccessDenied"));
    }
}
