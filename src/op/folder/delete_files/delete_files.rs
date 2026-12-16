use crate::Operation::DeleteFiles;
use crate::{Backend, Error, FolderPath};

impl FolderPath {
    //! Delete Files

    /// Deletes all files in the folder recursively.
    ///
    /// # Note
    /// - Every file beneath the folder is deleted, not just the files directly in it.
    /// - A missing folder has nothing to delete. On S3 a missing bucket is an error.
    /// - It stops at the first error. The files deleted before then stay deleted.
    /// - On a local file system the subfolders it empties are deleted too.
    /// - The local folder itself is kept.
    /// - Local symlinks are deleted themselves. Their targets are never touched.
    /// - Local entries that are neither files nor folders, such as sockets, are kept.
    /// - So are the local folders that hold them.
    /// - On S3 the folder markers beneath the folder are deleted too.
    /// - S3 keys that end with `/` are folder markers.
    /// - On S3 the bucket's root folder deletes every object in the bucket.
    pub fn delete_files(&self) -> Result<(), Error> {
        match Backend::of(self.path(), DeleteFiles)? {
            Backend::Local(path) => path.delete_files(),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => path.delete_files(),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.delete_files(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Error, FolderPath, Operation, Reason, StoragePath};

    #[test]
    fn other_hosts_path_is_unknown_file_system() {
        let path: &str = if cfg!(windows) {
            "/folder/"
        } else {
            "C:\\folder\\"
        };
        let folder: FolderPath = StoragePath::parse(path).unwrap().into_folder().unwrap();
        let error: Error = folder.delete_files().unwrap_err();
        assert_eq!(error.operation(), Operation::DeleteFiles);
        assert_eq!(error.reason(), Reason::UnknownFileSystem);
    }
}
