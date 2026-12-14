use crate::system::{MemoryListOp, MemoryPath, MemoryStore};
use crate::Operation::List;
use crate::{Error, FolderEntry, FolderPath, StoragePath};
use std::ops::Bound;

impl<'a> MemoryPath<'a> {
    //! List

    /// See `FolderPath::list_with_prefix`.
    pub(crate) fn list(self, prefix: &str) -> Result<MemoryListOp, Error> {
        let root: FolderPath = self.path.clone_make_folder();
        let Some(handle) = MemoryStore::get(self.store) else {
            return Ok(MemoryListOp::new(root, Vec::new()));
        };
        let base_str: &str = self.path.base_path();
        let store_root: StoragePath = StoragePath::new(base_str, base_str.len(), '/');
        let full_prefix: String = format!("{}{}", self.key, prefix);
        let map = MemoryStore::read_lock(&handle);
        let mut entries: Vec<FolderEntry> = Vec::new();
        let mut last_folder: Option<String> = None;

        for key in map
            .range::<str, _>((Bound::Included(full_prefix.as_str()), Bound::Unbounded))
            .map(|(k, _)| k)
        {
            if !key.starts_with(&full_prefix) {
                break;
            }
            let rest: &str = &key[full_prefix.len()..];
            if let Some(slash) = rest.find('/') {
                let folder_key: &str = &key[..full_prefix.len() + slash + 1];
                if last_folder.as_deref() != Some(folder_key) {
                    let folder: FolderPath = store_root.clone_append(folder_key).make_folder();
                    entries.push(FolderEntry::Folder(folder));
                    last_folder = Some(folder_key.to_string());
                }
            } else {
                let file = store_root
                    .clone_append(key)
                    .into_file()
                    .map_err(|error| Error::from_source(root.clone(), List, error))?;
                entries.push(FolderEntry::File(file));
            }
        }

        Ok(MemoryListOp::new(root, entries))
    }
}
