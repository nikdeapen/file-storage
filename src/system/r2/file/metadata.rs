use crate::system::r2::r2_path::RUNTIME;
use crate::system::R2Path;
use crate::Operation::Metadata;
use crate::{Error, FileMetadata, Headers};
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
        FileMetadata::new(size, last_modified, Self::headers(output))
    }

    /// Gets the headers from the `output` of a HEAD.
    ///
    /// # Note
    /// - They are the headers `put_request` stores. Custom metadata keeps its name.
    fn headers(output: &HeadObjectOutput) -> Headers {
        let mut headers: Headers = Headers::new();
        let known: [(&str, Option<&str>); 5] = [
            ("Content-Type", output.content_type()),
            ("Cache-Control", output.cache_control()),
            ("Content-Encoding", output.content_encoding()),
            ("Content-Disposition", output.content_disposition()),
            ("Content-Language", output.content_language()),
        ];
        for (name, value) in known {
            if let Some(value) = value {
                headers.add_header(name, value);
            }
        }
        for (name, value) in output.metadata().into_iter().flatten() {
            headers.add_header(name.as_str(), value.as_str());
        }
        headers
    }
}
