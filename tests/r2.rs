//! Tests the operations on Cloudflare R2. They need R2 credentials and `--ignored`.

#[allow(dead_code)]
mod file_util;
#[allow(dead_code)]
mod folder_util;

#[cfg(feature = "r2")]
mod tests {
    use crate::{file_util, folder_util};
    use chrono::Utc;
    use file_storage::{FilePath, FolderPath, Reason, StoragePath, WriteOp};
    use std::error::Error;
    use std::io::Write;
    use uuid::Uuid;

    /// Creates a new folder for one run of the test with the `name`.
    ///
    /// # Note
    /// - The account and bucket come from `FILE_STORAGE_R2_ACCOUNT` and `FILE_STORAGE_R2_BUCKET`.
    /// - The random id keeps runs that start in the same second apart, like two CI runs.
    fn test_folder(name: &str) -> Result<FolderPath, Box<dyn Error>> {
        let account: String = std::env::var("FILE_STORAGE_R2_ACCOUNT")
            .map_err(|_| "set FILE_STORAGE_R2_ACCOUNT to run the R2 tests")?;
        let bucket: String = std::env::var("FILE_STORAGE_R2_BUCKET")
            .map_err(|_| "set FILE_STORAGE_R2_BUCKET to run the R2 tests")?;
        let folder: String = format!("https://{}.r2.cloudflarestorage.com/{}/", account, bucket);
        let time: String = Utc::now().format("%Y%m%d-%H%M%S").to_string();
        let run: String = format!("{}-{}-{}", time, name, Uuid::new_v4());
        Ok(StoragePath::parse(folder)?.with_appended(run).make_folder())
    }

    #[test]
    #[ignore]
    fn file() -> Result<(), Box<dyn Error>> {
        let folder: FolderPath = test_folder("file")?;
        let file: FilePath = folder.clone_append("test.file").to_file()?;

        file_util::test_file(&file, false)?;

        folder.delete_files()?;
        Ok(())
    }

    #[test]
    #[ignore]
    fn a_missing_bucket_is_an_error() -> Result<(), Box<dyn Error>> {
        let account: String = std::env::var("FILE_STORAGE_R2_ACCOUNT")
            .map_err(|_| "set FILE_STORAGE_R2_ACCOUNT to run the R2 tests")?;
        let path: String = format!(
            "https://{}.r2.cloudflarestorage.com/file-storage-no-such-bucket/test.file",
            account
        );
        let file: FilePath = StoragePath::parse(path)?.to_file()?;

        // A HEAD cannot tell a missing bucket from a missing file.
        assert!(!file.exists()?);
        let message: String = file.read_as_vec_if_exists().unwrap_err().to_string();
        assert!(message.contains("the bucket does not exist"), "{}", message);
        Ok(())
    }

    #[test]
    #[ignore]
    fn large_write() -> Result<(), Box<dyn Error>> {
        let folder: FolderPath = test_folder("large-write")?;
        let file: FilePath = folder.clone_append("large.file").to_file()?;

        // This spans three parts. The prime period shows a part that is missing or out of order.
        let data: Vec<u8> = (0..11 * 1024 * 1024).map(|i| (i % 251) as u8).collect();
        let mut write: WriteOp = file.write()?;
        write.write_all(&data)?;
        write.close()?;
        assert_eq!(file.read_as_vec()?, data);

        folder.delete_files()?;
        Ok(())
    }

    #[test]
    #[ignore]
    fn large_write_with_size_hint() -> Result<(), Box<dyn Error>> {
        let folder: FolderPath = test_folder("large-write-size-hint")?;
        let file: FilePath = folder.clone_append("large.file").to_file()?;

        // The hint makes parts of 6 MiB, so this spans three parts of 6, 6 and 1 MiB.
        let data: Vec<u8> = (0..13 * 1024 * 1024).map(|i| (i % 251) as u8).collect();
        let mut write: WriteOp = file.write()?.with_size_hint(10_000 * 6 * 1024 * 1024);
        write.write_all(&data)?;
        write.close()?;
        assert_eq!(file.read_as_vec()?, data);

        folder.delete_files()?;
        Ok(())
    }

    #[test]
    #[ignore]
    fn copy_within_r2_encodes_the_name() -> Result<(), Box<dyn Error>> {
        let folder: FolderPath = test_folder("copy-name")?;
        let file: FilePath = folder.clone_append("a b+c%d?é.file").to_file()?;
        let target: FilePath = folder.clone_append("copy.file").to_file()?;

        // R2 finds the file by its URL-encoded name. A wrong encoding names another file.
        file.write_data("data")?;
        file.copy_to(&target)?;
        assert_eq!(target.read_as_string()?, "data");

        folder.delete_files()?;
        Ok(())
    }

    #[test]
    #[ignore]
    fn copy_and_move_between_backends() -> Result<(), Box<dyn Error>> {
        let folder: FolderPath = test_folder("between-backends")?;
        let local: FilePath = FilePath::temp()?;
        let remote: FilePath = folder.clone_append("remote.file").to_file()?;

        local.write_data("data")?;
        local.copy_to(&remote)?;
        assert_eq!(remote.read_as_string()?, "data");

        local.delete()?;
        remote.copy_to(&local)?;
        assert_eq!(local.read_as_string()?, "data");

        // A move between backends is not atomic.
        remote.delete()?;
        let reason: Reason = local.move_to(&remote).unwrap_err().reason();
        assert_eq!(reason, Reason::UnsupportedOperation);
        local.move_to_non_atomic(&remote)?;
        assert!(!local.exists()?);
        assert_eq!(remote.read_as_string()?, "data");

        folder.delete_files()?;
        Ok(())
    }

    #[test]
    #[ignore]
    fn folder() -> Result<(), Box<dyn Error>> {
        let folder: FolderPath = test_folder("folder")?;

        folder_util::list(&folder)?;
        folder_util::list_files(&folder)?;
        folder_util::list_files_with_prefix(&folder)?;
        folder_util::delete_files(&folder)?;

        Ok(())
    }
}
