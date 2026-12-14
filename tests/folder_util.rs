//! Tests the operations on a folder. Each backend's tests run them.

use file_storage::{FilePath, FolderEntry, FolderPath};
use std::error::Error;

/// The files each folder test writes, in sorted order.
///
/// # Note
/// - `b.txt` sorts before `b/a` since `.` comes before `/`.
const FILES: &[&str] = &["a", "b.txt", "b/a", "b/b", "b/c", "c"];

/// Writes the test files to the `folder`.
fn write_files(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    for file in FILES {
        folder.clone_append(file).into_file()?.write_empty()?;
    }
    Ok(())
}

/// Gets the `path` relative to the `folder`, with `/` as the separator.
fn name(folder: &FolderPath, path: &str) -> String {
    match path.strip_prefix(folder.as_str()) {
        Some(name) => name.replace(folder.file_separator(), "/"),
        None => panic!("{} is not in {}", path, folder),
    }
}

/// Gets the paths of the `files` relative to the `folder`, with `/` as the separator.
fn names(folder: &FolderPath, files: &[FilePath]) -> Vec<String> {
    files
        .iter()
        .map(|file| name(folder, file.as_str()))
        .collect()
}

/// Lists the `folder` with `list` as the paths relative to it, with `/` as the separator.
///
/// # Note
/// - It checks that each entry is a folder exactly when its path ends with the separator.
fn list_names(folder: &FolderPath) -> Result<Vec<String>, Box<dyn Error>> {
    let mut names: Vec<String> = Vec::default();
    for entry in folder.list()? {
        let entry: FolderEntry = entry?;
        let is_folder: bool = matches!(entry, FolderEntry::Folder(_));
        assert_eq!(entry.path().is_folder(), is_folder, "{:?}", entry);
        names.push(name(folder, entry.path().as_str()));
    }
    Ok(names)
}

/// Tests the operations on the `folder`.
pub fn test_folder(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    list(folder)?;
    list_with_glob(folder)?;
    list_files(folder)?;
    list_files_with_prefix(folder)?;
    list_files_with_glob(folder)?;
    delete_files(folder)
}

/// Tests the `list` function on the `folder`.
pub fn list(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    folder.delete_files()?;
    assert!(list_names(folder)?.is_empty());

    // Only the entries directly in the folder are listed. `b.txt` sorts before `b/`.
    write_files(folder)?;
    assert!(format!("{:?}", folder.list()?).contains(folder.as_str()));
    assert_eq!(list_names(folder)?, ["a", "b.txt", "b/", "c"]);

    let vec_entries: Vec<FolderEntry> = folder.list_as_vec()?;
    assert_eq!(vec_entries.len(), 4);
    assert!(vec_entries[0].is_file());
    assert!(vec_entries[0].as_file().is_some());
    assert!(vec_entries[0].as_folder().is_none());
    assert!(vec_entries[2].is_folder());
    assert!(vec_entries[2].as_folder().is_some());
    assert!(vec_entries[2].as_file().is_none());
    assert_eq!(
        vec_entries[0].clone().into_file().unwrap().as_str(),
        vec_entries[0].clone().into_path().as_str()
    );
    assert_eq!(
        vec_entries[2].clone().into_folder().unwrap().as_str(),
        vec_entries[2].clone().into_path().as_str()
    );

    let prefixed: Vec<FolderEntry> = folder.list_with_prefix_as_vec("b")?;
    let prefixed_names: Vec<String> = prefixed
        .iter()
        .map(|entry| name(folder, entry.path().as_str()))
        .collect();
    assert_eq!(prefixed_names, ["b.txt", "b/"]);

    let sub_prefix: String = format!("b{}", folder.file_separator());
    let sub_entries: Vec<FolderEntry> = folder.list_with_prefix_as_vec(&sub_prefix)?;
    let sub_names: Vec<String> = sub_entries
        .iter()
        .map(|entry| name(folder, entry.path().as_str()))
        .collect();
    assert_eq!(sub_names, ["b/a", "b/b", "b/c"]);

    let sub: FolderPath = folder.clone_append("b/").into_folder()?;
    assert_eq!(list_names(&sub)?, ["a", "b", "c"]);

    // A missing folder lists nothing.
    let missing: FolderPath = folder.clone_append("missing/").into_folder()?;
    assert!(list_names(&missing)?.is_empty());

    folder.delete_files()?;
    Ok(())
}

/// Tests the `list_files` function on the `folder`.
pub fn list_files(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    folder.delete_files()?;
    assert!(folder.list_files_as_vec()?.is_empty());

    write_files(folder)?;
    let files: Vec<FilePath> = folder.list_files_as_vec()?;
    assert_eq!(names(folder, &files), FILES);

    // A subfolder lists only the files beneath it. `b.txt` shares its prefix but is not in `b/`.
    let sub: FolderPath = folder.clone_append("b/").into_folder()?;
    let sub_files: Vec<FilePath> = sub.list_files_as_vec()?;
    assert_eq!(names(folder, &sub_files), ["b/a", "b/b", "b/c"]);

    // A missing folder lists nothing.
    let missing: FolderPath = folder.clone_append("missing/").into_folder()?;
    assert!(missing.list_files_as_vec()?.is_empty());

    // Listing to a `Vec` appends and sorts only the listed files.
    let marker: FilePath = folder.clone_append("z").into_file()?;
    let mut target: Vec<FilePath> = vec![marker.clone()];
    assert_eq!(folder.list_files_to_vec(&mut target)?, FILES.len());
    assert_eq!(target[0], marker);
    assert_eq!(target[1..], files[..]);

    // Unsorted lists the same files.
    let mut unsorted: Vec<FilePath> = folder.list_files_as_vec_unsorted()?;
    unsorted.sort();
    assert_eq!(unsorted, files);

    Ok(())
}

/// Tests the `list_files_with_prefix` function on the `folder`.
pub fn list_files_with_prefix(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    folder.delete_files()?;
    write_files(folder)?;

    // A prefix can end inside a name. `b` matches `b.txt` and the files in `b/`.
    let test_cases: [(&str, &[&str]); 6] = [
        ("", FILES),
        ("b", &["b.txt", "b/a", "b/b", "b/c"]),
        ("b/", &["b/a", "b/b", "b/c"]),
        ("b/b", &["b/b"]),
        ("c", &["c"]),
        ("d", &[]),
    ];
    for (prefix, expected) in test_cases {
        let prefix: String = prefix.replace('/', &folder.file_separator().to_string());
        assert!(format!("{:?}", folder.list_files_with_prefix(&prefix)?).contains(folder.as_str()));
        let files: Vec<FilePath> = folder.list_files_with_prefix_as_vec(&prefix)?;
        assert_eq!(names(folder, &files), expected, "{prefix}");
    }

    folder.delete_files()?;
    Ok(())
}

/// Tests the `list_with_glob` function on the `folder`.
pub fn list_with_glob(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    folder.delete_files()?;
    write_files(folder)?;

    let test_cases: [(&str, &[&str]); 5] = [
        ("*.txt", &["b.txt"]),
        ("b*", &["b.txt", "b/"]),
        ("*/", &["b/"]),
        ("b/*", &["b/a", "b/b", "b/c"]),
        ("b/[ac]", &["b/a", "b/c"]),
    ];
    for (pattern, expected) in test_cases {
        let entries: Vec<FolderEntry> = folder.list_with_glob_as_vec(pattern)?;
        let actual: Vec<String> = entries
            .iter()
            .map(|entry| name(folder, entry.path().as_str()))
            .collect();
        assert_eq!(actual, expected, "{pattern}");
    }

    let invalid = folder.list_with_glob("[unclosed").unwrap_err();
    assert_eq!(
        std::io::Error::from(invalid).kind(),
        std::io::ErrorKind::InvalidInput
    );

    folder.delete_files()?;
    Ok(())
}

/// Tests the `list_files_with_glob` function on the `folder`.
pub fn list_files_with_glob(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    folder.delete_files()?;
    write_files(folder)?;

    let test_cases: [(&str, &[&str]); 7] = [
        ("**", FILES),
        ("*.txt", &["b.txt"]),
        ("**/a", &["a", "b/a"]),
        ("b/*", &["b/a", "b/b", "b/c"]),
        ("b/[ac]", &["b/a", "b/c"]),
        ("[ac]", &["a", "c"]),
        ("b/**", &["b/a", "b/b", "b/c"]),
    ];
    for (pattern, expected) in test_cases {
        let files: Vec<FilePath> = folder.list_files_with_glob_as_vec(pattern)?;
        assert_eq!(names(folder, &files), expected, "{pattern}");
    }

    let invalid = folder.list_files_with_glob("[unclosed").unwrap_err();
    assert_eq!(
        std::io::Error::from(invalid).kind(),
        std::io::ErrorKind::InvalidInput
    );

    folder.delete_files()?;
    Ok(())
}

/// Tests the `delete_files` function on the `folder`.
pub fn delete_files(folder: &FolderPath) -> Result<(), Box<dyn Error>> {
    folder.delete_files()?;

    // A missing folder has nothing to delete.
    folder
        .clone_append("missing/")
        .into_folder()?
        .delete_files()?;

    write_files(folder)?;
    assert_eq!(folder.list_files_as_vec()?.len(), FILES.len());

    // A subfolder deletes only the files beneath it. `b.txt` shares its prefix but is not in `b/`.
    folder.clone_append("b/").into_folder()?.delete_files()?;
    let files: Vec<FilePath> = folder.list_files_as_vec()?;
    assert_eq!(names(folder, &files), ["a", "b.txt", "c"]);

    folder.delete_files()?;
    assert!(folder.list_files_as_vec()?.is_empty());

    Ok(())
}
