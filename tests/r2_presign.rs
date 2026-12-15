//! Tests presigning files on Cloudflare R2. Presigning only signs, so it needs no network.
#![cfg(feature = "r2")]

use file_storage::{r2, Error, FilePath, Operation, StoragePath};
use std::time::Duration;

/// The fake account of the tests.
const ACCOUNT: &str = "presign0test0account";

/// Creates a file on the fake account with signing credentials.
fn file() -> FilePath {
    r2::set_credentials(ACCOUNT, "test-key-id", "test-secret");
    let path: String = format!(
        "https://{}.r2.cloudflarestorage.com/bucket/a/b.txt",
        ACCOUNT
    );
    StoragePath::parse(path).unwrap().into_file().unwrap()
}

#[test]
fn presign_read() -> Result<(), Error> {
    let url: String = file().presign_read(Duration::from_secs(3600))?;
    let start: String = format!(
        "https://bucket.{}.r2.cloudflarestorage.com/a/b.txt?",
        ACCOUNT
    );
    assert!(url.starts_with(&start), "url={}", url);
    for expected in [
        "X-Amz-Expires=3600",
        "X-Amz-Credential=test-key-id%2F",
        "X-Amz-Signature=",
    ] {
        assert!(url.contains(expected), "expected={} url={}", expected, url);
    }
    Ok(())
}

#[test]
fn presign_read_over_a_week() {
    let week: Duration = Duration::from_secs(7 * 24 * 60 * 60);
    let error: Error = file()
        .presign_read(week + Duration::from_secs(1))
        .unwrap_err();
    assert_eq!(error.operation(), Operation::Presign);
}
