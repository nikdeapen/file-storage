use crate::system::S3Path;
use aws_sdk_s3::config::http::HttpResponse;
use aws_sdk_s3::error::SdkError;
use aws_sdk_s3::operation::list_objects_v2::{ListObjectsV2Error, ListObjectsV2Output};
use aws_smithy_async::future::pagination_stream::PaginationStream;

/// The pages of an S3 listing.
pub(in crate::system::s3) type Pages =
    PaginationStream<Result<ListObjectsV2Output, SdkError<ListObjectsV2Error, HttpResponse>>>;

impl<'a> S3Path<'a> {
    //! List Pages

    /// Starts listing the keys under the path that start with the `prefix` after it.
    ///
    /// # Note
    /// - A `delimited` listing groups the deeper keys by their start, up to the next `/`.
    /// - Each page is only requested once it is awaited.
    pub(in crate::system::s3) async fn list_pages(self, prefix: &str, delimited: bool) -> Pages {
        Self::get_client(self.endpoint)
            .await
            .list_objects_v2()
            .bucket(self.bucket)
            .prefix(format!("{}{}", self.key, prefix))
            .set_delimiter(delimited.then(|| "/".to_string()))
            .into_paginator()
            .send()
    }
}
