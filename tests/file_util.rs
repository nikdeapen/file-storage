//! Tests the operations on a file. Each backend's tests run them.

use file_storage::{
    FileMetadata, FilePath, FileVersion, Headers, Operation, ReadOp, Reason, WriteOp,
};
use std::error::Error;
use std::io::{Read, Write};
use std::ops::Bound;

/// A range as its start and end bounds.
type Bounds = (Bound<u64>, Bound<u64>);

/// Tests the operations on the `file`.
pub fn test_file(
    file: &FilePath,
    test_delete_if_exists: bool,
    supports_atomic_move: bool,
) -> Result<(), Box<dyn Error>> {
    exists(file)?;
    metadata(file)?;
    delete(file, test_delete_if_exists)?;
    read(file)?;
    read_string(file)?;
    read_vec(file)?;
    read_range(file)?;
    read_by_version(file)?;
    read_errors(file)?;
    write(file)?;
    write_nothing(file)?;
    write_if_not_exists(file)?;
    write_appears_at_close(file)?;
    write_loses_a_race_at_close(file)?;
    write_data(file)?;
    write_with_headers(file)?;
    write_op_with_headers(file)?;
    overwrite_if_unchanged(file)?;
    copy_to(file)?;
    move_to(file, supports_atomic_move)?;
    Ok(())
}

/// Tests closing a `write` on the `file` without writing anything.
fn write_nothing(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    file.write()?.close()?;
    assert!(file.exists()?);
    assert!(file.read_as_vec()?.is_empty());

    Ok(())
}

/// Tests the `exists` function on the `file`.
fn exists(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    assert!(!file.exists()?);
    file.write_empty()?;
    assert!(file.exists()?);

    Ok(())
}

/// Tests the `metadata` functions on the `file`.
fn metadata(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    assert!(file.metadata_if_exists()?.is_none());
    let reason: Reason = file.metadata().unwrap_err().reason();
    assert_eq!(reason, Reason::FileNotFound);

    let headers: Headers = Headers::new()
        .with_header("Content-Type", "text/plain")
        .with_header("X-Custom", "value");
    file.write_with_headers("data", &headers)?;
    let metadata: FileMetadata = file.metadata()?;
    assert_eq!(metadata.size(), 4);
    assert!(metadata.last_modified().is_some());
    assert_eq!(file.metadata_if_exists()?.as_ref(), Some(&metadata));

    // Local files keep no headers.
    if file.is_local_path() {
        assert!(metadata.headers().is_empty());
    } else {
        assert_eq!(metadata.headers().get("Content-Type"), Some("text/plain"));
        assert_eq!(metadata.headers().get("X-Custom"), Some("value"));
    }

    file.delete()?;
    Ok(())
}

/// Tests the `delete` functions on the `file`.
fn delete(file: &FilePath, delete_if_exists: bool) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    assert!(!file.exists()?);
    file.write_empty()?;
    assert!(file.exists()?);

    file.delete()?;
    assert!(!file.exists()?);

    if delete_if_exists {
        assert!(!file.delete_if_exists()?);
        file.write_empty()?;
        assert!(file.delete_if_exists()?);
        assert!(!file.exists()?);
    }

    Ok(())
}

/// Tests the `read` functions on the `file`.
fn read(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    let s: &str = "Hello, World!";

    assert!(file.read_if_exists()?.is_none());
    file.write_data(s)?;

    let mut read: ReadOp = file.read()?;
    for b in s.as_bytes() {
        let buffer: &mut [u8] = &mut [0u8];
        read.read_exact(buffer)?;
        assert_eq!(*b, buffer[0]);
    }
    assert_eq!(read.read(&mut [0u8])?, 0);

    Ok(())
}

/// Tests the `read_string` functions on the `file`.
fn read_string(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    let s: &str = "Hello, World!";

    file.write_data(s)?;
    assert_eq!(file.read_as_string_if_exists()?.as_deref(), Some(s));

    let mut result: String = String::default();
    file.read_to_string(&mut result)?;
    assert_eq!(result, s);

    let mut result: String = "> ".to_string();
    assert_eq!(file.read_to_string(&mut result)?, s.len());
    assert_eq!(result, format!("> {s}"));

    Ok(())
}

/// Tests the `read_vec` functions on the `file`.
fn read_vec(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    let s: &str = "Hello, World!";

    assert!(file.read_as_vec_if_exists()?.is_none());
    file.write_data(s)?;
    assert_eq!(file.read_as_vec()?, s.as_bytes());

    let mut result: Vec<u8> = Vec::default();
    file.read_to_vec(&mut result)?;
    assert_eq!(result, s.as_bytes());

    let mut result: Vec<u8> = b"> ".to_vec();
    assert_eq!(file.read_to_vec(&mut result)?, s.len());
    assert_eq!(result, format!("> {s}").into_bytes());

    Ok(())
}

/// Tests the `read_range` functions on the `file`.
fn read_range(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    assert!(file.read_range_if_exists(0..5)?.is_none());
    let reason: Reason = file.read_range(0..5).unwrap_err().reason();
    assert_eq!(reason, Reason::FileNotFound);

    // A range stops at the end of the file. HTTP has no empty range, so that is tested too.
    file.write_data("Hello, World!")?;
    let test_cases: [(Bounds, &str); 8] = [
        ((Bound::Unbounded, Bound::Unbounded), "Hello, World!"),
        ((Bound::Included(0), Bound::Excluded(5)), "Hello"),
        ((Bound::Included(7), Bound::Unbounded), "World!"),
        ((Bound::Unbounded, Bound::Included(4)), "Hello"),
        ((Bound::Included(7), Bound::Excluded(100)), "World!"),
        ((Bound::Included(13), Bound::Unbounded), ""),
        ((Bound::Included(20), Bound::Excluded(30)), ""),
        ((Bound::Included(3), Bound::Excluded(3)), ""),
    ];
    for (range, expected) in test_cases {
        let mut result: String = String::default();
        file.read_range(range)?.read_to_string(&mut result)?;
        assert_eq!(result, expected, "{range:?}");
    }

    // A range has the version of the file, so the ranges of one version can be read.
    let version: Option<FileVersion> = file.metadata()?.version().cloned();
    assert_eq!(file.read_range(7..)?.version(), version.as_ref());

    // Ranges on an empty file read nothing and still keep the version when starting at 0.
    file.overwrite_with_headers("", &Headers::new())?;
    let empty_version: Option<FileVersion> = file.metadata()?.version().cloned();
    let mut empty_read: ReadOp = file.read_range(0..5)?;
    assert_eq!(empty_read.version(), empty_version.as_ref());
    let mut result: String = String::default();
    empty_read.read_to_string(&mut result)?;
    assert!(result.is_empty());

    Ok(())
}

/// Reads all of the `read` as a string. It fails if there is no `read`.
fn read_all(read: Option<ReadOp>) -> Result<String, Box<dyn Error>> {
    let mut result: String = String::default();
    read.ok_or("nothing was read")?
        .read_to_string(&mut result)?;
    Ok(result)
}

/// Tests the `read_if_changed` and `read_range_if_unchanged` functions on the `file`.
fn read_by_version(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;
    let stale: FileVersion = FileVersion::new("\"stale\"");

    // Local files have no versions.
    if file.is_local_path() {
        let reason: Reason = file.read_if_changed(&stale).unwrap_err().reason();
        assert_eq!(reason, Reason::UnsupportedOperation);
        let reason: Reason = file
            .read_range_if_unchanged(.., &stale)
            .unwrap_err()
            .reason();
        assert_eq!(reason, Reason::UnsupportedOperation);
        return Ok(());
    }

    // A missing file has changed, but there is nothing to read.
    let reason: Reason = file.read_if_changed(&stale).unwrap_err().reason();
    assert_eq!(reason, Reason::FileNotFound);
    assert!(file.read_range_if_unchanged(.., &stale)?.is_none());

    file.write_data("Hello, World!")?;
    let version: FileVersion = file.metadata()?.version().ok_or("no version")?.clone();

    // An unchanged file reads nothing. A file at another version is read.
    assert!(file.read_if_changed(&version)?.is_none());
    assert_eq!(read_all(file.read_if_changed(&stale)?)?, "Hello, World!");

    // A range is read only while the file is at the version.
    assert_eq!(
        read_all(file.read_if_unchanged(&version)?)?,
        "Hello, World!"
    );
    assert!(file.read_if_unchanged(&stale)?.is_none());
    let range: Option<ReadOp> = file.read_range_if_unchanged(7.., &version)?;
    assert_eq!(read_all(range)?, "World!");
    assert!(file.read_range_if_unchanged(7.., &stale)?.is_none());

    // After a change, the old version reads the new file and its ranges read nothing.
    file.overwrite_with_headers("Changed", &Headers::new())?;
    let read: Option<ReadOp> = file.read_if_changed(&version)?;
    assert_ne!(read.as_ref().and_then(ReadOp::version), Some(&version));
    assert_eq!(read_all(read)?, "Changed");
    assert!(file.read_range_if_unchanged(..3, &version)?.is_none());
    // A range past the new file's end must still report the version mismatch.
    assert!(file.read_range_if_unchanged(10..13, &version)?.is_none());

    Ok(())
}

/// Tests the `read` functions on the `file` when they fail.
fn read_errors(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    // A missing file fails and leaves the target as it was.
    let error: file_storage::Error = file.read().err().ok_or("read found a missing file")?;
    assert_eq!(error.reason(), Reason::FileNotFound);
    let mut vec: Vec<u8> = b"keep".to_vec();
    let error: file_storage::Error = file.read_to_vec(&mut vec).unwrap_err();
    assert_eq!(error.reason(), Reason::FileNotFound);
    assert_eq!(vec, b"keep");
    let mut string: String = "keep".to_string();
    let error: file_storage::Error = file.read_to_string(&mut string).unwrap_err();
    assert_eq!(error.reason(), Reason::FileNotFound);
    assert_eq!(string, "keep");

    // Content that is not UTF-8 fails and leaves the target as it was.
    file.write_data([0xff, 0xfe])?;
    let error: file_storage::Error = file.read_as_string().unwrap_err();
    assert_eq!(error.reason(), Reason::FileContentNotUtf8);
    let error: file_storage::Error = file.read_to_string(&mut string).unwrap_err();
    assert_eq!(error.reason(), Reason::FileContentNotUtf8);
    assert_eq!(string, "keep");

    Ok(())
}

/// Tests the `write` function on the `file`.
fn write(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    let s: &str = "Hello, World!";

    let mut write: WriteOp = file.write()?;
    for b in s.as_bytes() {
        write.write_all(&[*b])?;
    }
    write.close()?;
    assert_eq!(file.read_as_string()?, s);

    Ok(())
}

/// Tests the `write_if_not_exists` function on the `file`.
fn write_if_not_exists(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    let s: &str = "Hello, World!";

    let write: Option<WriteOp> = file.write_if_not_exists()?;
    assert!(write.is_some());
    let mut write: WriteOp = write.unwrap();
    for b in s.as_bytes() {
        write.write_all(&[*b])?;
    }
    write.close()?;
    assert_eq!(file.read_as_string()?, s);

    assert!(file.write_if_not_exists()?.is_none());

    Ok(())
}

/// Tests the `write_data` function on the `file`.
fn write_data(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    let s: &str = "Hello, World!";

    file.write_data(s)?;
    assert_eq!(file.read_as_string()?, s);
    let error: file_storage::Error = file.write_data(s).unwrap_err();
    assert_eq!(error.reason(), Reason::FileAlreadyExists);

    Ok(())
}

/// Tests the `write_with_headers` and `overwrite_with_headers` functions on the `file`.
fn write_with_headers(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    let headers: Headers = Headers::new().with_header("Content-Type", "text/plain");

    // An overwrite creates a missing file.
    file.overwrite_with_headers("new", &headers)?;
    assert_eq!(file.read_as_string()?, "new");
    file.delete()?;

    file.write_with_headers("first", &headers)?;
    let reason: Reason = file
        .write_with_headers("second", &headers)
        .unwrap_err()
        .reason();
    assert_eq!(reason, Reason::FileAlreadyExists);
    assert!(!file.write_with_headers_if_not_exists("second", &headers)?);
    assert_eq!(file.read_as_string()?, "first");

    file.overwrite_with_headers("second", &headers)?;
    assert_eq!(file.read_as_string()?, "second");

    Ok(())
}

/// Gets the headers the tests write.
fn test_headers() -> Headers {
    Headers::new()
        .with_header("Content-Type", "text/plain")
        .with_header("X-Custom", "value")
}

/// Asserts that the `file` has the test headers, if its backend keeps headers.
fn assert_test_headers(file: &FilePath) -> Result<(), Box<dyn Error>> {
    let headers: Headers = file.metadata()?.headers().clone();
    if file.is_local_path() {
        assert!(headers.is_empty());
    } else {
        assert_eq!(headers.get("Content-Type"), Some("text/plain"));
        assert_eq!(headers.get("X-Custom"), Some("value"));
    }
    Ok(())
}

/// Tests a write operation with headers on the `file`.
fn write_op_with_headers(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    let mut write: WriteOp = file.write()?.with_headers(&test_headers());
    write.write_all(b"data")?;
    write.close()?;
    let read: ReadOp = file.read()?;
    assert_eq!(read.size(), Some(4));
    assert!(format!("{read:?}").contains(file.as_str()));
    if file.is_local_path() {
        assert!(read.headers().is_empty());
    } else {
        assert_eq!(read.headers().get("content-type"), Some("text/plain"));
    }
    assert_eq!(file.read_as_string()?, "data");
    assert_test_headers(file)?;

    // Streaming overwrite replaces an existing file and discarding it keeps the old data.
    let mut dropped: WriteOp = file.overwrite()?;
    dropped.write_all(b"discarded")?;
    drop(dropped);
    assert_eq!(file.read_as_string()?, "data");

    let mut overwrite: WriteOp = file.overwrite()?;
    overwrite.write_all(b"replaced")?;
    overwrite.close()?;
    assert_eq!(file.read_as_string()?, "replaced");

    file.overwrite_data("headerless")?;
    assert_eq!(file.read_as_string()?, "headerless");

    file.delete()?;
    Ok(())
}

/// Tests the `overwrite_with_headers_if_unchanged` function on the `file`.
///
/// # Note
/// - Local files have no versions, so it is unsupported for them.
fn overwrite_if_unchanged(file: &FilePath) -> Result<(), Box<dyn Error>> {
    let headers: Headers = Headers::new();
    file.delete()?;
    file.write_data("first")?;

    if file.is_local_path() {
        assert!(file.metadata()?.version().is_none());
        assert!(file.read()?.version().is_none());
        let version: FileVersion = FileVersion::new("any");
        let error = file.overwrite_with_headers_if_unchanged("second", &headers, &version);
        assert_eq!(error.unwrap_err().reason(), Reason::UnsupportedOperation);
        file.delete()?;
        return Ok(());
    }

    // The read and the metadata agree on the version.
    let version: FileVersion = file.metadata()?.version().ok_or("no version")?.clone();
    assert_eq!(file.read()?.version(), Some(&version));

    let second: Option<FileVersion> =
        file.overwrite_with_headers_if_unchanged("second", &headers, &version)?;
    let second: FileVersion = second.ok_or("the unchanged file was not overwritten")?;
    assert_ne!(second, version);
    assert_eq!(file.metadata()?.version(), Some(&second));
    assert_eq!(file.read_as_string()?, "second");

    // The first version is stale now. R2 must refuse it.
    let stale = file.overwrite_with_headers_if_unchanged("third", &headers, &version)?;
    assert_eq!(stale, None);
    assert_eq!(file.read_as_string()?, "second");

    // The returned version works for the next overwrite.
    let third = file.overwrite_if_unchanged("third", &second)?;
    let third: FileVersion = third.ok_or("the returned version was refused")?;
    assert_eq!(file.read_as_string()?, "third");

    // A deleted file has changed too.
    file.delete()?;
    let deleted = file.overwrite_with_headers_if_unchanged("fourth", &headers, &third)?;
    assert_eq!(deleted, None);
    assert!(!file.exists()?);

    Ok(())
}

/// Tests the `copy_to` function on the `file`.
fn copy_to(file: &FilePath) -> Result<(), Box<dyn Error>> {
    let target: FilePath = file.path().clone().with_appended(".copy").into_file()?;
    file.delete()?;
    target.delete()?;

    let error: file_storage::Error = file.copy_to(&target).unwrap_err();
    assert_eq!(error.operation(), Operation::Copy);
    assert_eq!(error.reason(), Reason::FileNotFound);
    let self_missing: file_storage::Error = file.copy_to(file).unwrap_err();
    assert_eq!(self_missing.operation(), Operation::Copy);
    assert_eq!(self_missing.reason(), Reason::FileNotFound);

    file.write_with_headers("data", &test_headers())?;
    let self_exists: file_storage::Error = file.copy_to(file).unwrap_err();
    assert_eq!(self_exists.operation(), Operation::Copy);
    assert_eq!(self_exists.reason(), Reason::FileAlreadyExists);
    file.copy_to(&target)?;
    assert_eq!(file.read_as_string()?, "data");
    assert_eq!(target.read_as_string()?, "data");
    assert_test_headers(&target)?;

    // An existing target is kept.
    file.overwrite_with_headers("new", &Headers::new())?;
    let error: file_storage::Error = file.copy_to(&target).unwrap_err();
    assert_eq!(error.operation(), Operation::Copy);
    assert_eq!(error.reason(), Reason::FileAlreadyExists);
    assert_eq!(error.path(), target.path());
    assert_eq!(target.read_as_string()?, "data");
    assert!(!file.copy_to_if_not_exists(&target)?);
    assert_eq!(target.read_as_string()?, "data");

    // Overwriting copy replaces an existing target and keeps headers.
    file.overwrite_with_headers("updated", &test_headers())?;
    file.copy_to_overwrite(&target)?;
    assert_eq!(file.read_as_string()?, "updated");
    assert_eq!(target.read_as_string()?, "updated");
    assert_test_headers(&target)?;

    // Self-overwrite leaves the file intact.
    file.copy_to_overwrite(file)?;
    assert_eq!(file.read_as_string()?, "updated");

    // copy_to_if_not_exists creates a missing target.
    target.delete()?;
    assert!(file.copy_to_if_not_exists(&target)?);
    assert_eq!(target.read_as_string()?, "updated");

    file.delete()?;
    let missing: file_storage::Error = file.copy_to_overwrite(&target).unwrap_err();
    assert_eq!(missing.operation(), Operation::Copy);
    assert_eq!(missing.reason(), Reason::FileNotFound);
    target.delete()?;
    Ok(())
}

/// Tests the `move_to` functions on the `file`.
fn move_to(file: &FilePath, supports_atomic_move: bool) -> Result<(), Box<dyn Error>> {
    let target: FilePath = file.path().clone().with_appended(".moved").into_file()?;
    file.delete()?;
    target.delete()?;

    let error: file_storage::Error = file.move_to_non_atomic(&target).unwrap_err();
    assert_eq!(error.operation(), Operation::Move);
    assert_eq!(error.reason(), Reason::FileNotFound);

    // An existing target is kept, and so is the file.
    file.write_data("data")?;
    target.write_data("other")?;
    let error: file_storage::Error = file.move_to_non_atomic(&target).unwrap_err();
    assert_eq!(error.operation(), Operation::Move);
    assert_eq!(error.reason(), Reason::FileAlreadyExists);
    assert_eq!(file.read_as_string()?, "data");
    assert_eq!(target.read_as_string()?, "other");
    assert!(!file.move_to_non_atomic_if_not_exists(&target)?);
    assert_eq!(file.read_as_string()?, "data");
    assert_eq!(target.read_as_string()?, "other");
    if supports_atomic_move {
        assert!(!file.move_to_if_not_exists(&target)?);
    } else {
        let reason: Reason = file.move_to_if_not_exists(&target).unwrap_err().reason();
        assert_eq!(reason, Reason::UnsupportedOperation);
    }
    target.delete()?;

    if supports_atomic_move {
        assert!(file.move_to_if_not_exists(&target)?);
    } else {
        let reason: Reason = file.move_to(&target).unwrap_err().reason();
        assert_eq!(reason, Reason::UnsupportedOperation);
        assert!(file.move_to_non_atomic_if_not_exists(&target)?);
    }
    assert!(!file.exists()?);
    assert_eq!(target.read_as_string()?, "data");

    // Overwriting move replaces an existing target.
    file.write_data("replacement")?;
    if supports_atomic_move {
        file.move_to_overwrite(&target)?;
    } else {
        let reason: Reason = file.move_to_overwrite(&target).unwrap_err().reason();
        assert_eq!(reason, Reason::UnsupportedOperation);
        file.move_to_non_atomic_overwrite(&target)?;
    }
    assert!(!file.exists()?);
    assert_eq!(target.read_as_string()?, "replacement");

    // Moving a file over itself keeps it in place.
    target.move_to_non_atomic_overwrite(&target)?;
    assert_eq!(target.read_as_string()?, "replacement");

    target.delete()?;
    Ok(())
}

/// Tests that a create-only write appears at `close` and a dropped one never does.
fn write_appears_at_close(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    let mut write: WriteOp = file.write()?;
    write.write_all(b"data")?;
    assert!(!file.exists()?);
    drop(write);
    assert!(!file.exists()?);

    let mut write: WriteOp = file.write()?;
    write.write_all(b"data")?;
    write.close()?;
    assert_eq!(file.read_as_string()?, "data");

    Ok(())
}

/// Tests that a create-only write that loses a race fails at `close`.
fn write_loses_a_race_at_close(file: &FilePath) -> Result<(), Box<dyn Error>> {
    file.delete()?;

    // Another writer creates the file while the streaming write is open.
    let mut write: WriteOp = file.write()?;
    write.write_all(b"late")?;
    file.write_data("first")?;
    let error: file_storage::Error = write.close().unwrap_err();
    assert_eq!(error.reason(), Reason::FileAlreadyExists);
    assert_eq!(file.read_as_string()?, "first");

    Ok(())
}
