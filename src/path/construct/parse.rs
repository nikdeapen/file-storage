#[cfg(feature = "memory")]
use crate::MemoryPath;
#[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
use crate::S3Path;
use crate::{Error, StoragePath};
use std::io;

impl StoragePath {
    //! Parse

    /// Parses a path string.
    ///
    /// # Formats
    /// - A Unix path starts with `/`.
    /// - A Windows path starts with a drive like `C:\` or a UNC share like `\\server\share\`.
    /// - A verbatim or device Windows path starts like `\\?\C:\` or `\\.\C:\`.
    /// - A Cloudflare R2 path starts with `https://{account}.r2.cloudflarestorage.com/{bucket}/`.
    /// - A Cloudflare R2 jurisdiction like `eu` goes after the account, as in `{account}.eu.r2`.
    /// - Cloudflare R2 paths need the `r2` feature.
    /// - An AWS S3 path starts with `https://{bucket}.s3.{region}.amazonaws.com/`.
    /// - AWS S3 paths need the `s3` feature.
    /// - A MinIO path starts with `{endpoint}/{bucket}/` on a registered MinIO endpoint.
    /// - MinIO paths need the `minio` feature.
    /// - An in-memory path starts with `memory://{store}/`.
    /// - In-memory paths need the `memory` feature.
    ///
    /// # Errors
    /// - A path in none of these formats fails with `Unsupported`.
    /// - An incomplete Windows path fails with `InvalidInput`.
    /// - So does a bare Windows device like `\\.\COM1`.
    /// - With the `r2`, `s3`, `minio` or `memory` feature, an invalid path for that scheme fails with `InvalidInput`.
    ///
    /// # Example
    /// ```
    /// use file_storage::StoragePath;
    ///
    /// let path = StoragePath::parse("/folder/file.txt")?;
    /// assert_eq!(path.base_path(), "/");
    /// assert_eq!(path.relative_path(), "folder/file.txt");
    /// assert!(path.is_file());
    /// # Ok::<(), std::io::Error>(())
    /// ```
    pub fn parse<S>(path: S) -> Result<Self, io::Error>
    where
        S: AsRef<str> + Into<String>,
    {
        let s: &str = path.as_ref();

        if Self::is_unix_path_str(s) {
            return Ok(Self::new(path, 1, '/'));
        } else if Self::is_windows_path_str(s) {
            return Self::parse_windows(s);
        }

        #[cfg(feature = "memory")]
        if MemoryPath::is_memory_url(s) {
            return Self::parse_memory(path.into());
        }

        #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
        if S3Path::is_s3_url(s) {
            return Self::parse_s3(path.into());
        }

        Err(Error::unknown_file_system(s))
    }

    /// Parses a Windows path.
    ///
    /// # Note
    /// - A UNC share without its last `\` gets one. Windows reads both as the share's root.
    fn parse_windows(s: &str) -> Result<Self, io::Error> {
        let mut path: String = s.chars().map(|c| Self::normal_char(c, '\\')).collect();
        let base_len: usize =
            Self::windows_base_len(&path).ok_or_else(|| Error::invalid_path(s))?;
        if path.len() < base_len {
            path.push('\\');
        }
        Ok(Self::new(path, base_len, '\\'))
    }

    /// Gets the base length of a Windows path.
    ///
    /// # Contract
    /// - The file separators are already `\`.
    ///
    /// # Note
    /// - A UNC base counts the share's last `\`, even when the path leaves it off.
    /// - A UNC path without a server or share has no base.
    fn windows_base_len(path: &str) -> Option<usize> {
        let bytes: &[u8] = path.as_bytes();

        // A drive letter path like `C:\` has its first 3 bytes as the base.
        if bytes.len() >= 3
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && bytes[2] == b'\\'
        {
            return Some(3);
        }

        // A verbatim path like `\\?\C:\` or a device path like `\\.\C:\` has a prefix of 4 bytes.
        let rest: &str = path.strip_prefix("\\\\")?;
        if let Some(rest) = rest
            .strip_prefix("?\\")
            .or_else(|| rest.strip_prefix(".\\"))
        {
            return Self::verbatim_base_len(rest).map(|len| 4 + len);
        }

        // A UNC path like `\\server\share\` has a base up to and including the share's separator.
        Self::unc_base_len(rest).map(|len| 2 + len)
    }

    /// Gets the base length of a UNC `path` after its `\\`.
    fn unc_base_len(path: &str) -> Option<usize> {
        let (server, rest) = path.split_once('\\')?;
        let share: &str = rest.split_once('\\').map_or(rest, |(share, _)| share);
        if server.is_empty() || share.is_empty() {
            return None;
        }
        Some(server.len() + 1 + share.len() + 1)
    }

    /// Gets the base length of a verbatim or device `path` after its `\\?\` or `\\.\`.
    ///
    /// # Note
    /// - The base is the first component and its `\`, like `C:\` or `Volume{...}\`.
    /// - A `UNC` component is followed by a server and share, like `UNC\server\share\`.
    /// - A component without its `\` is a device, like `COM1` or the volume `C:`. It has no base.
    fn verbatim_base_len(path: &str) -> Option<usize> {
        let (component, rest) = path.split_once('\\')?;
        if component.eq_ignore_ascii_case("UNC") {
            return Self::unc_base_len(rest).map(|len| component.len() + 1 + len);
        }
        (!component.is_empty()).then_some(component.len() + 1)
    }

    /// Parses an in-memory path like `memory://{store}/...`.
    ///
    /// # Note
    /// - A store URL without its last `/` gets one. It is the store's root folder.
    #[cfg(feature = "memory")]
    fn parse_memory(mut path: String) -> Result<Self, io::Error> {
        if MemoryPath::base_len(&path).is_none()
            && MemoryPath::base_len(&format!("{path}/")).is_some()
        {
            path.push('/');
        }
        let base_len: usize =
            MemoryPath::base_len(&path).ok_or_else(|| Error::invalid_path(&path))?;
        Ok(Self::new(path, base_len, '/'))
    }

    /// Parses an S3 path, such as on Cloudflare R2, AWS S3 or MinIO.
    ///
    /// # Note
    /// - A bucket URL without its last `/` gets one. It is the bucket's root folder.
    #[cfg(any(feature = "minio", feature = "r2", feature = "s3"))]
    fn parse_s3(mut path: String) -> Result<Self, io::Error> {
        if S3Path::base_len(&path).is_none() && S3Path::base_len(&format!("{path}/")).is_some() {
            path.push('/');
        }
        let base_len: usize = S3Path::base_len(&path).ok_or_else(|| Error::invalid_path(&path))?;
        Ok(Self::new(path, base_len, '/'))
    }
}

#[cfg(test)]
mod tests {
    use crate::StoragePath;
    use std::io;
    use std::io::ErrorKind;

    #[test]
    fn parse_unix() {
        let path: StoragePath = StoragePath::parse("/folder/file.txt").unwrap();
        assert_eq!(path.base_path(), "/");
        assert_eq!(path.relative_path(), "folder/file.txt");
        assert_eq!(path.file_separator(), '/');
        assert!(path.is_file());
    }

    #[test]
    fn parse_unix_keeps_backslashes() {
        let path: StoragePath = StoragePath::parse("/a\\b").unwrap();
        assert_eq!(path.as_str(), "/a\\b");
        assert_eq!(path.relative_path(), "a\\b");
        assert!(path.is_file());
    }

    #[test]
    fn parse_drive_letter() {
        let path: StoragePath = StoragePath::parse("C:\\folder\\file.txt").unwrap();
        assert_eq!(path.as_str(), "C:\\folder\\file.txt");
        assert_eq!(path.base_path(), "C:\\");
        assert_eq!(path.relative_path(), "folder\\file.txt");
        assert_eq!(path.file_separator(), '\\');
        assert!(path.is_file());
    }

    #[test]
    fn parse_drive_letter_normalizes_separators() {
        let path: StoragePath = StoragePath::parse("C:/folder/file.txt").unwrap();
        assert_eq!(path.as_str(), "C:\\folder\\file.txt");
        assert_eq!(path.base_path(), "C:\\");
        assert_eq!(path.file_separator(), '\\');
    }

    #[test]
    fn parse_drive_letter_mixed_separators() {
        let path: StoragePath = StoragePath::parse("C:\\folder/file.txt").unwrap();
        assert_eq!(path.as_str(), "C:\\folder\\file.txt");
    }

    #[test]
    fn parse_drive_letter_folder() {
        let path: StoragePath = StoragePath::parse("C:\\folder\\").unwrap();
        assert!(path.is_folder());
    }

    #[test]
    fn parse_drive_letter_root() {
        let path: StoragePath = StoragePath::parse("C:\\").unwrap();
        assert_eq!(path.base_path(), "C:\\");
        assert_eq!(path.relative_path(), "");
        assert!(path.is_folder());
    }

    #[test]
    fn parse_unc_path() {
        let path: StoragePath = StoragePath::parse("\\\\server\\share\\file.txt").unwrap();
        assert_eq!(path.base_path(), "\\\\server\\share\\");
        assert_eq!(path.relative_path(), "file.txt");
        assert_eq!(path.file_separator(), '\\');
        assert!(path.is_file());
    }

    #[test]
    fn parse_unc_folder() {
        let path: StoragePath = StoragePath::parse("\\\\server\\share\\folder\\").unwrap();
        assert_eq!(path.base_path(), "\\\\server\\share\\");
        assert_eq!(path.relative_path(), "folder\\");
        assert!(path.is_folder());
    }

    #[test]
    fn parse_unc_root() {
        let path: StoragePath = StoragePath::parse("\\\\server\\share\\").unwrap();
        assert_eq!(path.base_path(), "\\\\server\\share\\");
        assert_eq!(path.relative_path(), "");
        assert!(path.is_folder());
    }

    #[test]
    fn parse_unc_share_without_separator() {
        let path: StoragePath = StoragePath::parse("\\\\server\\share").unwrap();
        assert_eq!(path.as_str(), "\\\\server\\share\\");
        assert_eq!(path.base_path(), "\\\\server\\share\\");
        assert_eq!(path.relative_path(), "");
        assert!(path.is_folder());

        let file: StoragePath = path.with_appended("file.txt");
        assert_eq!(file.as_str(), "\\\\server\\share\\file.txt");
        assert_eq!(file.relative_path(), "file.txt");
    }

    #[test]
    fn parse_unc_without_server_or_share_is_err() {
        for path in [
            "\\\\server",
            "\\\\server\\",
            "\\\\server\\\\file.txt",
            "\\\\/share\\file.txt",
            "\\\\\\share\\file.txt",
        ] {
            let error: io::Error = StoragePath::parse(path).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidInput, "{path}");
        }
    }

    #[test]
    fn parse_verbatim_and_device_paths() {
        let volume: &str = "\\\\?\\Volume{b75e2c83-0000-0000-0000-602f00000000}\\";
        let test_cases: [(&str, (&str, &str)); 7] = [
            (
                "\\\\?\\C:\\file.txt",
                ("\\\\?\\C:\\file.txt", "\\\\?\\C:\\"),
            ),
            (
                "\\\\?\\C:/a/file.txt",
                ("\\\\?\\C:\\a\\file.txt", "\\\\?\\C:\\"),
            ),
            (
                "\\\\.\\C:\\file.txt",
                ("\\\\.\\C:\\file.txt", "\\\\.\\C:\\"),
            ),
            (
                "\\\\?\\UNC\\server\\share\\file.txt",
                (
                    "\\\\?\\UNC\\server\\share\\file.txt",
                    "\\\\?\\UNC\\server\\share\\",
                ),
            ),
            (
                "\\\\?\\unc\\server\\share",
                ("\\\\?\\unc\\server\\share\\", "\\\\?\\unc\\server\\share\\"),
            ),
            (
                "\\\\.\\UNC\\server\\share\\file.txt",
                (
                    "\\\\.\\UNC\\server\\share\\file.txt",
                    "\\\\.\\UNC\\server\\share\\",
                ),
            ),
            (
                "\\\\?\\Volume{b75e2c83-0000-0000-0000-602f00000000}\\file.txt",
                (
                    "\\\\?\\Volume{b75e2c83-0000-0000-0000-602f00000000}\\file.txt",
                    volume,
                ),
            ),
        ];
        for (input, (path, base_path)) in test_cases {
            let result: StoragePath = StoragePath::parse(input).unwrap();
            assert_eq!(result.as_str(), path, "{input}");
            assert_eq!(result.base_path(), base_path, "{input}");
            assert_eq!(result.file_separator(), '\\', "{input}");
        }
    }

    #[test]
    fn parse_devices_and_incomplete_verbatim_paths_are_err() {
        for path in [
            "\\\\.\\COM1",
            "\\\\./PhysicalDrive0",
            "\\\\?\\C:",
            "\\\\?\\\\file.txt",
            "\\\\?\\UNC\\server",
            "\\\\?\\UNC\\\\share\\file.txt",
        ] {
            let error: io::Error = StoragePath::parse(path).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidInput, "{path}");
        }
    }

    #[test]
    fn parse_unknown_file_system() {
        for path in [
            "",
            "not_a_path",
            "C:",
            "C:file.txt",
            "\\folder",
            "https://example.com/bucket/",
        ] {
            let error: io::Error = StoragePath::parse(path).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Unsupported, "{path}");
        }
    }

    #[cfg(feature = "r2")]
    #[test]
    fn parse_r2() {
        let path: StoragePath =
            StoragePath::parse("https://account.r2.cloudflarestorage.com/bucket/folder/file.txt")
                .unwrap();
        assert_eq!(
            path.base_path(),
            "https://account.r2.cloudflarestorage.com/bucket/"
        );
        assert_eq!(path.relative_path(), "folder/file.txt");
        assert_eq!(path.file_separator(), '/');
        assert!(path.is_file());
    }

    #[cfg(feature = "r2")]
    #[test]
    fn parse_r2_jurisdiction() {
        let path: StoragePath =
            StoragePath::parse("https://account.eu.r2.cloudflarestorage.com/bucket/file.txt")
                .unwrap();
        assert_eq!(
            path.base_path(),
            "https://account.eu.r2.cloudflarestorage.com/bucket/"
        );
        assert_eq!(path.relative_path(), "file.txt");
    }

    #[cfg(feature = "r2")]
    #[test]
    fn parse_r2_bucket_without_slash() {
        let path: StoragePath =
            StoragePath::parse("https://account.r2.cloudflarestorage.com/bucket").unwrap();
        assert_eq!(
            path.as_str(),
            "https://account.r2.cloudflarestorage.com/bucket/"
        );
        assert_eq!(path.base_path(), path.as_str());
        assert!(path.is_folder());

        let file: StoragePath = path.with_appended("file.txt");
        assert_eq!(file.relative_path(), "file.txt");
    }

    #[cfg(feature = "r2")]
    #[test]
    fn parse_r2_invalid_is_invalid_input() {
        for path in [
            "https://account.r2.cloudflarestorage.com/Bucket/",
            "https://account.r2.cloudflarestorage.com/Bucket",
            "https://account.r2.cloudflarestorage.com//",
            "https://account.r2.cloudflarestorage.com",
            "https://.r2.cloudflarestorage.com/bucket/",
            "https://account.eu.x.r2.cloudflarestorage.com/bucket/",
            "http://account.r2.cloudflarestorage.com/bucket/",
            "https://account.r2.cloudflarestorage.com:443/bucket/",
            "https://account.r2.cloudflarestorage.com?x",
            "https://account.r2.cloudflarestorage.com/ab/",
            "https://account.r2.cloudflarestorage.com/-bucket/",
            "https://account.r2.cloudflarestorage.com/bucket-/",
        ] {
            let error: io::Error = StoragePath::parse(path).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidInput, "{path}");
        }
    }

    #[cfg(not(feature = "r2"))]
    #[test]
    fn parse_r2_without_feature_is_unsupported() {
        let path: &str = "https://account.r2.cloudflarestorage.com/bucket/file.txt";
        let error: io::Error = StoragePath::parse(path).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Unsupported);
    }

    #[cfg(feature = "s3")]
    #[test]
    fn parse_aws() {
        let path: StoragePath =
            StoragePath::parse("https://bucket.s3.us-east-1.amazonaws.com/folder/file.txt")
                .unwrap();
        assert_eq!(
            path.base_path(),
            "https://bucket.s3.us-east-1.amazonaws.com/"
        );
        assert_eq!(path.relative_path(), "folder/file.txt");
        assert_eq!(path.file_separator(), '/');
        assert!(path.is_file());
    }

    #[cfg(feature = "s3")]
    #[test]
    fn parse_aws_bucket_without_slash() {
        let path: StoragePath =
            StoragePath::parse("https://bucket.s3.us-east-1.amazonaws.com").unwrap();
        assert_eq!(path.as_str(), "https://bucket.s3.us-east-1.amazonaws.com/");
        assert_eq!(path.base_path(), path.as_str());
        assert!(path.is_folder());
    }

    #[cfg(feature = "s3")]
    #[test]
    fn parse_aws_invalid_is_invalid_input() {
        for path in [
            "https://Bucket.s3.us-east-1.amazonaws.com/",
            "https://bucket.s3.amazonaws.com/",
            "https://s3.us-east-1.amazonaws.com/bucket/",
            "http://bucket.s3.us-east-1.amazonaws.com/",
            "https://bucket.s3.us-east-1.amazonaws.com:443/",
            "https://bucket.s3.us-east-1.amazonaws.com?x",
            "https://ab.s3.us-east-1.amazonaws.com/",
            "https://-bucket.s3.us-east-1.amazonaws.com/",
            "https://bucket-.s3.us-east-1.amazonaws.com/",
        ] {
            let error: io::Error = StoragePath::parse(path).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidInput, "{path}");
        }
    }

    #[cfg(not(feature = "s3"))]
    #[test]
    fn parse_aws_without_feature_is_unsupported() {
        let path: &str = "https://bucket.s3.us-east-1.amazonaws.com/file.txt";
        let error: io::Error = StoragePath::parse(path).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Unsupported);
    }

    #[cfg(feature = "memory")]
    #[test]
    fn parse_memory() {
        let path: StoragePath = StoragePath::parse("memory://test-store/folder/file.txt").unwrap();
        assert_eq!(path.base_path(), "memory://test-store/");
        assert_eq!(path.relative_path(), "folder/file.txt");
        assert_eq!(path.file_separator(), '/');
        assert!(path.is_file());
    }

    #[cfg(feature = "memory")]
    #[test]
    fn parse_memory_store_without_slash() {
        let path: StoragePath = StoragePath::parse("memory://test_store.1").unwrap();
        assert_eq!(path.as_str(), "memory://test_store.1/");
        assert_eq!(path.base_path(), "memory://test_store.1/");
        assert_eq!(path.relative_path(), "");
        assert!(path.is_folder());
    }

    #[cfg(feature = "memory")]
    #[test]
    fn parse_memory_invalid_is_invalid_input() {
        for path in [
            "memory://",
            "memory:///",
            "memory:///file.txt",
            "memory://./file.txt",
            "memory://../file.txt",
            "memory://bad name/file.txt",
            "memory://store?x",
            "memory://store#x",
            "memory://store:80/file.txt",
        ] {
            let error: io::Error = StoragePath::parse(path).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidInput, "{path}");
        }
    }

    #[cfg(not(feature = "memory"))]
    #[test]
    fn parse_memory_without_feature_is_unsupported() {
        let path: &str = "memory://store/file.txt";
        let error: io::Error = StoragePath::parse(path).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Unsupported);
    }

    #[cfg(feature = "minio")]
    #[test]
    fn parse_minio() {
        let endpoint: &str = "http://minio-parse-test.local:9000";
        crate::minio::register_endpoint(endpoint);

        let path: StoragePath =
            StoragePath::parse("http://minio-parse-test.local:9000/bucket/folder/file.txt")
                .unwrap();
        assert_eq!(
            path.base_path(),
            "http://minio-parse-test.local:9000/bucket/"
        );
        assert_eq!(path.relative_path(), "folder/file.txt");
        assert_eq!(path.file_separator(), '/');
        assert!(path.is_file());

        let root: StoragePath =
            StoragePath::parse("http://minio-parse-test.local:9000/bucket").unwrap();
        assert_eq!(root.as_str(), "http://minio-parse-test.local:9000/bucket/");
        assert!(root.is_folder());

        for bad in [
            "http://minio-parse-test.local:9000",
            "http://minio-parse-test.local:9000/",
            "http://minio-parse-test.local:9000/BadBucket/",
            "http://minio-parse-test.local:9000/ab/",
            "http://minio-parse-test.local:9000?x",
        ] {
            let error: io::Error = StoragePath::parse(bad).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidInput, "{bad}");
        }

        crate::minio::unregister_endpoint(endpoint);
        let error: io::Error =
            StoragePath::parse("http://minio-parse-test.local:9000/bucket/file.txt").unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Unsupported);
    }
}
