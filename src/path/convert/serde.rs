use crate::{FilePath, FolderPath, StoragePath};
use serde::de::{Error as DeError, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt::Formatter;

impl Serialize for StoragePath {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl Serialize for FilePath {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl Serialize for FolderPath {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

/// Deserializes a [StoragePath] from a string.
struct StoragePathVisitor;

impl Visitor<'_> for StoragePathVisitor {
    type Value = StoragePath;

    fn expecting(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str("a storage path string")
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: DeError,
    {
        StoragePath::parse(value).map_err(E::custom)
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E>
    where
        E: DeError,
    {
        StoragePath::parse(value).map_err(E::custom)
    }
}

impl<'de> Deserialize<'de> for StoragePath {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_str(StoragePathVisitor)
    }
}

impl<'de> Deserialize<'de> for FilePath {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        StoragePath::deserialize(deserializer)?
            .into_file()
            .map_err(D::Error::custom)
    }
}

impl<'de> Deserialize<'de> for FolderPath {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        StoragePath::deserialize(deserializer)?
            .into_folder()
            .map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use crate::{FilePath, FolderPath, StoragePath};

    #[test]
    fn round_trip_json() {
        let storage: StoragePath = "/folder/file.txt".parse().unwrap();
        let json: String = serde_json::to_string(&storage).unwrap();
        assert_eq!(json, "\"/folder/file.txt\"");
        let parsed: StoragePath = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, storage);

        let file: FilePath = storage.into_file().unwrap();
        let file_json: String = serde_json::to_string(&file).unwrap();
        assert_eq!(serde_json::from_str::<FilePath>(&file_json).unwrap(), file);

        let folder: FolderPath = "C:\\folder\\".parse().unwrap();
        let folder_json: String = serde_json::to_string(&folder).unwrap();
        assert_eq!(
            serde_json::from_str::<FolderPath>(&folder_json).unwrap(),
            folder
        );
    }

    #[test]
    fn deserialize_rejects_invalid_paths() {
        assert!(serde_json::from_str::<StoragePath>("\"relative\"").is_err());
        assert!(serde_json::from_str::<FilePath>("\"/folder/\"").is_err());
        assert!(serde_json::from_str::<FolderPath>("\"/file.txt\"").is_err());
    }
}
