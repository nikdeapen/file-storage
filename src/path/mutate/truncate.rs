use crate::StoragePath;

impl StoragePath {
    //! Truncate

    /// Truncates the path to the `new_len`.
    ///
    /// # Note
    /// - Does nothing if `new_len` is at least the path's length.
    ///
    /// # Panics
    /// - Panics if `new_len` is less than `base_len` or not on a char boundary.
    pub fn truncate(&mut self, new_len: usize) {
        assert!(
            new_len >= self.base_len(),
            "cannot truncate a path below its base length"
        );
        self.path_mut().truncate(new_len);
    }

    /// Truncates the path to the `new_len`.
    ///
    /// # Note
    /// - Does nothing if `new_len` is at least the path's length.
    ///
    /// # Panics
    /// - Panics if `new_len` is less than `base_len` or not on a char boundary.
    pub fn truncated(mut self, new_len: usize) -> Self {
        self.truncate(new_len);
        self
    }
}

#[cfg(test)]
mod tests {
    use crate::StoragePath;

    #[test]
    fn truncate() {
        let path: StoragePath = StoragePath::unix_root().with_appended("folder.txt");

        let path: StoragePath = path.truncated(100);
        assert_eq!(path.as_str(), "/folder.txt");

        let path: StoragePath = path.truncated(7);
        assert_eq!(path.as_str(), "/folder");

        let path: StoragePath = path.truncated(1);
        assert_eq!(path.as_str(), "/");
    }

    #[test]
    #[should_panic]
    fn truncate_below_base_panics() {
        let mut path: StoragePath = StoragePath::unix_root();
        path.truncate(0);
    }
}
