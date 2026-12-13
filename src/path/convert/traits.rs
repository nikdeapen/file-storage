use crate::{Error, FilePath, FolderPath, StoragePath};
use std::borrow::Borrow;
use std::io;
use std::str::FromStr;

impl FromStr for StoragePath {
    type Err = io::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl FromStr for FilePath {
    type Err = io::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        StoragePath::parse(s)?.into_file().map_err(Into::into)
    }
}

impl FromStr for FolderPath {
    type Err = io::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        StoragePath::parse(s)?.into_folder().map_err(Into::into)
    }
}

impl TryFrom<&str> for StoragePath {
    type Error = io::Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl TryFrom<String> for StoragePath {
    type Error = io::Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl TryFrom<&str> for FilePath {
    type Error = io::Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        StoragePath::parse(value)?.into_file().map_err(Into::into)
    }
}

impl TryFrom<String> for FilePath {
    type Error = io::Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        StoragePath::parse(value)?.into_file().map_err(Into::into)
    }
}

impl TryFrom<StoragePath> for FilePath {
    type Error = Error;

    fn try_from(value: StoragePath) -> Result<Self, Self::Error> {
        value.into_file()
    }
}

impl TryFrom<&str> for FolderPath {
    type Error = io::Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        StoragePath::parse(value)?.into_folder().map_err(Into::into)
    }
}

impl TryFrom<String> for FolderPath {
    type Error = io::Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        StoragePath::parse(value)?.into_folder().map_err(Into::into)
    }
}

impl TryFrom<StoragePath> for FolderPath {
    type Error = Error;

    fn try_from(value: StoragePath) -> Result<Self, Self::Error> {
        value.into_folder()
    }
}

impl From<StoragePath> for String {
    fn from(path: StoragePath) -> Self {
        path.into_string()
    }
}

impl From<FilePath> for String {
    fn from(path: FilePath) -> Self {
        path.into_path().into_string()
    }
}

impl From<FolderPath> for String {
    fn from(path: FolderPath) -> Self {
        path.into_path().into_string()
    }
}

impl Borrow<str> for StoragePath {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl Borrow<str> for FilePath {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl Borrow<str> for FolderPath {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl Borrow<StoragePath> for FilePath {
    fn borrow(&self) -> &StoragePath {
        self.path()
    }
}

impl Borrow<StoragePath> for FolderPath {
    fn borrow(&self) -> &StoragePath {
        self.path()
    }
}

#[cfg(test)]
mod tests {
    use crate::{FilePath, FolderPath, StoragePath};
    use std::collections::HashSet;

    #[test]
    fn from_str_and_try_from() {
        let storage: StoragePath = "/a/b.txt".parse().unwrap();
        let file: FilePath = "/a/b.txt".parse().unwrap();
        let folder: FolderPath = "/a/".parse().unwrap();

        assert_eq!(FilePath::try_from(storage.clone()).unwrap(), file);
        assert_eq!(FilePath::try_from("/a/b.txt").unwrap(), file);
        assert_eq!(FilePath::try_from("/a/b.txt".to_string()).unwrap(), file);
        assert!(FilePath::try_from("/a/").is_err());

        assert_eq!(FolderPath::try_from("/a/").unwrap(), folder);
        assert_eq!(FolderPath::try_from("/a/".to_string()).unwrap(), folder);
        assert!(FolderPath::try_from("/a/b.txt").is_err());

        assert_eq!(String::from(storage), "/a/b.txt");
        assert_eq!(String::from(file), "/a/b.txt");
        assert_eq!(String::from(folder), "/a/");
    }

    #[test]
    fn borrow_enables_set_lookups() {
        let file: FilePath = "/a/b.txt".parse().unwrap();
        let mut files: HashSet<FilePath> = HashSet::default();
        files.insert(file.clone());
        assert!(files.contains("/a/b.txt"));
        assert!(files.contains(file.path()));

        let folder: FolderPath = "/a/".parse().unwrap();
        let mut folders: HashSet<FolderPath> = HashSet::default();
        folders.insert(folder.clone());
        assert!(folders.contains("/a/"));
        assert!(folders.contains(folder.path()));
    }
}
