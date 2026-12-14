use crate::system::MemoryStore;
use crate::{FolderPath, StoragePath};
use uuid::Uuid;

/// Creates a temp folder path in a fresh in-memory store.
///
/// # Note
/// - The store name is a random UUID, so each call gets an isolated store.
/// - Call `memory::clear` with the store name or `delete_files` on the folder to free its data.
pub fn temp_folder() -> FolderPath {
    let path: String = format!("memory://{}/", Uuid::new_v4());
    let base_len: usize = path.len();
    StoragePath::new(path, base_len, '/').make_folder()
}

/// Removes all files from the named in-memory `store`.
pub fn clear(store: &str) {
    MemoryStore::clear(store);
}

/// Removes all stores and files from the in-memory file system.
pub fn clear_all() {
    MemoryStore::clear_all();
}
