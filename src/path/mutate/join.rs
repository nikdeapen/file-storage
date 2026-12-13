use crate::StoragePath;

impl StoragePath {
    //! Join

    /// Joins a `relative` path onto this path.
    ///
    /// # Note
    /// - Leading file separators on `relative` are stripped.
    /// - If this path is a file, a file separator is inserted before `relative`.
    /// - On a Windows path, each `/` in `relative` is turned into `\`.
    /// - Joining an empty string returns a clone of this path.
    ///
    /// # Example
    /// ```
    /// use file_storage::StoragePath;
    ///
    /// let folder = StoragePath::parse("/folder/")?.into_folder()?;
    /// let file = folder.join("sub/file.txt").into_file()?;
    /// assert_eq!(file.as_str(), "/folder/sub/file.txt");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn join<S>(&self, relative: S) -> Self
    where
        S: AsRef<str>,
    {
        let sep: char = self.file_separator();
        let trimmed: &str = if sep == '\\' {
            relative.as_ref().trim_start_matches(['\\', '/'])
        } else {
            relative.as_ref().trim_start_matches(sep)
        };
        if trimmed.is_empty() {
            return self.clone();
        }
        let needs_sep: bool = !self.is_folder();
        let extra: usize = trimmed.len() + usize::from(needs_sep) * sep.len_utf8();
        let mut joined: Self = self.clone_with_extra_capacity(extra);
        if needs_sep {
            joined.append_char(sep);
        }
        joined.append(trimmed);
        joined
    }
}

#[cfg(test)]
mod tests {
    use crate::{FolderPath, StoragePath};

    #[test]
    fn join_unix() {
        let folder: FolderPath = "/folder/".parse().unwrap();
        assert_eq!(folder.join("sub/file.txt").as_str(), "/folder/sub/file.txt");
        assert_eq!(
            folder.join("/sub/file.txt").as_str(),
            "/folder/sub/file.txt"
        );
        assert_eq!(folder.join("sub/").as_str(), "/folder/sub/");
        assert!(folder.join("sub/").is_folder());
        assert_eq!(folder.join("").as_str(), "/folder/");
        assert_eq!(folder.join("///").as_str(), "/folder/");

        let root: FolderPath = FolderPath::unix_root();
        assert_eq!(root.join("file.txt").as_str(), "/file.txt");

        let file: StoragePath = "/folder/sub".parse().unwrap();
        assert_eq!(file.join("file.txt").as_str(), "/folder/sub/file.txt");
    }

    #[test]
    fn join_windows() {
        let folder: FolderPath = "C:\\folder\\".parse().unwrap();
        assert_eq!(
            folder.join("sub/file.txt").as_str(),
            "C:\\folder\\sub\\file.txt"
        );
        assert_eq!(
            folder.join("/\\sub/file.txt").as_str(),
            "C:\\folder\\sub\\file.txt"
        );
        assert_eq!(folder.join("").as_str(), "C:\\folder\\");
    }

    #[cfg(feature = "r2")]
    #[test]
    fn join_r2() {
        let folder: FolderPath = "https://account.r2.cloudflarestorage.com/bucket/"
            .parse()
            .unwrap();
        assert_eq!(
            folder.join("sub/file.txt").as_str(),
            "https://account.r2.cloudflarestorage.com/bucket/sub/file.txt"
        );
    }
}
