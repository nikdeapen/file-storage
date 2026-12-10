use crate::system::s3::s3_path::RUNTIME;
use crate::system::S3Path;
use crate::Error;
use crate::Operation::Copy;
use crate::Reason::{FileAlreadyExists, FileNotFound};
use aws_sdk_s3::error::ProvideErrorMetadata;
use std::fmt::Write;

impl<'a> S3Path<'a> {
    //! Copy Constants

    /// The header that makes a copy fail if its target exists.
    ///
    /// # Note
    /// - R2 does not document `If-None-Match` for copies. This is its own header for it.
    /// - It is in beta on R2.
    const COPY_IF_NOT_EXISTS: &'static str = "cf-copy-destination-if-none-match";
}

impl<'a> S3Path<'a> {
    //! Copy To

    /// See `FilePath::copy_to`.
    ///
    /// # Note
    /// - It is `false` if R2 cannot do the copy, so the data must stream through this process.
    /// - R2 cannot copy between endpoints, or a file too large for one request.
    pub(crate) fn copy_to(self, target: S3Path) -> Result<bool, Error> {
        if self.endpoint != target.endpoint {
            return Ok(false);
        }
        RUNTIME.block_on(self.copy_to_async(target))
    }

    /// See `FilePath::copy_to`.
    ///
    /// # Note
    /// - The headers are copied, since the copy keeps the metadata by default.
    async fn copy_to_async(self, target: S3Path<'_>) -> Result<bool, Error> {
        let result = Self::get_client(self.endpoint)
            .await
            .copy_object()
            .copy_source(self.copy_source())
            .bucket(target.bucket)
            .key(target.key)
            .customize()
            .mutate_request(|request| {
                request.headers_mut().insert(Self::COPY_IF_NOT_EXISTS, "*");
            })
            .send()
            .await;
        result
            .map(|_output| true)
            .or_else(|error| self.copy_error(target, error))
    }

    /// Gets the result of a copy to the `target` that failed with the `error`.
    ///
    /// # Note
    /// - It is `false` if the file is too large for R2 to copy in one request.
    fn copy_error<E>(self, target: S3Path, error: E) -> Result<bool, Error>
    where
        E: ProvideErrorMetadata + std::error::Error,
    {
        match error.code() {
            Some("PreconditionFailed") => {
                Err(Error::new(target.path.clone(), Copy, FileAlreadyExists))
            }
            Some("NoSuchKey") => Err(Error::new(self.path.clone(), Copy, FileNotFound)),
            Some("EntityTooLarge") => Ok(false),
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
    use crate::{S3Path, StoragePath};

    #[test]
    fn copy_source() {
        let test_cases: [(&str, &str); 3] = [
            ("folder/file.txt", "bucket/folder/file.txt"),
            ("a b+c%d?.txt", "bucket/a%20b%2Bc%25d%3F.txt"),
            ("é~_-.txt", "bucket/%C3%A9~_-.txt"),
        ];
        for (key, expected) in test_cases {
            let path: String = format!("https://account.r2.cloudflarestorage.com/bucket/{key}");
            let path: StoragePath = StoragePath::parse(path).unwrap();
            let path: S3Path = S3Path::new(&path).unwrap();
            assert_eq!(path.copy_source(), expected, "{key}");
        }
    }
}
