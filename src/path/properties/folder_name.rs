use crate::FolderPath;

impl FolderPath {
    //! Folder Name

    /// Gets the name of the folder, without its trailing file separator.
    ///
    /// # Note
    /// - It is `None` if the folder equals its base path.
    #[must_use]
    pub fn folder_name(&self) -> Option<&str> {
        let relative: &str = self.relative_path();
        if relative.is_empty() {
            return None;
        }
        let sep: char = self.file_separator();
        let trimmed: &str = relative.strip_suffix(sep).unwrap_or(relative);
        let name: &str = match trimmed.rfind(sep) {
            Some(pos) => &trimmed[pos + sep.len_utf8()..],
            None => trimmed,
        };
        Some(name)
    }
}

#[cfg(test)]
mod tests {
    use crate::{FolderPath, StoragePath};

    fn folder(path: &str) -> FolderPath {
        StoragePath::parse(path).unwrap().into_folder().unwrap()
    }

    #[test]
    fn folder_name() {
        assert_eq!(folder("/").folder_name(), None);
        assert_eq!(folder("/folder/").folder_name(), Some("folder"));
        assert_eq!(folder("/a/b/c/").folder_name(), Some("c"));
        assert_eq!(folder("C:\\").folder_name(), None);
        assert_eq!(folder("C:\\a\\b\\").folder_name(), Some("b"));
    }
}
