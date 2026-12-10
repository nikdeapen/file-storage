use crate::system::s3::s3_path::RUNTIME;
use crate::system::s3::{s3_headers_of, S3Headers};
use crate::system::S3Path;
use crate::Operation::Metadata;
use crate::{Error, FileMetadata, FileVersion};
use aws_sdk_s3::operation::head_object::HeadObjectOutput;
use std::time::SystemTime;

impl<'a> S3Path<'a> {
    //! Metadata

    /// See `FilePath::metadata_if_exists`.
    pub(crate) fn metadata_if_exists(self) -> Result<Option<FileMetadata>, Error> {
        let output: Option<HeadObjectOutput> = RUNTIME.block_on(self.head_object(Metadata))?;
        Ok(output.map(|output| Self::file_metadata(&output)))
    }

    /// Creates the file metadata from the `output` of a HEAD.
    fn file_metadata(output: &HeadObjectOutput) -> FileMetadata {
        let size: u64 = output
            .content_length()
            .and_then(|len| u64::try_from(len).ok())
            .unwrap_or_default();
        let last_modified: Option<SystemTime> = output
            .last_modified()
            .and_then(|time| SystemTime::try_from(*time).ok());
        let headers: S3Headers = s3_headers_of!(output);
        let version: Option<FileVersion> = output.e_tag().map(FileVersion::new);
        FileMetadata::new(size, last_modified, headers.to_headers(), version)
    }
}
