use crate::system::R2Path;
use crate::Operation::Read;
use crate::{Error, FileVersion};
use aws_sdk_s3::error::{ProvideErrorMetadata, SdkError};
use aws_sdk_s3::operation::get_object::{GetObjectError, GetObjectOutput};

/// A condition on the version of an object.
#[derive(Copy, Clone, Debug)]
pub(in crate::system::r2) enum Condition<'v> {
    /// There is no condition.
    None,

    /// The object must still be at the version.
    Unchanged(&'v FileVersion),

    /// The object must be at another version.
    Changed(&'v FileVersion),
}

/// What R2 answered a GET with.
pub(in crate::system::r2) enum Got {
    /// The object, or the part of it in the range.
    Object(Box<GetObjectOutput>),

    /// The object does not exist.
    Missing,

    /// The object exists, but its version does not meet the condition.
    NotMet,
}

impl Got {
    //! Object

    /// Gets the object.
    ///
    /// # Note
    /// - It is `None` if the object is missing or its version does not meet the condition.
    pub(in crate::system::r2) fn object(self) -> Option<GetObjectOutput> {
        match self {
            Self::Object(object) => Some(*object),
            Self::Missing | Self::NotMet => None,
        }
    }
}

impl<'a> R2Path<'a> {
    //! Get Object

    /// Gets the object, or the `range` of it given as a `Range` header, if the `condition` is met.
    pub(in crate::system::r2) async fn get_object(
        self,
        range: Option<String>,
        condition: Condition<'_>,
    ) -> Result<Got, Error> {
        let (if_match, if_none_match) = match condition {
            Condition::None => (None, None),
            Condition::Unchanged(version) => (Some(version.as_str().to_string()), None),
            Condition::Changed(version) => (None, Some(version.as_str().to_string())),
        };
        let result: Result<GetObjectOutput, SdkError<GetObjectError>> =
            Self::get_client(self.endpoint)
                .await
                .get_object()
                .bucket(self.bucket)
                .key(self.key)
                .set_range(range)
                .set_if_match(if_match)
                .set_if_none_match(if_none_match)
                .send()
                .await;
        result
            .map(|object| Got::Object(Box::new(object)))
            .or_else(|error| self.get_error(error))
    }

    /// Gets what the `error` of a GET means.
    ///
    /// # Note
    /// - R2 answers an unmet `If-Match` with 412 and an unmet `If-None-Match` with 304.
    /// - A missing bucket is an error. A GET tells it apart from a missing key. A HEAD cannot.
    /// - R2 refuses a range that starts past the end. It is an empty object with no version.
    fn get_error(self, error: SdkError<GetObjectError>) -> Result<Got, Error> {
        if matches!(error.as_service_error(), Some(GetObjectError::NoSuchKey(_))) {
            return Ok(Got::Missing);
        }
        let not_modified: bool = error
            .raw_response()
            .is_some_and(|response| response.status().as_u16() == 304);
        match error.code() {
            _ if not_modified => Ok(Got::NotMet),
            Some("PreconditionFailed") => Ok(Got::NotMet),
            Some("InvalidRange") => {
                let empty: GetObjectOutput = GetObjectOutput::builder().content_length(0).build();
                Ok(Got::Object(Box::new(empty)))
            }
            Some("NoSuchBucket") => {
                let message: String = format!("the bucket does not exist: {}", self.bucket);
                Err(Error::from_message(self.path.clone(), Read, message))
            }
            _ => Err(self.sdk_error(Read, error)),
        }
    }
}
