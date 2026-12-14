use crate::system::{MemoryListFilesOp, MemoryPath, MemoryStore};
use crate::Operation::ListFiles;
use crate::{Error, FilePath, FolderPath, StoragePath};
use std::ops::Bound;

impl<'a> MemoryPath<'a> {
    //! List Files

    /// See `FolderPath::list_files_with_prefix`.
    pub(crate) fn list_files(self, prefix: &str) -> Result<MemoryListFilesOp, Error> {
        let root: FolderPath = self.path.clone_make_folder();
        let Some(handle) = MemoryStore::get(self.store) else {
            return Ok(MemoryListFilesOp::new(root, Vec::new()));
        };
        let base_str: &str = self.path.base_path();
        let store_root: StoragePath = StoragePath::new(base_str, base_str.len(), '/');
        let full_prefix: String = format!("{}{}", self.key, prefix);
        let map = MemoryStore::read_lock(&handle);
        let mut files: Vec<FilePath> = Vec::new();

        for key in map
            .range::<str, _>((Bound::Included(full_prefix.as_str()), Bound::Unbounded))
            .map(|(k, _)| k)
        {
            if !key.starts_with(&full_prefix) {
                break;
            }
            let file: FilePath = store_root
                .clone_append(key)
                .into_file()
                .map_err(|error| Error::from_source(root.clone(), ListFiles, error))?;
            files.push(file);
        }

        Ok(MemoryListFilesOp::new(root, files))
    }
}
