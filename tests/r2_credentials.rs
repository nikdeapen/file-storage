//! Tests setting the credentials of an R2 account. It needs R2 credentials and `--ignored`.
#![cfg(feature = "r2")]

use chrono::Utc;
use file_storage::{r2, FilePath, StoragePath};
use std::error::Error;
use uuid::Uuid;

/// Gets the environment variable with the `name`.
fn env(name: &str) -> Result<String, Box<dyn Error>> {
    std::env::var(name).map_err(|_| format!("set {} to run the R2 tests", name).into())
}

#[test]
#[ignore]
fn set_credentials() -> Result<(), Box<dyn Error>> {
    let account: String = env("FILE_STORAGE_R2_ACCOUNT")?;
    let bucket: String = env("FILE_STORAGE_R2_BUCKET")?;
    // The random id keeps runs that start in the same second apart, like two CI runs.
    let time: String = Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let name: String = format!("{}-credentials-{}.file", time, Uuid::new_v4());
    let path: String = format!(
        "https://{}.r2.cloudflarestorage.com/{}/{}",
        account, bucket, name
    );
    let file: FilePath = StoragePath::parse(path)?.into_file()?;

    // The default AWS credentials work.
    assert!(!file.exists()?);

    // Credentials set for the account replace the default ones.
    r2::set_credentials(&account, "wrong", "wrong");
    assert!(file.exists().is_err());

    // Setting them again replaces them.
    let access_key_id: String = env("AWS_ACCESS_KEY_ID")?;
    let secret_access_key: String = env("AWS_SECRET_ACCESS_KEY")?;
    r2::set_credentials(&account, &access_key_id, &secret_access_key);
    file.write_data("data")?;
    assert_eq!(file.read_as_string()?, "data");

    file.delete()?;
    Ok(())
}
