use crate::system::local::is_not_found;
use crate::system::LocalPath;
use crate::Error;
use crate::Operation::DeleteFiles;
use std::fs::{DirEntry, FileType};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// A folder being emptied by `delete_files`.
struct Frame {
    dir: PathBuf,
    entries: Vec<DirEntry>,
    emptied: bool,
}

impl<'a> LocalPath<'a> {
    //! Delete Files

    /// Deletes all files in the folder recursively.
    ///
    /// # Note
    /// - Files that disappear during the walk are skipped.
    /// - Subfolders it empties are deleted too. The folder itself is kept.
    /// - Symlinks are deleted themselves. Their targets are never touched.
    pub(crate) fn delete_files(self) -> Result<(), Error> {
        let entries: Vec<DirEntry> = self.read_entries(self.std_path())?;
        let mut stack: Vec<Frame> = vec![Frame {
            dir: self.std_path().to_path_buf(),
            entries,
            emptied: true,
        }];
        while let Some(frame) = stack.last_mut() {
            let Some(entry) = frame.entries.pop() else {
                let finished: Frame = stack.pop().expect("the frame is on the stack");
                if let Some(parent) = stack.last_mut() {
                    let removed: bool =
                        finished.emptied && self.remove_emptied_dir(&finished.dir)?;
                    parent.emptied &= removed;
                }
                continue;
            };
            let file_type: FileType = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(e) if is_not_found(&e) => continue,
                Err(e) => return Err(self.delete_files_error(e)),
            };
            if file_type.is_file() {
                match std::fs::remove_file(entry.path()) {
                    Err(e) if !is_not_found(&e) => return Err(self.delete_files_error(e)),
                    _ => {}
                }
            } else if file_type.is_symlink() {
                self.remove_link(&entry.path(), file_type)?;
            } else if file_type.is_dir() {
                let subfolder: PathBuf = entry.path();
                let entries: Vec<DirEntry> = self.read_entries(&subfolder)?;
                stack.push(Frame {
                    dir: subfolder,
                    entries,
                    emptied: true,
                });
            } else {
                // Other entries, such as sockets, are not files. They are kept.
                frame.emptied = false;
            }
        }
        Ok(())
    }

    /// Reads the entries of the `dir` and closes the directory handle immediately.
    fn read_entries(self, dir: &Path) -> Result<Vec<DirEntry>, Error> {
        let read_dir = match std::fs::read_dir(dir) {
            Ok(read_dir) => read_dir,
            Err(e) if is_not_found(&e) => return Ok(Vec::default()),
            Err(e) => return Err(self.delete_files_error(e)),
        };
        let mut entries: Vec<DirEntry> = Vec::default();
        for entry in read_dir {
            entries.push(entry.map_err(|e| self.delete_files_error(e))?);
        }
        Ok(entries)
    }

    /// Removes the `dir` after its files were deleted.
    ///
    /// # Note
    /// - It is `true` if the `dir` is gone.
    /// - A file created in the `dir` during the walk keeps it. That is not an error.
    fn remove_emptied_dir(self, dir: &Path) -> Result<bool, Error> {
        match std::fs::remove_dir(dir) {
            Ok(()) => Ok(true),
            Err(e) if is_not_found(&e) => Ok(true),
            Err(e) if e.kind() == ErrorKind::DirectoryNotEmpty => Ok(false),
            Err(e) => Err(self.delete_files_error(e)),
        }
    }

    /// Removes the symlink at the `link`, never its target.
    ///
    /// # Note
    /// - Windows removes a link to a folder with `remove_dir`. See `is_folder_link`.
    fn remove_link(self, link: &Path, file_type: FileType) -> Result<(), Error> {
        let result: std::io::Result<()> = if self.is_folder_link(file_type) {
            std::fs::remove_dir(link)
        } else {
            std::fs::remove_file(link)
        };
        match result {
            Err(e) if !is_not_found(&e) => Err(self.delete_files_error(e)),
            _ => Ok(()),
        }
    }

    /// Creates a delete-files error from the `source`.
    fn delete_files_error(self, source: std::io::Error) -> Error {
        Error::from_source(self.path.clone(), DeleteFiles, source)
    }
}
