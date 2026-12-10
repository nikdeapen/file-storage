use crate::system::r2::r2_path::RUNTIME;
use crate::system::r2::sdk_message;
use crate::system::R2Path;
use crate::Operation::List;
use crate::{Error, FolderEntry, FolderPath, StoragePath};
use aws_sdk_s3::config::http::HttpResponse;
use aws_sdk_s3::error::SdkError;
use aws_sdk_s3::operation::list_objects_v2::{ListObjectsV2Error, ListObjectsV2Output};
use aws_sdk_s3::Client;
use aws_smithy_async::future::pagination_stream::PaginationStream;

/// The pages of an R2 listing.
type Pages =
    PaginationStream<Result<ListObjectsV2Output, SdkError<ListObjectsV2Error, HttpResponse>>>;

/// An R2 list operation.
///
/// # Note
/// - It lists with the `/` delimiter. R2 sends the keys directly in the folder as files.
/// - It sends each shared start of the deeper keys, up to the next `/`, as a folder.
pub(crate) struct R2ListOp {
    root: FolderPath,

    /// The bucket's root folder. Each key is appended to it.
    bucket_root: StoragePath,

    /// The entries left from the current page, in reverse order.
    entries: Vec<FolderEntry>,
    finished: bool,
    pages: Pages,
}

impl R2ListOp {
    //! Construction

    /// Creates the [R2ListOp].
    pub(in crate::system::r2) async fn from_async(path: R2Path<'_>) -> Result<Self, Error> {
        let root: FolderPath = path.path.clone().to_folder()?;
        let bucket_root: StoragePath = StoragePath::parse(root.base_path())
            .map_err(|e| Error::from_source(root.clone(), List, e))?;
        let client: Client = R2Path::get_client(path.endpoint).await;
        let pages: Pages = client
            .list_objects_v2()
            .bucket(path.bucket)
            .prefix(path.key)
            .delimiter("/")
            .into_paginator()
            .send();
        Ok(Self {
            root,
            bucket_root,
            entries: Vec::default(),
            finished: false,
            pages,
        })
    }
}

impl R2ListOp {
    //! Pagination

    /// Fetches the next page of results from R2.
    ///
    /// # Note
    /// - It is `true` if a page was fetched. It is `false` if there are no more pages.
    fn fetch_next_page(&mut self) -> Result<bool, Error> {
        RUNTIME.block_on(async {
            let page = self.pages.try_next().await.map_err(|error| {
                Error::from_message(self.root.clone(), List, sdk_message(&error))
            })?;
            let Some(page) = page else {
                return Ok(false);
            };
            self.entries = self.page_entries(page)?;
            Ok(true)
        })
    }

    /// Gets the entries of the `page`, in reverse order.
    ///
    /// # Note
    /// - R2 sends the files and the folders apart. Each is sorted, so they are merged here.
    /// - The folder's own marker is the only file key that ends with `/`. It is skipped.
    fn page_entries(&self, page: ListObjectsV2Output) -> Result<Vec<FolderEntry>, Error> {
        let files = page
            .contents
            .unwrap_or_default()
            .into_iter()
            .filter_map(|object| object.key)
            .filter(|key| !key.ends_with('/'));
        let folders = page
            .common_prefixes
            .unwrap_or_default()
            .into_iter()
            .filter_map(|prefix| prefix.prefix);
        let mut keys: Vec<String> = files.chain(folders).collect();
        keys.sort_unstable_by(|a, b| b.cmp(a));
        keys.iter().map(|key| self.to_entry(key)).collect()
    }

    /// Converts the `key` to a file or a folder.
    fn to_entry(&self, key: &str) -> Result<FolderEntry, Error> {
        let path: StoragePath = self.bucket_root.clone_append(key);
        if path.is_folder() {
            return Ok(FolderEntry::Folder(path.make_folder()));
        }
        path.to_file().map(FolderEntry::File).map_err(|error| {
            Error::from_message(
                self.root.clone(),
                List,
                format!("the listed path is not a file path: {}", error.path()),
            )
        })
    }
}

impl Iterator for R2ListOp {
    type Item = Result<FolderEntry, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(entry) = self.entries.pop() {
                return Some(Ok(entry));
            }
            if self.finished {
                return None;
            }
            match self.fetch_next_page() {
                Ok(true) => continue,
                Ok(false) => {
                    self.finished = true;
                    return None;
                }
                Err(error) => {
                    self.finished = true;
                    self.entries.clear();
                    return Some(Err(error));
                }
            }
        }
    }
}
