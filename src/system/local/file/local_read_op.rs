use std::fs::File;
use std::io::Read;

/// A local read operation.
pub(crate) struct LocalReadOp {
    pub(in crate::system::local) file: File,
}

impl LocalReadOp {
    //! Size

    /// Gets the size of the file.
    pub(crate) fn size(&self) -> Option<u64> {
        self.file.metadata().ok().map(|metadata| metadata.len())
    }
}

impl Read for LocalReadOp {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.file.read(buffer)
    }
}
