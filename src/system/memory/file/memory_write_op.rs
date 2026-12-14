use crate::system::memory::MemoryEntry;
use crate::system::MemoryStore;
use crate::Headers;
use std::io;
use std::sync::Arc;

/// An in-memory write operation.
///
/// # Note
/// - The data is buffered until `close`. Dropping the operation discards the write.
pub(crate) struct MemoryWriteOp {
    store: String,
    key: String,
    replace: bool,
    headers: Headers,
    buffer: Vec<u8>,
    started: bool,
}

impl MemoryWriteOp {
    //! Construction

    /// Creates a [MemoryWriteOp] for the `store` and `key`.
    pub(crate) fn new(store: &str, key: &str, replace: bool) -> Self {
        Self {
            store: store.to_string(),
            key: key.to_string(),
            replace,
            headers: Headers::new(),
            buffer: Vec::new(),
            started: false,
        }
    }
}

impl MemoryWriteOp {
    //! Configuration

    /// Sets the headers of the file if no data has been written yet.
    pub(crate) fn set_headers(&mut self, headers: &Headers) {
        if !self.started {
            self.headers = headers.clone();
        }
    }

    /// Reserves buffer capacity for the expected `size` if no data has been written yet.
    pub(crate) fn set_size_hint(&mut self, size: u64) {
        if !self.started {
            if let Ok(size) = usize::try_from(size) {
                let _ = self
                    .buffer
                    .try_reserve(size.saturating_sub(self.buffer.len()));
            }
        }
    }
}

impl MemoryWriteOp {
    //! Close

    /// Commits the buffered file into the in-memory store.
    pub(crate) fn close(self) -> io::Result<()> {
        let handle = MemoryStore::get_or_create(&self.store);
        let mut map = MemoryStore::write_lock(&handle);
        if !self.replace && map.contains_key(&self.key) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "the file already exists",
            ));
        }
        let entry: MemoryEntry = MemoryEntry::new(Arc::from(self.buffer), self.headers);
        map.insert(self.key, entry);
        Ok(())
    }
}

impl io::Write for MemoryWriteOp {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.started = true;
        self.buffer.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
