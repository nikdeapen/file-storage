use crate::system::r2::r2_path::RUNTIME;
use crate::system::{R2Path, R2ReadOp};
use crate::Operation::Read;
use crate::{ByteRange, Error};
use aws_sdk_s3::error::{ProvideErrorMetadata, SdkError};
use aws_sdk_s3::operation::get_object::{GetObjectError, GetObjectOutput};
use aws_sdk_s3::primitives::ByteStream;

impl<'a> R2Path<'a> {
    //! Read

    /// See `FilePath::read_range_if_exists`.
    pub(crate) fn read_range_if_exists(self, range: ByteRange) -> Result<Option<R2ReadOp>, Error> {
        RUNTIME.block_on(self.read_range_if_exists_async(range))
    }

    /// See `FilePath::read_to_vec_if_exists`.
    pub(crate) fn read_to_vec_if_exists(
        self,
        target: &mut Vec<u8>,
    ) -> Result<Option<usize>, Error> {
        RUNTIME.block_on(self.read_to_vec_if_exists_async(target))
    }

    /// See `FilePath::read_range_if_exists`.
    ///
    /// # Note
    /// - HTTP has no empty range. An empty range gets its first byte, which is dropped.
    async fn read_range_if_exists_async(self, range: ByteRange) -> Result<Option<R2ReadOp>, Error> {
        let object: Option<GetObjectOutput> = self.get_object(Self::range_header(range)).await?;
        Ok(object.map(|mut object| {
            if range.len() == Some(0) {
                object.body = ByteStream::default();
                object.content_length = Some(0);
            }
            R2ReadOp::from(object)
        }))
    }

    /// See `FilePath::read_to_vec_if_exists`.
    ///
    /// # Note
    /// - The object's size is reserved up front. An object too large to hold is an error.
    async fn read_to_vec_if_exists_async(
        self,
        target: &mut Vec<u8>,
    ) -> Result<Option<usize>, Error> {
        let Some(object) = self.get_object(None).await? else {
            return Ok(None);
        };
        let mut body: ByteStream = object.body;
        let size: usize = usize::try_from(body.size_hint().0).unwrap_or(usize::MAX);
        target
            .try_reserve(size)
            .map_err(|error| Error::from_source(self.path.clone(), Read, error))?;
        let mut total: usize = 0;
        while let Some(chunk) = body
            .try_next()
            .await
            .map_err(|error| Error::from_source(self.path.clone(), Read, error))?
        {
            target.extend_from_slice(&chunk);
            total += chunk.len();
        }
        Ok(Some(total))
    }

    /// Gets the object, or the `range` of it given as a `Range` header.
    ///
    /// # Note
    /// - It is `None` if the object does not exist.
    /// - A missing bucket is an error. A GET tells it apart from a missing key. A HEAD cannot.
    /// - R2 refuses a range that starts past the end. It is an empty object with no version.
    async fn get_object(self, range: Option<String>) -> Result<Option<GetObjectOutput>, Error> {
        let result: Result<GetObjectOutput, SdkError<GetObjectError>> =
            Self::get_client(self.endpoint)
                .await
                .get_object()
                .bucket(self.bucket)
                .key(self.key)
                .set_range(range)
                .send()
                .await;
        match result {
            Ok(object) => Ok(Some(object)),
            Err(error)
                if matches!(error.as_service_error(), Some(GetObjectError::NoSuchKey(_))) =>
            {
                Ok(None)
            }
            Err(error) if error.code() == Some("InvalidRange") => {
                Ok(Some(GetObjectOutput::builder().content_length(0).build()))
            }
            Err(error) if error.code() == Some("NoSuchBucket") => {
                let message: String = format!("the bucket does not exist: {}", self.bucket);
                Err(Error::from_message(self.path.clone(), Read, message))
            }
            Err(error) => Err(self.sdk_error(Read, error)),
        }
    }
}

impl<'a> R2Path<'a> {
    //! Range

    /// Gets the `Range` header for the `range`.
    ///
    /// # Note
    /// - It is `None` for the whole file.
    /// - HTTP has no empty range. An empty range asks for its first byte.
    fn range_header(range: ByteRange) -> Option<String> {
        match (range.start(), range.len()) {
            (0, None) => None,
            (start, None) => Some(format!("bytes={}-", start)),
            (start, Some(0)) => Some(format!("bytes={}-{}", start, start)),
            (start, Some(len)) => Some(format!("bytes={}-{}", start, start + len - 1)),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{ByteRange, R2Path};
    use std::ops::Bound;

    /// A range as its start and end bounds.
    type Bounds = (Bound<u64>, Bound<u64>);

    #[test]
    fn range_header() {
        let test_cases: [(Bounds, Option<&str>); 5] = [
            ((Bound::Unbounded, Bound::Unbounded), None),
            ((Bound::Included(0), Bound::Excluded(5)), Some("bytes=0-4")),
            ((Bound::Included(7), Bound::Unbounded), Some("bytes=7-")),
            ((Bound::Unbounded, Bound::Included(4)), Some("bytes=0-4")),
            ((Bound::Included(3), Bound::Excluded(3)), Some("bytes=3-3")),
        ];
        for (range, expected) in test_cases {
            let header: Option<String> = R2Path::range_header(ByteRange::from_bounds(&range));
            assert_eq!(header.as_deref(), expected, "{range:?}");
        }
    }
}
