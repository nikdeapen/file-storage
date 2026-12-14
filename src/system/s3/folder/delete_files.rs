use crate::system::s3::folder::list_pages::Pages;
use crate::system::s3::s3_path::RUNTIME;
use crate::system::S3Path;
use crate::Error;
use crate::Operation::DeleteFiles;
use aws_sdk_s3::error::BuildError;
use aws_sdk_s3::operation::delete_objects::DeleteObjectsOutput;
use aws_sdk_s3::types::{Delete, ObjectIdentifier};
use aws_sdk_s3::Client;

impl<'a> S3Path<'a> {
    //! Delete Files

    /// The maximum number of objects S3 accepts in one `DeleteObjects` request.
    const MAX_DELETE_KEYS: usize = 1000;

    /// See `FolderPath::delete_files`.
    pub(crate) fn delete_files(self) -> Result<(), Error> {
        RUNTIME.block_on(self.delete_files_async())
    }

    /// See `FolderPath::delete_files`.
    async fn delete_files_async(self) -> Result<(), Error> {
        let build_error = |error: BuildError| {
            Error::from_source(self.path.clone(), DeleteFiles, std::io::Error::other(error))
        };
        let client: Client = self.client().await;
        let mut pages: Pages = self.list_pages("", false).await;

        while let Some(page) = pages
            .try_next()
            .await
            .map_err(|e| self.sdk_error(DeleteFiles, e))?
        {
            let mut objects: Vec<ObjectIdentifier> = page
                .contents
                .unwrap_or_default()
                .into_iter()
                .filter_map(|object| object.key)
                .map(|key| ObjectIdentifier::builder().key(key).build())
                .collect::<Result<Vec<ObjectIdentifier>, _>>()
                .map_err(build_error)?;

            while !objects.is_empty() {
                let batch_len: usize = objects.len().min(Self::MAX_DELETE_KEYS);
                let batch: Vec<ObjectIdentifier> = objects.drain(..batch_len).collect();
                let delete: Delete = Delete::builder()
                    .set_objects(Some(batch))
                    .quiet(true)
                    .build()
                    .map_err(build_error)?;
                let output: DeleteObjectsOutput = client
                    .delete_objects()
                    .bucket(self.bucket)
                    .delete(delete)
                    .send()
                    .await
                    .map_err(|e| self.sdk_error(DeleteFiles, e))?;
                self.check_deleted(&output)?;
            }
        }

        Ok(())
    }

    /// Checks that every object in a delete request was deleted.
    ///
    /// # Note
    /// - A delete request can succeed while some of its objects fail. The response lists them.
    fn check_deleted(self, output: &DeleteObjectsOutput) -> Result<(), Error> {
        let Some(first) = output.errors().first() else {
            return Ok(());
        };
        let detail: String = match (first.code(), first.message()) {
            (Some(code), Some(message)) => format!("{}: {}", code, message),
            (Some(code), None) => code.to_string(),
            (None, Some(message)) => message.to_string(),
            (None, None) => "unknown error".to_string(),
        };
        let message: String = format!(
            "{} of the files were not deleted. The first is {}: {}",
            output.errors().len(),
            first.key().unwrap_or_default(),
            detail,
        );
        Err(Error::from_message(self.path.clone(), DeleteFiles, message))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Error, Operation, Reason, S3Path, StoragePath};
    use aws_sdk_s3::operation::delete_objects::DeleteObjectsOutput;
    use aws_sdk_s3::types::Error as S3DeleteError;

    fn test_folder() -> StoragePath {
        #[cfg(feature = "r2")]
        let url: &str = "https://account.r2.cloudflarestorage.com/bucket/dir/";
        #[cfg(all(not(feature = "r2"), feature = "s3"))]
        let url: &str = "https://bucket.s3.us-east-1.amazonaws.com/dir/";
        #[cfg(all(not(feature = "r2"), not(feature = "s3"), feature = "minio"))]
        let url: &str = {
            crate::minio::register_endpoint("http://minio-delete-test.local:9000");
            "http://minio-delete-test.local:9000/bucket/dir/"
        };
        StoragePath::parse(url).unwrap()
    }

    #[test]
    fn check_deleted() {
        let folder: StoragePath = test_folder();
        let path: S3Path = S3Path::new(&folder).unwrap();

        let ok: DeleteObjectsOutput = DeleteObjectsOutput::builder().build();
        assert!(path.check_deleted(&ok).is_ok());

        let failed: DeleteObjectsOutput = DeleteObjectsOutput::builder()
            .errors(
                S3DeleteError::builder()
                    .key("dir/a.txt")
                    .code("AccessDenied")
                    .message("Access Denied")
                    .build(),
            )
            .errors(
                S3DeleteError::builder()
                    .key("dir/b.txt")
                    .code("InternalError")
                    .build(),
            )
            .build();
        let error: Error = path.check_deleted(&failed).unwrap_err();
        assert_eq!(error.operation(), Operation::DeleteFiles);
        assert_eq!(error.reason(), Reason::Other);
        assert!(error.to_string().contains(
            "2 of the files were not deleted. The first is dir/a.txt: AccessDenied: Access Denied"
        ));
    }
}
