use crate::{FileVersion, Headers};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::SystemTime;

/// A map of keys to entries inside one in-memory store.
pub(in crate::system::memory) type StoreMap = BTreeMap<String, MemoryEntry>;

/// A shared handle to one in-memory store.
pub(in crate::system::memory) type StoreHandle = Arc<RwLock<StoreMap>>;

/// The global map of named in-memory stores.
static STORES: LazyLock<RwLock<HashMap<String, StoreHandle>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

/// The monotonic counter for in-memory file versions.
static NEXT_VERSION: AtomicU64 = AtomicU64::new(1);

/// A stored file in the in-memory file system.
#[derive(Clone, Debug)]
pub(in crate::system::memory) struct MemoryEntry {
    pub(in crate::system::memory) data: Arc<[u8]>,
    pub(in crate::system::memory) headers: Headers,
    pub(in crate::system::memory) version: FileVersion,
    pub(in crate::system::memory) last_modified: SystemTime,
}

impl MemoryEntry {
    //! Construction

    /// Creates a new [MemoryEntry] with a fresh version and current timestamp.
    pub(in crate::system::memory) fn new(data: Arc<[u8]>, headers: Headers) -> Self {
        Self {
            data,
            headers,
            version: MemoryStore::next_version(),
            last_modified: SystemTime::now(),
        }
    }
}

/// Access to the global in-memory stores.
pub(crate) struct MemoryStore;

impl MemoryStore {
    //! Versions

    /// Generates the next unique [FileVersion].
    pub(in crate::system::memory) fn next_version() -> FileVersion {
        let id: u64 = NEXT_VERSION.fetch_add(1, Ordering::Relaxed);
        FileVersion::new(format!("\"{id}\""))
    }
}

impl MemoryStore {
    //! Store Access

    /// Gets the handle of an existing `store`, or `None` if it has not been created.
    pub(in crate::system::memory) fn get(store: &str) -> Option<StoreHandle> {
        let stores: RwLockReadGuard<'_, HashMap<String, StoreHandle>> =
            STORES.read().unwrap_or_else(PoisonError::into_inner);
        stores.get(store).cloned()
    }

    /// Gets the handle of the `store`, creating it if it does not exist yet.
    pub(in crate::system::memory) fn get_or_create(store: &str) -> StoreHandle {
        if let Some(handle) = Self::get(store) {
            return handle;
        }
        let mut stores: RwLockWriteGuard<'_, HashMap<String, StoreHandle>> =
            STORES.write().unwrap_or_else(PoisonError::into_inner);
        stores
            .entry(store.to_string())
            .or_insert_with(|| Arc::new(RwLock::new(BTreeMap::new())))
            .clone()
    }

    /// Removes the `store` and all its files from memory.
    pub(crate) fn clear(store: &str) {
        let mut stores: RwLockWriteGuard<'_, HashMap<String, StoreHandle>> =
            STORES.write().unwrap_or_else(PoisonError::into_inner);
        if let Some(handle) = stores.remove(store) {
            let mut map: RwLockWriteGuard<'_, StoreMap> =
                handle.write().unwrap_or_else(PoisonError::into_inner);
            map.clear();
        }
    }

    /// Removes all stores and files from memory.
    pub(crate) fn clear_all() {
        let mut stores: RwLockWriteGuard<'_, HashMap<String, StoreHandle>> =
            STORES.write().unwrap_or_else(PoisonError::into_inner);
        for (_, handle) in stores.drain() {
            let mut map: RwLockWriteGuard<'_, StoreMap> =
                handle.write().unwrap_or_else(PoisonError::into_inner);
            map.clear();
        }
    }

    /// Locks a store handle for reading, recovering from lock poisoning.
    pub(in crate::system::memory) fn read_lock(
        handle: &StoreHandle,
    ) -> RwLockReadGuard<'_, StoreMap> {
        handle.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Locks a store handle for writing, recovering from lock poisoning.
    pub(in crate::system::memory) fn write_lock(
        handle: &StoreHandle,
    ) -> RwLockWriteGuard<'_, StoreMap> {
        handle.write().unwrap_or_else(PoisonError::into_inner)
    }
}
