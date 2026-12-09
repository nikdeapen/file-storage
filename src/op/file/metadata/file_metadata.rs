use crate::{FileVersion, Headers};
use std::time::SystemTime;

/// The metadata of a file.
///
/// # Headers
/// - Cloudflare R2 gives the headers the file was written with. See `Headers`.
/// - R2 may add a default `Content-Type` to a file written without one.
/// - Local files have no headers.
#[must_use]
#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct FileMetadata {
    size: u64,
    last_modified: Option<SystemTime>,
    headers: Headers,
    version: Option<FileVersion>,
}

impl FileMetadata {
    //! Construction

    /// Creates the [FileMetadata].
    pub(crate) fn new(
        size: u64,
        last_modified: Option<SystemTime>,
        headers: Headers,
        version: Option<FileVersion>,
    ) -> Self {
        Self {
            size,
            last_modified,
            headers,
            version,
        }
    }
}

impl FileMetadata {
    //! Properties

    /// Gets the size of the file in bytes.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Gets the time the file was last modified.
    ///
    /// # Note
    /// - It is `None` if the file system does not keep it.
    #[must_use]
    pub fn last_modified(&self) -> Option<SystemTime> {
        self.last_modified
    }

    /// Gets the headers of the file.
    #[must_use]
    pub fn headers(&self) -> &Headers {
        &self.headers
    }

    /// Gets the version of the file.
    ///
    /// # Note
    /// - It is `None` if the file system has no versions, like the local one.
    #[must_use]
    pub fn version(&self) -> Option<&FileVersion> {
        self.version.as_ref()
    }
}
