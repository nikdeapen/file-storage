use crate::StoragePath;

/// A path in the in-memory file system.
#[must_use]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub(crate) struct MemoryPath<'a> {
    pub(in crate::system::memory) path: &'a StoragePath,
    pub(in crate::system::memory) store: &'a str,
    pub(in crate::system::memory) key: &'a str,
}

impl<'a> MemoryPath<'a> {
    //! Constants

    /// The `memory://` path prefix.
    const PREFIX: &'static str = "memory://";
}

impl<'a> MemoryPath<'a> {
    //! Parse

    /// Checks if the `path` starts with the `memory://` scheme.
    ///
    /// # Note
    /// - It only checks the scheme. `parse` can still reject the path.
    pub(crate) fn is_memory_url(path: &str) -> bool {
        path.starts_with(Self::PREFIX)
    }

    /// Gets the base length of the in-memory `path`.
    ///
    /// # Note
    /// - It is `None` if the `path` is not a valid in-memory path.
    pub(crate) fn base_len(path: &str) -> Option<usize> {
        Self::parse_parts(path).map(|(_, key)| path.len() - key.len())
    }

    /// Splits the `path` into its store name and key.
    ///
    /// # Note
    /// - It is `None` if the `path` is not a valid in-memory path.
    fn parse_parts(path: &str) -> Option<(&str, &str)> {
        let rest: &str = path.strip_prefix(Self::PREFIX)?;
        let (store, key) = rest.split_once('/')?;
        Self::is_store_name(store).then_some((store, key))
    }

    /// Checks if the `store` is a valid in-memory store name.
    ///
    /// # Note
    /// - It holds ASCII letters, digits, hyphens, underscores and dots, and is not `.` or `..`.
    fn is_store_name(store: &str) -> bool {
        !store.is_empty()
            && store != "."
            && store != ".."
            && store
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    }
}

impl<'a> MemoryPath<'a> {
    //! Construction

    /// Creates the [MemoryPath].
    ///
    /// # Note
    /// - It is `None` if the `path` is not a valid in-memory path.
    pub(crate) fn new(path: &'a StoragePath) -> Option<Self> {
        Self::parse_parts(path.as_str()).map(|(store, key)| Self { path, store, key })
    }
}
