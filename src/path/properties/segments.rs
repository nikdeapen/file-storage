use crate::StoragePath;
use std::iter::FusedIterator;
use std::str::Split;

impl StoragePath {
    //! Segments

    /// Iterates over the non-empty segments of the relative path.
    ///
    /// # Note
    /// - A base path has no segments.
    /// - A trailing separator or repeated separators produce no empty segments.
    ///
    /// # Example
    /// ```
    /// use file_storage::StoragePath;
    ///
    /// let path = StoragePath::parse("/a/b/file.txt")?;
    /// let segments: Vec<&str> = path.segments().collect();
    /// assert_eq!(segments, ["a", "b", "file.txt"]);
    /// # Ok::<(), std::io::Error>(())
    /// ```
    pub fn segments(&self) -> Segments<'_> {
        Segments {
            inner: self.relative_path().split(self.file_separator()),
        }
    }
}

/// An iterator over the segments of a [StoragePath].
#[must_use]
#[derive(Clone, Debug)]
pub struct Segments<'a> {
    inner: Split<'a, char>,
}

impl<'a> Iterator for Segments<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.find(|segment| !segment.is_empty())
    }
}

impl DoubleEndedIterator for Segments<'_> {
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner.rfind(|segment| !segment.is_empty())
    }
}

impl FusedIterator for Segments<'_> {}

#[cfg(test)]
mod tests {
    use crate::StoragePath;

    #[test]
    fn segments_unix() {
        let root: StoragePath = StoragePath::unix_root();
        assert_eq!(root.segments().collect::<Vec<_>>(), Vec::<&str>::new());

        let file: StoragePath = "/a/b/file.txt".parse().unwrap();
        assert_eq!(file.segments().collect::<Vec<_>>(), ["a", "b", "file.txt"]);
        assert_eq!(
            file.segments().rev().collect::<Vec<_>>(),
            ["file.txt", "b", "a"]
        );

        let folder: StoragePath = "/a//b/".parse().unwrap();
        assert_eq!(folder.segments().collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn segments_windows() {
        let path: StoragePath = "C:\\a\\b\\file.txt".parse().unwrap();
        assert_eq!(path.segments().collect::<Vec<_>>(), ["a", "b", "file.txt"]);

        let root: StoragePath = "C:\\".parse().unwrap();
        assert!(root.segments().next().is_none());
    }

    #[cfg(feature = "r2")]
    #[test]
    fn segments_r2() {
        let path: StoragePath = "https://account.r2.cloudflarestorage.com/bucket/a/b.txt"
            .parse()
            .unwrap();
        assert_eq!(path.segments().collect::<Vec<_>>(), ["a", "b.txt"]);
    }
}
