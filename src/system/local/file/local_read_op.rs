use crate::ByteRange;
use std::fs::File;
use std::io::{Read, Take};

/// A local read operation.
pub(crate) struct LocalReadOp {
    file: Take<File>,
    size: Option<u64>,
}

impl LocalReadOp {
    //! Construction

    /// Creates the [LocalReadOp] for the `range` of the `file`.
    ///
    /// # Note
    /// - The `file` must already be at the start of the `range`.
    pub(in crate::system::local) fn new(file: File, range: ByteRange) -> Self {
        let size: Option<u64> = file.metadata().ok().map(|metadata| {
            let rest: u64 = metadata.len().saturating_sub(range.start());
            range.len().map_or(rest, |len| len.min(rest))
        });
        Self {
            file: file.take(range.len().unwrap_or(u64::MAX)),
            size,
        }
    }

    /// Creates an empty [LocalReadOp].
    pub(in crate::system::local) fn empty(file: File) -> Self {
        Self {
            file: file.take(0),
            size: Some(0),
        }
    }
}

impl LocalReadOp {
    //! Size

    /// Gets the size of the data this operation reads.
    pub(crate) fn size(&self) -> Option<u64> {
        self.size
    }
}

impl Read for LocalReadOp {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.file.read(buffer)
    }
}
