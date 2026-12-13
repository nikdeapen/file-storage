use crate::StoragePath;

impl StoragePath {
    //! Normalize

    /// Returns a normalized copy of the path with `.` and `..` segments resolved.
    ///
    /// # Note
    /// - Repeated file separators are collapsed.
    /// - A `..` segment at the base path does nothing, so the base path never changes.
    /// - A trailing separator, or a trailing `.` or `..` segment, yields a folder path.
    ///
    /// # Example
    /// ```
    /// use file_storage::StoragePath;
    ///
    /// let path = StoragePath::parse("/a/b/.././c.txt")?;
    /// assert_eq!(path.normalize().as_str(), "/a/c.txt");
    /// # Ok::<(), std::io::Error>(())
    /// ```
    pub fn normalize(&self) -> Self {
        let sep: char = self.file_separator();
        let mut stack: Vec<&str> = Vec::default();
        let mut last_was_dot: bool = false;
        for segment in self.segments() {
            match segment {
                "." => last_was_dot = true,
                ".." => {
                    stack.pop();
                    last_was_dot = true;
                }
                _ => {
                    stack.push(segment);
                    last_was_dot = false;
                }
            }
        }
        let trailing_sep: bool = !stack.is_empty() && (self.is_folder() || last_was_dot);
        let mut result: String = String::with_capacity(self.len());
        result.push_str(self.base_path());
        for (index, segment) in stack.iter().enumerate() {
            if index > 0 {
                result.push(sep);
            }
            result.push_str(segment);
        }
        if trailing_sep {
            result.push(sep);
        }
        Self::new(result, self.base_len(), sep)
    }
}

#[cfg(test)]
mod tests {
    use crate::StoragePath;

    #[test]
    fn normalize_unix() {
        let test_cases: [(&str, &str); 13] = [
            ("/", "/"),
            ("/.", "/"),
            ("/..", "/"),
            ("/a/b/.", "/a/b/"),
            ("/a/b/..", "/a/"),
            ("/a/..", "/"),
            ("/a/b/../c", "/a/c"),
            ("/a/b/../c/", "/a/c/"),
            ("/a/./b/./c.txt", "/a/b/c.txt"),
            ("/a//b///c", "/a/b/c"),
            ("/a//b///", "/a/b/"),
            ("/../../a/b", "/a/b"),
            ("/a/b/../../..", "/"),
        ];
        for (input, expected) in test_cases {
            let path: StoragePath = StoragePath::parse(input).unwrap();
            assert_eq!(path.normalize().as_str(), expected, "{input}");
        }
    }

    #[test]
    fn normalize_windows() {
        let test_cases: [(&str, &str); 4] = [
            ("C:\\a\\b\\..\\c.txt", "C:\\a\\c.txt"),
            ("C:\\a\\..", "C:\\"),
            ("\\\\server\\share\\a\\..\\b\\", "\\\\server\\share\\b\\"),
            ("\\\\?\\C:\\a\\.\\b.txt", "\\\\?\\C:\\a\\b.txt"),
        ];
        for (input, expected) in test_cases {
            let path: StoragePath = StoragePath::parse(input).unwrap();
            assert_eq!(path.normalize().as_str(), expected, "{input}");
        }
    }

    #[cfg(feature = "r2")]
    #[test]
    fn normalize_r2() {
        let root: &str = "https://account.r2.cloudflarestorage.com/bucket/";
        let path: StoragePath = StoragePath::parse(format!("{root}a/b/../c.txt")).unwrap();
        assert_eq!(path.normalize().as_str(), format!("{root}a/c.txt"));
        let at_root: StoragePath = StoragePath::parse(format!("{root}a/..")).unwrap();
        assert_eq!(at_root.normalize().as_str(), root);
    }
}
