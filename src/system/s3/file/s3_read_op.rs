use crate::system::s3::s3_path::RUNTIME;
use crate::system::s3::{s3_headers_of, S3Headers};
use crate::{FileVersion, Headers};
use aws_sdk_s3::operation::get_object::GetObjectOutput;
use aws_sdk_s3::primitives::ByteStream;
use bytes::{Buf, Bytes};
use std::io;
use std::io::Read;

/// An S3 read operation.
pub(crate) struct S3ReadOp {
    content: ByteStream,
    current: Bytes,
    size: Option<u64>,
    headers: Headers,
    version: Option<FileVersion>,
}

impl From<GetObjectOutput> for S3ReadOp {
    fn from(object: GetObjectOutput) -> Self {
        let size: Option<u64> = object
            .content_length()
            .and_then(|len| u64::try_from(len).ok());
        let headers: S3Headers = s3_headers_of!(object);
        let version: Option<FileVersion> = object.e_tag().map(FileVersion::new);
        Self {
            content: object.body,
            current: Bytes::default(),
            size,
            headers: headers.to_headers(),
            version,
        }
    }
}

impl S3ReadOp {
    //! Size

    /// Gets the size of the data this operation reads.
    pub(crate) fn size(&self) -> Option<u64> {
        self.size
    }

    /// Gets the headers of the object.
    pub(crate) fn headers(&self) -> &Headers {
        &self.headers
    }

    /// Gets the version of the object that is being read.
    pub(crate) fn version(&self) -> Option<&FileVersion> {
        self.version.as_ref()
    }
}

impl S3ReadOp {
    //! Read

    /// Reads from the object into the `target`.
    ///
    /// # Note
    /// - Empty chunks are skipped.
    /// - Only the end of the stream returns `Ok(0)` for a non-empty `target`.
    async fn read_async(&mut self, target: &mut [u8]) -> Result<usize, io::Error> {
        while self.current.is_empty() {
            match self.content.next().await {
                Some(Ok(content)) => self.current = content,
                Some(Err(error)) => return Err(error.into()),
                None => return Ok(0),
            }
        }
        Ok(self.read_from_current(target))
    }

    /// Reads from the current chunk into the `target`.
    fn read_from_current(&mut self, target: &mut [u8]) -> usize {
        let len: usize = self.current.len().min(target.len());
        self.current.copy_to_slice(&mut target[..len]);
        len
    }
}

impl Read for S3ReadOp {
    fn read(&mut self, target: &mut [u8]) -> io::Result<usize> {
        if target.is_empty() {
            Ok(0)
        } else if !self.current.is_empty() {
            Ok(self.read_from_current(target))
        } else {
            RUNTIME.block_on(self.read_async(target))
        }
    }
}
