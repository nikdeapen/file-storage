use crate::system::r2::r2_path::RUNTIME;
use crate::system::r2::R2Headers;
use crate::system::R2Path;
use crate::Operation::Metadata;
use crate::{Error, FileMetadata, FileVersion};
use aws_sdk_s3::operation::head_object::HeadObjectOutput;
use std::time::SystemTime;

impl<'a> R2Path<'a> {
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
        let headers: R2Headers = R2Headers {
            content_type: output.content_type().map(String::from),
            cache_control: output.cache_control().map(String::from),
            content_encoding: output.content_encoding().map(String::from),
            content_disposition: output.content_disposition().map(String::from),
            content_language: output.content_language().map(String::from),
            metadata: output.metadata().cloned(),
        };
        let version: Option<FileVersion> = output.e_tag().map(FileVersion::new);
        FileMetadata::new(size, last_modified, headers.to_headers(), version)
    }
}
