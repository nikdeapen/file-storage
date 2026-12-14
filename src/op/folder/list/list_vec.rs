use crate::{Error, FolderEntry, FolderPath, ListOp};

impl FolderPath {
    //! List as Vec

    /// Lists the files and folders directly in the folder as a sorted `Vec`.
    ///
    /// # Note
    /// - See `list` for which entries are listed and how they are sorted.
    pub fn list_as_vec(&self) -> Result<Vec<FolderEntry>, Error> {
        let mut target: Vec<FolderEntry> = Vec::default();
        self.list_to_vec(&mut target)?;
        Ok(target)
    }

    /// Lists the entries matching the `prefix` as a sorted `Vec`.
    ///
    /// # Note
    /// - See `list_with_prefix` for which entries are listed and how they are sorted.
    pub fn list_with_prefix_as_vec<S>(&self, prefix: S) -> Result<Vec<FolderEntry>, Error>
    where
        S: AsRef<str>,
    {
        let mut target: Vec<FolderEntry> = Vec::default();
        self.list_with_prefix_to_vec(prefix, &mut target)?;
        Ok(target)
    }

    /// Lists the entries matching the glob `pattern` as a sorted `Vec`.
    ///
    /// # Note
    /// - See `list_with_glob` for pattern syntax and sorting.
    pub fn list_with_glob_as_vec<S>(&self, pattern: S) -> Result<Vec<FolderEntry>, Error>
    where
        S: AsRef<str>,
    {
        let mut target: Vec<FolderEntry> = Vec::default();
        self.list_with_glob_to_vec(pattern, &mut target)?;
        Ok(target)
    }

    /// Lists the files and folders directly in the folder to the end of the `target` `Vec`.
    ///
    /// # Note
    /// - It returns the number of entries listed.
    /// - Only the listed entries are sorted, not the whole `target`. See `list`.
    /// - On error the `target` is left as it was.
    pub fn list_to_vec(&self, target: &mut Vec<FolderEntry>) -> Result<usize, Error> {
        Self::append_entries(self.list()?, target)
    }

    /// Lists the entries matching the `prefix` to the end of the `target` `Vec`.
    ///
    /// # Note
    /// - It returns the number of entries listed.
    /// - Only the listed entries are sorted, not the whole `target`. See `list_with_prefix`.
    /// - On error the `target` is left as it was.
    pub fn list_with_prefix_to_vec<S>(
        &self,
        prefix: S,
        target: &mut Vec<FolderEntry>,
    ) -> Result<usize, Error>
    where
        S: AsRef<str>,
    {
        Self::append_entries(self.list_with_prefix(prefix)?, target)
    }

    /// Lists the entries matching the glob `pattern` to the end of the `target` `Vec`.
    ///
    /// # Note
    /// - It returns the number of entries listed.
    /// - Only the listed entries are sorted, not the whole `target`. See `list_with_glob`.
    /// - On error the `target` is left as it was.
    pub fn list_with_glob_to_vec<S>(
        &self,
        pattern: S,
        target: &mut Vec<FolderEntry>,
    ) -> Result<usize, Error>
    where
        S: AsRef<str>,
    {
        Self::append_entries(self.list_with_glob(pattern)?, target)
    }

    /// Appends the `entries` to the `target`.
    ///
    /// # Note
    /// - It returns the number of entries appended.
    /// - On error the `target` is cut back to its original length.
    fn append_entries(entries: ListOp, target: &mut Vec<FolderEntry>) -> Result<usize, Error> {
        let original_len: usize = target.len();
        for entry in entries {
            match entry {
                Ok(entry) => target.push(entry),
                Err(error) => {
                    target.truncate(original_len);
                    return Err(error);
                }
            }
        }
        Ok(target.len() - original_len)
    }
}
