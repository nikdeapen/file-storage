use crate::system::s3::S3ListOp;
use crate::{Error, FilePath, FolderEntry};

/// An S3 list-files operation.
///
/// # Note
/// - It is an [S3ListOp] without the `/` delimiter, so every entry is a file.
pub(crate) struct S3ListFilesOp {
    op: S3ListOp,
}

impl From<S3ListOp> for S3ListFilesOp {
    fn from(op: S3ListOp) -> Self {
        Self { op }
    }
}

impl S3ListFilesOp {
    /// Gets the folder being listed.
    pub(crate) fn root(&self) -> &crate::FolderPath {
        self.op.root()
    }
}

impl Iterator for S3ListFilesOp {
    type Item = Result<FilePath, Error>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            return match self.op.next()? {
                Ok(FolderEntry::File(file)) => Some(Ok(file)),
                Ok(FolderEntry::Folder(_folder)) => continue,
                Err(error) => Some(Err(error)),
            };
        }
    }
}
