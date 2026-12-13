use crate::StoragePath;

#[allow(clippy::len_without_is_empty)]
impl StoragePath {
    //! Length

    /// Gets the path length. (in bytes)
    #[must_use]
    pub fn len(&self) -> usize {
        self.as_str().len()
    }
}

#[cfg(test)]
mod tests {
    use crate::StoragePath;

    #[test]
    fn len() {
        let path: StoragePath = StoragePath::new("/你/好", 1, '/');
        assert_eq!(path.len(), 8);
    }
}
