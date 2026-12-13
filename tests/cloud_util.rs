//! Tests the operations only cloud backends need. Each runs in a new folder it empties at the end.

use file_storage::{FilePath, FolderPath, Reason, WriteOp};
use std::error::Error;
use std::io::Write;

/// Tests a write of a few parts.
pub fn large_write(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    let file: FilePath = folder.clone_append("large.file").into_file()?;

    // This spans three parts. The prime period shows a part that is missing or out of order.
    let data: Vec<u8> = (0..11 * 1024 * 1024).map(|i| (i % 251) as u8).collect();
    let mut write: WriteOp = file.write()?;
    write.write_all(&data)?;
    write.close()?;
    assert_eq!(file.read_as_vec()?, data);

    folder.delete_files()?;
    Ok(())
}

/// Tests a write of a few parts with a size hint.
pub fn large_write_with_size_hint(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    let file: FilePath = folder.clone_append("large.file").into_file()?;

    // The hint makes parts of 6 MiB, so this spans three parts of 6, 6 and 1 MiB.
    let data: Vec<u8> = (0..13 * 1024 * 1024).map(|i| (i % 251) as u8).collect();
    let mut write: WriteOp = file.write()?.with_size_hint(10_000 * 6 * 1024 * 1024);
    write.write_all(&data)?;
    write.close()?;
    assert_eq!(file.read_as_vec()?, data);

    folder.delete_files()?;
    Ok(())
}

/// Tests a copy within the backend of a file with a name that needs encoding.
pub fn copy_encodes_the_name(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    let file: FilePath = folder.clone_append("a b+c%d#?é.file").into_file()?;
    let target: FilePath = folder.clone_append("copy.file").into_file()?;

    // The backend finds the file by its URL-encoded name. A wrong encoding names another file.
    file.write_data("data")?;
    file.copy_to(&target)?;
    assert_eq!(target.read_as_string()?, "data");

    folder.delete_files()?;
    Ok(())
}

/// Tests a copy and a move between the backend and the local file system.
pub fn copy_and_move_between_backends(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    let local: FilePath = FilePath::temp()?;
    let remote: FilePath = folder.clone_append("remote.file").into_file()?;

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

/// Tests dropping a started multipart upload without closing it.
pub fn aborted_multipart_upload(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    let file: FilePath = folder.clone_append("aborted.file").into_file()?;
    let part: Vec<u8> = vec![b'a'; 6 * 1024 * 1024];

    let mut write: WriteOp = file.write()?;
    write.write_all(&part)?;
    drop(write);
    assert!(!file.exists()?);

    folder.delete_files()?;
    Ok(())
}

/// Tests listing and deleting across more than one S3 page (over 1000 keys).
pub fn multi_page_listing(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    const COUNT: usize = 1005;
    const WORKERS: usize = 32;

    std::thread::scope(|scope| -> Result<(), Box<dyn Error>> {
        let mut handles = Vec::with_capacity(WORKERS);
        for worker in 0..WORKERS {
            handles.push(scope.spawn(move || -> Result<(), String> {
                for index in (worker..COUNT).step_by(WORKERS) {
                    let name: String = format!("f-{index:04}.txt");
                    folder
                        .clone_append(name)
                        .into_file()
                        .map_err(|e| e.to_string())?
                        .write_empty()
                        .map_err(|e| e.to_string())?;
                }
                Ok(())
            }));
        }
        for handle in handles {
            handle.join().map_err(|_| "worker panicked")??;
        }
        Ok(())
    })?;

    let files: Vec<FilePath> = folder.list_files_as_vec()?;
    assert_eq!(files.len(), COUNT);
    assert_eq!(files[0].file_name(), "f-0000.txt");
    assert_eq!(files[COUNT - 1].file_name(), "f-1004.txt");

    let entries: usize = folder.list()?.count();
    assert_eq!(entries, COUNT);

    folder.delete_files()?;
    assert!(folder.list_files_as_vec()?.is_empty());
    Ok(())
}
