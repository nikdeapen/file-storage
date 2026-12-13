use crate::system::local::is_not_found;
use crate::system::{LocalPath, LocalWriteOp};
use crate::{Error, Operation};
use std::fs::File;
use std::io::ErrorKind::AlreadyExists;
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

impl<'a> LocalPath<'a> {
    //! Write

    /// See `FilePath::write_if_not_exists`.
    ///
    /// # Note
    /// - The check here only finds an existing file early. The atomic step is the link in `close`.
    pub(crate) fn write_if_not_exists(self) -> Result<Option<LocalWriteOp>, Error> {
        let target: PathBuf = self.follow_symlinks()?;
        match std::fs::symlink_metadata(&target) {
            Ok(metadata) if metadata.is_file() => Ok(None),
            Ok(metadata) if metadata.is_dir() => Err(self.folder_error()),
            Ok(_metadata) => Err(self.unknown_entity_error()),
            Err(error) if is_not_found(&error) => self.open_temp(target, false).map(Some),
            Err(error) => Err(self.write_error(error)),
        }
    }

    /// See `FilePath::write_data_if_not_exists`.
    pub(crate) fn write_data_if_not_exists(self, data: &[u8]) -> Result<bool, Error> {
        let Some(mut op) = self.write_if_not_exists()? else {
            return Ok(false);
        };
        op.write_all(data).map_err(|e| self.write_error(e))?;
        match op.close() {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == AlreadyExists => Ok(false),
            Err(error) => Err(self.write_error(error)),
        }
    }

    /// See `FilePath::overwrite`.
    ///
    /// # Note
    /// - A symlink at the path is followed. Its target is replaced.
    pub(crate) fn overwrite_op(self) -> Result<LocalWriteOp, Error> {
        let target: PathBuf = self.follow_symlinks()?;
        match std::fs::symlink_metadata(&target) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(metadata) if metadata.is_dir() => return Err(self.folder_error()),
            Ok(_metadata) => return Err(self.unknown_entity_error()),
            Err(error) if is_not_found(&error) => {}
            Err(error) => return Err(self.write_error(error)),
        }
        self.open_temp(target, true)
    }

    /// See `FilePath::overwrite_with_headers`.
    ///
    /// # Note
    /// - A symlink at the path is followed. Its target is replaced.
    pub(crate) fn overwrite(self, data: &[u8]) -> Result<(), Error> {
        let mut op: LocalWriteOp = self.overwrite_op()?;
        op.write_all(data).map_err(|e| self.write_error(e))?;
        op.close().map_err(|e| self.write_error(e))
    }

    /// Opens a write to a temp file that `close` moves to the `target`.
    ///
    /// # Note
    /// - The temp file is in the target's folder.
    /// - Links and renames only work within one file system.
    fn open_temp(self, target: PathBuf, replace: bool) -> Result<LocalWriteOp, Error> {
        let folders: Vec<PathBuf> = self.prepare(&target, Operation::Write)?;
        let Some(folder) = target.parent() else {
            let message: &str = "the file path has no folder";
            return Err(Error::from_message(
                self.path.clone(),
                Operation::Write,
                message,
            ));
        };
        let (file, temp) = self.create_temp(folder)?;
        Ok(LocalWriteOp::new(file, temp, target, replace, folders))
    }

    /// Creates a new temp file in the `folder`.
    ///
    /// # Note
    /// - The name holds a random UUID so crashed processes cannot block later writes.
    fn create_temp(self, folder: &Path) -> Result<(File, PathBuf), Error> {
        const MAX_ATTEMPTS: usize = 100;
        for _ in 0..MAX_ATTEMPTS {
            let name: String = format!(".file-storage-{}.tmp", Uuid::new_v4());
            let temp: PathBuf = folder.join(name);
            match File::create_new(&temp) {
                Ok(file) => return Ok((file, temp)),
                Err(error) if error.kind() == AlreadyExists => continue,
                Err(error) => return Err(self.write_error(error)),
            }
        }
        let message: &str = "could not find a free name for a temp file";
        Err(Error::from_message(
            self.path.clone(),
            Operation::Write,
            message,
        ))
    }

    /// Gets the path a write goes to, following symlinks at the file path.
    ///
    /// # Note
    /// - Linking or renaming onto a symlink would replace the link itself.
    /// - Following it writes to the link's target, like reads do.
    fn follow_symlinks(self) -> Result<PathBuf, Error> {
        const MAX_SYMLINKS: usize = 40;
        let mut file: PathBuf = self.std_path().to_path_buf();
        for _ in 0..MAX_SYMLINKS {
            let is_symlink: bool = std::fs::symlink_metadata(&file)
                .map(|metadata| metadata.file_type().is_symlink())
                .unwrap_or(false);
            if !is_symlink {
                return Ok(file);
            }
            let target: PathBuf = std::fs::read_link(&file).map_err(|e| self.write_error(e))?;
            file = match file.parent() {
                Some(parent) => parent.join(target),
                None => target,
            };
        }
        let message: &str = "too many symlinks at the file path";
        Err(Error::from_message(
            self.path.clone(),
            Operation::Write,
            message,
        ))
    }

    /// Creates the missing parent folders of the `file`, as part of the `operation`.
    ///
    /// # Note
    /// - It returns the folders that gain a new entry, from the file's parent up.
    /// - A new entry only survives a crash once its folder is synced.
    pub(in crate::system::local) fn prepare(
        self,
        file: &Path,
        operation: Operation,
    ) -> Result<Vec<PathBuf>, Error> {
        let Some(parent) = file.parent() else {
            return Ok(Vec::default());
        };
        let mut existing: &Path = parent;
        while !existing.exists() {
            match existing.parent() {
                Some(next) => existing = next,
                None => break,
            }
        }
        std::fs::create_dir_all(parent)
            .map_err(|e| Error::from_source(self.path.clone(), operation, e))?;
        let created: Vec<PathBuf> = parent
            .ancestors()
            .take_while(|folder| *folder != existing)
            .map(Path::to_path_buf)
            .collect();
        Ok(created
            .into_iter()
            .chain(std::iter::once(existing.to_path_buf()))
            .collect())
    }

    /// Creates a write error from the `source`.
    fn write_error(self, source: std::io::Error) -> Error {
        Error::from_source(self.path.clone(), Operation::Write, source)
    }

    /// Creates the error for a folder at the file path.
    fn folder_error(self) -> Error {
        let message: &str = "a folder is at the file path";
        Error::from_message(self.path.clone(), Operation::Write, message)
    }

    /// Creates the error for an unknown entity at the file path, such as a FIFO or a device.
    fn unknown_entity_error(self) -> Error {
        let message: &str = "the file path is an unknown entity on the local file system";
        Error::from_message(self.path.clone(), Operation::Write, message)
    }
}

#[cfg(test)]
mod tests {
    use crate::{LocalPath, Operation, StoragePath};
    use std::path::PathBuf;

    #[test]
    fn prepare_returns_the_folders_that_gain_an_entry() {
        let temp: PathBuf = std::env::temp_dir();
        let root: PathBuf = temp.join(format!("file-storage-prepare-{}", std::process::id()));
        let file: PathBuf = root.join("x").join("file.txt");
        let path: StoragePath = StoragePath::parse(file.to_str().unwrap()).unwrap();
        let local: LocalPath = LocalPath::new(&path).unwrap();

        let folders: Vec<PathBuf> = local.prepare(&file, Operation::Write).unwrap();
        assert_eq!(folders, [root.join("x"), root.clone(), temp]);

        let folders: Vec<PathBuf> = local.prepare(&file, Operation::Write).unwrap();
        assert_eq!(folders, [root.join("x")]);

        std::fs::remove_dir_all(&root).unwrap();
    }
}
