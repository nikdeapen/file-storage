use crate::{FolderPath, StoragePath};

impl StoragePath {
    //! Parent

    /// Gets the parent folder of the path.
    ///
    /// # Note
    /// - It is `None` if the path equals its base path.
    #[must_use]
    pub fn parent(&self) -> Option<FolderPath> {
        let relative: &str = self.relative_path();
        if relative.is_empty() {
            return None;
        }
        let sep: char = self.file_separator();
        let trimmed: &str = relative.strip_suffix(sep).unwrap_or(relative);
        let parent_rel_len: usize = match trimmed.rfind(sep) {
            Some(pos) => pos + sep.len_utf8(),
            None => 0,
        };
        let parent_len: usize = self.base_len() + parent_rel_len;
        let path: StoragePath =
            StoragePath::new(&self.as_str()[..parent_len], self.base_len(), sep);
        Some(FolderPath::new(path))
    }
}

#[cfg(test)]
mod tests {
    use crate::{FolderPath, StoragePath};

    #[test]
    fn parent_unix() {
        let test_cases: [(&str, Option<&str>); 5] = [
            ("/", None),
            ("/file.txt", Some("/")),
            ("/folder/", Some("/")),
            ("/a/b/file.txt", Some("/a/b/")),
            ("/a/b/", Some("/a/")),
        ];
        for (input, expected) in test_cases {
            let path: StoragePath = StoragePath::parse(input).unwrap();
            let parent: Option<FolderPath> = path.parent();
            assert_eq!(
                parent.as_deref().map(StoragePath::as_str),
                expected,
                "{input}"
            );
        }
    }

    #[test]
    fn parent_windows() {
        let test_cases: [(&str, Option<&str>); 6] = [
            ("C:\\", None),
            ("C:\\file.txt", Some("C:\\")),
            ("C:\\a\\b\\", Some("C:\\a\\")),
            ("\\\\server\\share\\", None),
            ("\\\\server\\share\\file.txt", Some("\\\\server\\share\\")),
            ("\\\\?\\C:\\a\\b.txt", Some("\\\\?\\C:\\a\\")),
        ];
        for (input, expected) in test_cases {
            let path: StoragePath = StoragePath::parse(input).unwrap();
            let parent: Option<FolderPath> = path.parent();
            assert_eq!(
                parent.as_deref().map(StoragePath::as_str),
                expected,
                "{input}"
            );
        }
    }

    #[cfg(feature = "r2")]
    #[test]
    fn parent_r2() {
        let root: &str = "https://account.r2.cloudflarestorage.com/bucket/";
        let file: StoragePath = StoragePath::parse(format!("{root}a/b.txt")).unwrap();
        assert_eq!(file.parent().unwrap().as_str(), format!("{root}a/"));
        assert_eq!(file.parent().unwrap().parent().unwrap().as_str(), root);
        assert_eq!(file.parent().unwrap().parent().unwrap().parent(), None);
    }
}
