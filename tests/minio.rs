//! Tests the operations on MinIO. They need a MinIO server and `--ignored`.
#![cfg(feature = "minio")]

#[allow(dead_code)]
mod cloud_util;
#[allow(dead_code)]
mod file_util;
#[allow(dead_code)]
mod folder_util;

use chrono::Utc;
use file_storage::{minio, FilePath, FolderPath, StoragePath};
use std::error::Error;
use uuid::Uuid;

/// Gets the environment variable with the `name`.
fn env(name: &str) -> Result<String, Box<dyn Error>> {
    std::env::var(name).map_err(|_| format!("set {} to run the MinIO tests", name).into())
}

/// Registers the MinIO endpoint and credentials from environment variables.
fn configure_endpoint() -> Result<String, Box<dyn Error>> {
    let endpoint: String = env("FILE_STORAGE_MINIO_ENDPOINT")?;
    let endpoint: String = endpoint.trim_end_matches('/').to_string();
    if let (Ok(key), Ok(secret)) = (
        std::env::var("FILE_STORAGE_MINIO_ACCESS_KEY"),
        std::env::var("FILE_STORAGE_MINIO_SECRET_KEY"),
    ) {
        minio::set_credentials(&endpoint, &key, &secret);
    } else {
        minio::register_endpoint(&endpoint);
    }
    if let Ok(region) = std::env::var("FILE_STORAGE_MINIO_REGION") {
        minio::set_region(&endpoint, &region);
    }
    Ok(endpoint)
}

/// Creates a new folder for one run of the test with the `name`.
///
/// # Note
/// - The endpoint and bucket come from `FILE_STORAGE_MINIO_ENDPOINT` and `FILE_STORAGE_MINIO_BUCKET`.
fn test_folder(name: &str) -> Result<FolderPath, Box<dyn Error>> {
    let endpoint: String = configure_endpoint()?;
    let bucket: String = env("FILE_STORAGE_MINIO_BUCKET")?;
    let folder: String = format!("{}/{}/", endpoint, bucket);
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
fn a_missing_bucket_is_an_error() -> Result<(), Box<dyn Error>> {
    let endpoint: String = configure_endpoint()?;
    let path: String = format!(
        "{}/file-storage-no-such-bucket-{}/test.file",
        endpoint,
        Uuid::new_v4()
    );
    let file: FilePath = StoragePath::parse(path)?.into_file()?;

    assert!(!file.exists()?);
    let message: String = file.read_as_vec_if_exists().unwrap_err().to_string();
    assert!(message.contains("the bucket does not exist"), "{}", message);
    Ok(())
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
