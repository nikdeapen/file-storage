//! Tests the operations on the in-memory file system.
#![cfg(feature = "memory")]

#[allow(dead_code)]
mod file_util;
#[allow(dead_code)]
mod folder_util;

mod tests {
    use crate::file_util;
    use crate::folder_util;
    use file_storage::memory;
    use file_storage::{FilePath, FolderPath, Headers, Operation, ReadOp, Reason, StoragePath};
    use std::error::Error;
    use std::io::{Read, Write};
    use std::time::Duration;

    /// Gets the store name of a memory `folder`.
    fn store_name(folder: &FolderPath) -> &str {
        folder
            .base_path()
            .strip_prefix("memory://")
            .unwrap()
            .strip_suffix('/')
            .unwrap()
    }

    #[test]
    fn file() -> Result<(), Box<dyn Error>> {
        let folder: FolderPath = memory::temp_folder();
        let file: FilePath = folder.clone_append("test.file").into_file()?;

        file_util::test_file(&file, true, true)?;

        memory::clear(store_name(&folder));
        Ok(())
    }

    #[test]
    fn presign_read_is_unsupported() -> Result<(), Box<dyn Error>> {
        let file: FilePath = memory::temp_folder().clone_append("a.file").into_file()?;
        let error: file_storage::Error = file.presign_read(Duration::from_secs(60)).unwrap_err();
        assert_eq!(error.reason(), Reason::UnsupportedOperation);
        Ok(())
    }

    #[test]
    fn folder() -> Result<(), Box<dyn Error>> {
        let folder: FolderPath = memory::temp_folder();

        folder_util::test_folder(&folder)?;

        memory::clear(store_name(&folder));
        Ok(())
    }

    #[test]
    fn stores_are_isolated_and_clearable() -> Result<(), Box<dyn Error>> {
        let first: FolderPath = memory::temp_folder();
        let second: FolderPath = memory::temp_folder();
        assert_ne!(first, second);

        let a: FilePath = first.clone_append("shared.txt").into_file()?;
        let b: FilePath = second.clone_append("shared.txt").into_file()?;
        a.write_data("one")?;
        b.write_data("two")?;

        assert_eq!(a.read_as_string()?, "one");
        assert_eq!(b.read_as_string()?, "two");

        memory::clear(store_name(&first));
        assert!(!a.exists()?);
        assert_eq!(b.read_as_string()?, "two");

        memory::clear(store_name(&second));
        assert!(!b.exists()?);
        Ok(())
    }

    #[test]
    fn cross_store_copy_and_move() -> Result<(), Box<dyn Error>> {
        let first: FolderPath = memory::temp_folder();
        let second: FolderPath = memory::temp_folder();

        let src: FilePath = first.clone_append("src.txt").into_file()?;
        let dst: FilePath = second.clone_append("dst.txt").into_file()?;
        let headers: Headers = Headers::new().with_header("Content-Type", "text/plain");
        src.write_with_headers("hello", &headers)?;

        // Cross-store copy keeps data and headers and fails if target exists.
        src.copy_to(&dst)?;
        assert_eq!(dst.read_as_string()?, "hello");
        assert_eq!(
            dst.metadata()?.headers().get("content-type"),
            Some("text/plain")
        );
        let error = src.copy_to(&dst).unwrap_err();
        assert_eq!(error.operation(), Operation::Copy);
        assert_eq!(error.reason(), Reason::FileAlreadyExists);
        dst.delete()?;

        // Cross-store atomic move is unsupported. Non-atomic move succeeds.
        let error = src.move_to(&dst).unwrap_err();
        assert_eq!(error.operation(), Operation::Move);
        assert_eq!(error.reason(), Reason::UnsupportedOperation);
        let error = src.move_to_overwrite(&dst).unwrap_err();
        assert_eq!(error.operation(), Operation::Move);
        assert_eq!(error.reason(), Reason::UnsupportedOperation);

        dst.write_data("existing")?;
        assert!(!src.move_to_non_atomic_if_not_exists(&dst)?);
        assert!(src.exists()?);
        assert_eq!(dst.read_as_string()?, "existing");

        src.move_to_non_atomic_overwrite(&dst)?;
        assert!(!src.exists()?);
        assert_eq!(dst.read_as_string()?, "hello");
        assert_eq!(
            dst.metadata()?.headers().get("content-type"),
            Some("text/plain")
        );

        memory::clear(store_name(&first));
        memory::clear(store_name(&second));
        Ok(())
    }

    #[test]
    fn copy_and_move_between_memory_and_local() -> Result<(), Box<dyn Error>> {
        let mem_folder: FolderPath = memory::temp_folder();
        let mem_file: FilePath = mem_folder.clone_append("data.txt").into_file()?;
        let local_file: FilePath = FilePath::temp()?;
        local_file.delete()?;

        mem_file.write_data("from-memory")?;
        let error = mem_file.move_to(&local_file).unwrap_err();
        assert_eq!(error.reason(), Reason::UnsupportedOperation);

        mem_file.copy_to(&local_file)?;
        assert_eq!(local_file.read_as_string()?, "from-memory");

        let back: FilePath = mem_folder.clone_append("back.txt").into_file()?;
        local_file.move_to_non_atomic(&back)?;
        assert!(!local_file.exists()?);
        assert_eq!(back.read_as_string()?, "from-memory");

        memory::clear(store_name(&mem_folder));
        Ok(())
    }

    #[test]
    fn read_keeps_snapshot_across_overwrite_and_delete() -> Result<(), Box<dyn Error>> {
        let folder: FolderPath = memory::temp_folder();
        let file: FilePath = folder.clone_append("snap.txt").into_file()?;
        file.write_data("original")?;
        let original_version = file.metadata()?.version().cloned();

        let mut reader: ReadOp = file.read()?;
        file.overwrite_data("updated")?;
        file.delete()?;

        assert_eq!(reader.version(), original_version.as_ref());
        let mut text: String = String::new();
        reader.read_to_string(&mut text)?;
        assert_eq!(text, "original");

        memory::clear(store_name(&folder));
        Ok(())
    }

    #[test]
    fn headers_are_ignored_after_a_write() -> Result<(), Box<dyn Error>> {
        let folder: FolderPath = memory::temp_folder();
        let file: FilePath = folder.clone_append("late.txt").into_file()?;

        let mut write = file.write()?;
        write.write_all(b"data")?;
        write.set_headers(&Headers::new().with_header("Content-Type", "text/plain"));
        write.close()?;

        assert!(file.metadata()?.headers().is_empty());

        memory::clear(store_name(&folder));
        Ok(())
    }

    #[test]
    fn parse_and_normalize_memory_path() -> Result<(), Box<dyn Error>> {
        let parsed: StoragePath = StoragePath::parse("memory://demo/a/b/../c.txt")?;
        let normalized: StoragePath = parsed.normalize();
        assert_eq!(normalized.as_str(), "memory://demo/a/c.txt");
        assert_eq!(normalized.base_path(), "memory://demo/");
        Ok(())
    }
}
