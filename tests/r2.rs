//! Tests the operations on Cloudflare R2. They need R2 credentials and `--ignored`.
#![cfg(feature = "r2")]

#[allow(dead_code)]
mod cloud_util;
#[allow(dead_code)]
mod file_util;
#[allow(dead_code)]
mod folder_util;

use chrono::Utc;
use file_storage::{FilePath, FolderPath, StoragePath};
use std::error::Error;
use uuid::Uuid;

/// Gets the environment variable with the `name`.
fn env(name: &str) -> Result<String, Box<dyn Error>> {
    std::env::var(name).map_err(|_| format!("set {} to run the R2 tests", name).into())
}

/// Creates a new folder for one run of the test with the `name`.
///
/// # Note
/// - The account and bucket come from `FILE_STORAGE_R2_ACCOUNT` and `FILE_STORAGE_R2_BUCKET`.
/// - The random id keeps runs that start in the same second apart, like two CI runs.
fn test_folder(name: &str) -> Result<FolderPath, Box<dyn Error>> {
    let account: String = env("FILE_STORAGE_R2_ACCOUNT")?;
    let bucket: String = env("FILE_STORAGE_R2_BUCKET")?;
    let folder: String = format!("https://{}.r2.cloudflarestorage.com/{}/", account, bucket);
    let time: String = Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let run: String = format!("{}-{}-{}", time, name, Uuid::new_v4());
    Ok(StoragePath::parse(folder)?.with_appended(run).make_folder())
}

#[test]
#[ignore]
fn file() -> Result<(), Box<dyn Error>> {
    let folder: FolderPath = test_folder("file")?;
    let file: FilePath = folder.clone_append("test.file").into_file()?;

    file_util::test_file(&file, false, false)?;

    folder.delete_files()?;
    Ok(())
}

#[test]
#[ignore]
fn a_missing_bucket_is_an_error() -> Result<(), Box<dyn Error>> {
    let account: String = env("FILE_STORAGE_R2_ACCOUNT")?;
    let path: String = format!(
        "https://{}.r2.cloudflarestorage.com/file-storage-no-such-bucket/test.file",
        account
    );
    let file: FilePath = StoragePath::parse(path)?.into_file()?;

    // A HEAD cannot tell a missing bucket from a missing file.
    assert!(!file.exists()?);
    let message: String = file.read_as_vec_if_exists().unwrap_err().to_string();
    assert!(message.contains("the bucket does not exist"), "{}", message);
    Ok(())
}

#[test]
#[ignore]
fn large_write() -> Result<(), Box<dyn Error>> {
    cloud_util::large_write(&test_folder("large-write")?)
}

#[test]
#[ignore]
fn large_write_with_size_hint() -> Result<(), Box<dyn Error>> {
    cloud_util::large_write_with_size_hint(&test_folder("large-write-size-hint")?)
}

#[test]
#[ignore]
fn copy_encodes_the_name() -> Result<(), Box<dyn Error>> {
    cloud_util::copy_encodes_the_name(&test_folder("copy-name")?)
}

#[test]
#[ignore]
fn copy_and_move_between_backends() -> Result<(), Box<dyn Error>> {
    cloud_util::copy_and_move_between_backends(&test_folder("between-backends")?)
}

#[test]
#[ignore]
fn aborted_multipart_upload() -> Result<(), Box<dyn Error>> {
    cloud_util::aborted_multipart_upload(&test_folder("aborted-upload")?)
}

#[test]
#[ignore]
fn multi_page_listing() -> Result<(), Box<dyn Error>> {
    cloud_util::multi_page_listing(&test_folder("multi-page")?)
}

#[test]
#[ignore]
fn folder() -> Result<(), Box<dyn Error>> {
    folder_util::test_folder(&test_folder("folder")?)
}
