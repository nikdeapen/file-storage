use crate::system::memory::MemoryEntry;
use crate::{ByteRange, FileVersion, Headers};
use std::io;
use std::sync::Arc;

/// An in-memory read operation.
pub(crate) struct MemoryReadOp {
    data: Arc<[u8]>,
    pos: usize,
    end: usize,
    size: u64,
    headers: Headers,
    version: Option<FileVersion>,
}

impl MemoryReadOp {
    //! Construction

    /// Creates a [MemoryReadOp] for the `range` of the `entry`.
    pub(in crate::system::memory) fn from_range(entry: &MemoryEntry, range: ByteRange) -> Self {
        let total: u64 = entry.data.len() as u64;
        let start: u64 = range.start();
        let version: Option<FileVersion> = (start <= total).then(|| entry.version.clone());
        let (pos, end): (usize, usize) = if start >= total || range.len() == Some(0) {
            (0, 0)
        } else {
            let pos: usize = start as usize;
            let max_len: u64 = total - start;
            let take: u64 = range.len().map_or(max_len, |len| len.min(max_len));
            (pos, pos + (take as usize))
        };
        Self {
            data: Arc::clone(&entry.data),
            pos,
            end,
            size: (end - pos) as u64,
            headers: entry.headers.clone(),
            version,
        }
    }
}

impl MemoryReadOp {
    //! Properties

    /// Gets the version of the file being read.
    pub(crate) fn version(&self) -> Option<&FileVersion> {
        self.version.as_ref()
    }

    /// Gets the headers of the file.
    pub(crate) fn headers(&self) -> &Headers {
        &self.headers
    }

    /// Gets the size of the data this operation reads.
    pub(crate) fn size(&self) -> Option<u64> {
        Some(self.size)
    }
}

impl io::Read for MemoryReadOp {
    fn read(&mut self, target: &mut [u8]) -> io::Result<usize> {
        let remaining: &[u8] = &self.data[self.pos..self.end];
        let count: usize = remaining.len().min(target.len());
        target[..count].copy_from_slice(&remaining[..count]);
        self.pos += count;
        Ok(count)
    }
}
