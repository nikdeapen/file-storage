use crate::StoragePath;

impl StoragePath {
    //! Relative Path

    /// Gets the relative path (the portion after the base).
    #[must_use]
    pub fn relative_path(&self) -> &str {
        &self.as_str()[self.base_len()..]
    }
}

#[cfg(test)]
mod tests {
    use crate::StoragePath;

    #[test]
    fn relative_path() {
        let path: StoragePath = StoragePath::new("/the/path", 1, '/');
        assert_eq!(path.relative_path(), "the/path");
    }
}
