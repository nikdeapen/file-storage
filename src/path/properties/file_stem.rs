use crate::FilePath;

impl FilePath {
    //! File Stem

    /// Gets the file name without its extension.
    ///
    /// # Note
    /// - It is the part of `file_name` before `dot_extension`.
    /// - A leading `.` counts as an extension, so `.gitignore` has an empty stem.
    #[must_use]
    pub fn file_stem(&self) -> &str {
        let name: &str = self.file_name();
        match name.rfind('.') {
            Some(pos) => &name[..pos],
            None => name,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{FilePath, StoragePath};

    fn file(path: &str) -> FilePath {
        StoragePath::parse(path).unwrap().into_file().unwrap()
    }

    #[test]
    fn file_stem() {
        assert_eq!(file("/file.txt").file_stem(), "file");
        assert_eq!(file("/archive.tar.gz").file_stem(), "archive.tar");
        assert_eq!(file("/no_extension").file_stem(), "no_extension");
        assert_eq!(file("/.gitignore").file_stem(), "");
        assert_eq!(file("/trailing.").file_stem(), "trailing");
    }
}
