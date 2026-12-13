use crate::{FilePath, FolderPath, StoragePath};
use std::fmt::{Debug, Display, Formatter};

impl Display for StoragePath {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Debug for StoragePath {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(self, f)
    }
}

impl Display for FilePath {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Debug for FilePath {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(self, f)
    }
}

impl Display for FolderPath {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Debug for FolderPath {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(self, f)
    }
}

#[cfg(test)]
mod tests {
    use crate::{FilePath, FolderPath, StoragePath};

    #[test]
    fn debug_matches_display() {
        let path: StoragePath = StoragePath::parse("/folder/file.txt").unwrap();
        assert_eq!(format!("{path:?}"), "/folder/file.txt");

        let file: FilePath = path.into_file().unwrap();
        assert_eq!(format!("{file:?}"), "/folder/file.txt");

        let folder: FolderPath = StoragePath::parse("/folder/")
            .unwrap()
            .into_folder()
            .unwrap();
        assert_eq!(format!("{folder:?}"), "/folder/");
    }
}
