use crate::Operation::List;
use crate::{Backend, Error, FolderPath, Glob, GlobFilter, ListOp};

impl FolderPath {
    //! List

    /// Creates a list operation on the folder.
    ///
    /// # Note
    /// - Only the files and folders directly in the folder are listed. See `list_files`.
    /// - They are sorted by the bytes of their paths. A folder's path ends with its separator.
    /// - A missing folder lists nothing. On S3 a missing bucket is an error.
    /// - The listing ends after its first error.
    /// - On S3 a folder is the start of a key, up to a `/`, that some key shares.
    /// - Local symlinks are followed. A link to a folder is listed as a folder.
    /// - Local entries that are neither files nor folders, such as sockets, are skipped.
    /// - A local name that is not UTF-8 is an error.
    pub fn list(&self) -> Result<ListOp, Error> {
        self.list_with_prefix("")
    }

    /// Creates a list operation on the entries whose paths start with the `prefix`.
    ///
    /// # Note
    /// - The `prefix` is matched to the path after the folder, such as `logs/2026-`.
    /// - Its separators must be the folder's `file_separator`.
    /// - It lists like `list` otherwise.
    pub fn list_with_prefix<S>(&self, prefix: S) -> Result<ListOp, Error>
    where
        S: AsRef<str>,
    {
        let prefix: &str = prefix.as_ref();
        match Backend::of(self.path(), List)? {
            Backend::Local(path) => path.list(prefix).map(ListOp::new),
            #[cfg(feature = "memory")]
            Backend::Memory(path) => path.list(prefix).map(ListOp::new),
            #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
            Backend::S3(path) => path.list(prefix).map(ListOp::new),
        }
    }

    /// Creates a list operation on the entries whose paths match the glob `pattern`.
    ///
    /// # Syntax
    /// - `/` separates path segments on all platforms.
    /// - `*` matches any sequence of characters except `/`.
    /// - `**` matches across path separators.
    /// - `?` matches any single character except `/`.
    /// - `[abc]`, `[a-z]` and `[!a-z]` match character classes.
    /// - `\` escapes the next character.
    ///
    /// # Note
    /// - Any literal prefix before the first wildcard is passed down to the backend.
    /// - Invalid patterns fail with `InvalidInput`.
    pub fn list_with_glob<S>(&self, pattern: S) -> Result<ListOp, Error>
    where
        S: AsRef<str>,
    {
        let glob: Glob = Glob::parse(pattern.as_ref())
            .map_err(|error| Error::from_source(self.clone(), List, error))?;
        let sep: char = self.file_separator();
        let prefix = glob.literal_prefix_for(sep);
        let op: ListOp = self.list_with_prefix(prefix.as_ref())?;
        Ok(op.with_filter(GlobFilter::new(self.as_str().len(), sep, glob)))
    }
}
