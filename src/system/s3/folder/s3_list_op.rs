use crate::system::s3::folder::list_pages::Pages;
use crate::system::s3::s3_path::RUNTIME;
use crate::system::s3::sdk_message;
use crate::system::S3Path;
use crate::Operation::{List, ListFiles};
use crate::{Error, FolderEntry, FolderPath, Operation, StoragePath};
use aws_sdk_s3::operation::list_objects_v2::ListObjectsV2Output;
use std::sync::Mutex;

/// An S3 list operation.
///
/// # Note
/// - With the `/` delimiter, the keys directly in the folder are files.
/// - Each shared start of the deeper keys, up to the next `/`, is then a folder.
/// - Without it, every key beneath the folder is a file.
pub(crate) struct S3ListOp {
    root: FolderPath,
    operation: Operation,

    /// The bucket's root folder. Each key is appended to it.
    bucket_root: StoragePath,

    /// The full key prefix queried on S3.
    full_prefix: String,

    /// The entries left from the current page, in reverse order.
    entries: Vec<FolderEntry>,
    finished: bool,
    pages: Mutex<Pages>,
}

impl S3ListOp {
    //! Construction

    /// Creates the [S3ListOp].
    ///
    /// # Note
    /// - Only the keys that start with the `prefix` after the `path` are listed.
    /// - It is `delimited` by `/` for a `List`. Otherwise it is a `ListFiles`.
    pub(in crate::system::s3) async fn from_async(
        path: S3Path<'_>,
        prefix: &str,
        delimited: bool,
    ) -> Result<Self, Error> {
        let operation: Operation = if delimited { List } else { ListFiles };
        let root: FolderPath = path.path.clone().into_folder()?;
        let bucket_root: StoragePath = StoragePath::parse(root.base_path())
            .map_err(|e| Error::from_source(root.clone(), operation, e))?;
        let full_prefix: String = format!("{}{}", root.relative_path(), prefix);
        let pages: Mutex<Pages> = Mutex::new(path.list_pages(prefix, delimited).await);
        Ok(Self {
            root,
            operation,
            bucket_root,
            full_prefix,
            entries: Vec::default(),
            finished: false,
            pages,
        })
    }

    /// Gets the folder being listed.
    pub(crate) fn root(&self) -> &FolderPath {
        &self.root
    }
}

impl S3ListOp {
    //! Pagination

    /// Fetches the next page of results.
    ///
    /// # Note
    /// - It is `true` if a page was fetched. It is `false` if there are no more pages.
    fn fetch_next_page(&mut self) -> Result<bool, Error> {
        RUNTIME.block_on(async {
            let pages: &mut Pages = self
                .pages
                .get_mut()
                .unwrap_or_else(|error| error.into_inner());
            let page = pages.try_next().await.map_err(|error| {
                Error::from_message(self.root.clone(), self.operation, sdk_message(&error))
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
    /// - The files and the folders are sent apart. Each is sorted, so they are merged here.
    /// - Keys ending with `/` are folder markers, not files. They are skipped.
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
            .filter_map(|prefix| prefix.prefix)
            .filter(|prefix| prefix.as_str() != self.full_prefix);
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
        path.into_file().map(FolderEntry::File).map_err(|error| {
            Error::from_message(
                self.root.clone(),
                self.operation,
                format!("the listed path is not a file path: {}", error.path()),
            )
        })
    }
}

impl Iterator for S3ListOp {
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

#[cfg(test)]
mod tests {
    use super::S3ListOp;
    use crate::Operation::List;
    use crate::{FolderEntry, FolderPath, StoragePath};
    use aws_sdk_s3::operation::list_objects_v2::ListObjectsV2Output;
    use aws_sdk_s3::types::{CommonPrefix, Object};
    use aws_smithy_async::future::pagination_stream::PaginationStream;
    use std::sync::Mutex;

    fn test_bucket_root() -> &'static str {
        #[cfg(feature = "r2")]
        {
            "https://account.r2.cloudflarestorage.com/bucket/"
        }
        #[cfg(all(not(feature = "r2"), feature = "s3"))]
        {
            "https://bucket.s3.us-east-1.amazonaws.com/"
        }
        #[cfg(all(not(feature = "r2"), not(feature = "s3"), feature = "minio"))]
        {
            crate::minio::register_endpoint("http://minio-list-test.local:9000");
            "http://minio-list-test.local:9000/bucket/"
        }
    }

    #[test]
    fn page_entries_merges_sorts_and_skips_folder_markers() {
        let bucket_root: StoragePath = StoragePath::parse(test_bucket_root()).unwrap();
        let root: FolderPath = bucket_root.clone_append("dir/").into_folder().unwrap();
        let op: S3ListOp = S3ListOp {
            root,
            operation: List,
            bucket_root,
            full_prefix: "dir/".to_string(),
            entries: Vec::default(),
            finished: true,
            pages: Mutex::new(PaginationStream::new(
                aws_smithy_async::future::pagination_stream::fn_stream::FnStream::new(|_| {
                    Box::pin(async {})
                }),
            )),
        };

        let page: ListObjectsV2Output = ListObjectsV2Output::builder()
            .contents(Object::builder().key("dir/").build())
            .contents(Object::builder().key("dir/c").build())
            .contents(Object::builder().key("dir/b.txt").build())
            .contents(Object::builder().key("dir/a").build())
            .common_prefixes(CommonPrefix::builder().prefix("dir/").build())
            .common_prefixes(CommonPrefix::builder().prefix("dir/b/").build())
            .build();

        let mut entries: Vec<FolderEntry> = op.page_entries(page).unwrap();
        entries.reverse();
        let relative: Vec<&str> = entries
            .iter()
            .map(|entry| entry.path().relative_path())
            .collect();
        assert_eq!(relative, ["dir/a", "dir/b.txt", "dir/b/", "dir/c"]);
        assert!(matches!(entries[0], FolderEntry::File(_)));
        assert!(matches!(entries[1], FolderEntry::File(_)));
        assert!(matches!(entries[2], FolderEntry::Folder(_)));
        assert!(matches!(entries[3], FolderEntry::File(_)));
    }
}
