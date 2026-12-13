use crate::system::s3::file::get_object::{Condition, Got};
use crate::system::s3::s3_path::RUNTIME;
use crate::system::{S3Path, S3ReadOp};
use crate::Operation::Read;
use crate::Reason::FileNotFound;
use crate::{ByteRange, Error, FileVersion};
use aws_sdk_s3::operation::get_object::GetObjectOutput;
use aws_sdk_s3::primitives::ByteStream;

impl<'a> S3Path<'a> {
    //! Read

    /// See `FilePath::read_range_if_exists`.
    pub(crate) fn read_range_if_exists(self, range: ByteRange) -> Result<Option<S3ReadOp>, Error> {
        let got: Got = RUNTIME.block_on(self.read_range_async(range, Condition::None))?;
        Ok(got.object().map(S3ReadOp::from))
    }

    /// See `FilePath::read_to_vec_if_exists`.
    pub(crate) fn read_to_vec_if_exists(
        self,
        target: &mut Vec<u8>,
    ) -> Result<Option<usize>, Error> {
        RUNTIME.block_on(self.read_to_vec_if_exists_async(target))
    }

    /// Reads the `range` of the object if the `condition` is met.
    ///
    /// # Note
    /// - HTTP has no empty range. An empty range gets its first byte, which is dropped.
    async fn read_range_async(
        self,
        range: ByteRange,
        condition: Condition<'_>,
    ) -> Result<Got, Error> {
        let mut got: Got = self
            .get_object(Self::range_header(range), range.start() == 0, condition)
            .await?;
        if let (Got::Object(object), Some(0)) = (&mut got, range.len()) {
            let body: ByteStream = std::mem::take(&mut object.body);
            let _ignored = body.collect().await;
            object.content_length = Some(0);
        }
        Ok(got)
    }

    /// See `FilePath::read_to_vec_if_exists`.
    ///
    /// # Note
    /// - The object's size is reserved up front. An object too large to hold is an error.
    async fn read_to_vec_if_exists_async(
        self,
        target: &mut Vec<u8>,
    ) -> Result<Option<usize>, Error> {
        let object: Option<GetObjectOutput> =
            self.get_object(None, true, Condition::None).await?.object();
        let Some(object) = object else {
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
}

impl<'a> S3Path<'a> {
    //! Read By Version

    /// See `FilePath::read_if_changed`.
    pub(crate) fn read_if_changed(self, version: &FileVersion) -> Result<Option<S3ReadOp>, Error> {
        let got: Got =
            RUNTIME.block_on(self.get_object(None, true, Condition::Changed(version)))?;
        match got {
            Got::Object(object) => Ok(Some(S3ReadOp::from(*object))),
            Got::NotMet => Ok(None),
            Got::Missing => Err(Error::new(self.path.clone(), Read, FileNotFound)),
        }
    }

    /// See `FilePath::read_range_if_unchanged`.
    pub(crate) fn read_range_if_unchanged(
        self,
        range: ByteRange,
        version: &FileVersion,
    ) -> Result<Option<S3ReadOp>, Error> {
        let condition: Condition = Condition::Unchanged(version);
        let got: Got = RUNTIME.block_on(self.read_range_async(range, condition))?;
        Ok(got.object().map(S3ReadOp::from))
    }
}

impl<'a> S3Path<'a> {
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
    use crate::{ByteRange, S3Path};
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
            let header: Option<String> = S3Path::range_header(ByteRange::from_bounds(&range));
            assert_eq!(header.as_deref(), expected, "{range:?}");
        }
    }
}
