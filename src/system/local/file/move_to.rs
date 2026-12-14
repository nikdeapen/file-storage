use crate::system::local::is_not_found;
use crate::system::LocalPath;
use crate::Error;
use crate::Operation::Move;
use crate::Reason::{FileAlreadyExists, FileNotFound, UnsupportedOperation};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

impl<'a> LocalPath<'a> {
    //! Move To

    /// See `FilePath::move_to` and `FilePath::move_to_overwrite`.
    ///
    /// # Note
    /// - On Unix the folders that gain or lose an entry are synced after the rename.
    /// - If that sync fails, the file is already moved. The error is still returned.
    pub(crate) fn move_to(self, target: LocalPath, replace: bool) -> Result<(), Error> {
        if self.file_metadata(Move)?.is_none() {
            return Err(Error::new(self.path.clone(), Move, FileNotFound));
        }
        if replace {
            if self.std_path() == target.std_path() {
                return Ok(());
            }
            target.check_overwrite_target()?;
        } else {
            target.check_move_target()?;
        }
        let mut folders: Vec<PathBuf> = target.prepare(target.std_path(), Move)?;
        let renamed: io::Result<()> = if replace {
            Self::rename_replace(self.std_path(), target.std_path())
        } else {
            Self::rename_no_replace(self.std_path(), target.std_path())
        };
        if let Err(error) = renamed {
            for folder in &folders[..folders.len().saturating_sub(1)] {
                let _ignored = std::fs::remove_dir(folder);
            }
            return Err(self.rename_error(target, error));
        }
        if cfg!(unix) {
            if let Some(parent) = self.std_path().parent() {
                if !folders.iter().any(|folder| folder == parent) {
                    folders.push(parent.to_path_buf());
                }
            }
            for folder in &folders {
                let result: io::Result<()> = File::open(folder).and_then(|f| f.sync_all());
                result.map_err(|error| Error::from_source(target.path.clone(), Move, error))?;
            }
        }
        Ok(())
    }

    /// Checks that the move `target` does not already exist.
    fn check_move_target(self) -> Result<(), Error> {
        match std::fs::symlink_metadata(self.std_path()) {
            Ok(metadata) => Err(self.existing_target_error(metadata.file_type())),
            Err(error) if is_not_found(&error) => Ok(()),
            Err(error) => Err(Error::from_source(self.path.clone(), Move, error)),
        }
    }

    /// Checks that an overwriting move `target` is either missing or a replaceable file.
    fn check_overwrite_target(self) -> Result<(), Error> {
        match std::fs::symlink_metadata(self.std_path()) {
            Ok(metadata) => {
                let file_type: std::fs::FileType = metadata.file_type();
                if file_type.is_dir() {
                    return Err(Error::from_message(
                        self.path.clone(),
                        Move,
                        "a folder is at the target path",
                    ));
                }
                if file_type.is_file() {
                    return Ok(());
                }
                if file_type.is_symlink() {
                    if std::fs::metadata(self.std_path()).is_ok_and(|m| m.is_dir()) {
                        return Err(Error::from_message(
                            self.path.clone(),
                            Move,
                            "a folder is at the target path",
                        ));
                    }
                    return Ok(());
                }
                Err(Error::from_message(
                    self.path.clone(),
                    Move,
                    "the target path is an unknown entity on the local file system",
                ))
            }
            Err(error) if is_not_found(&error) => Ok(()),
            Err(error) => Err(Error::from_source(self.path.clone(), Move, error)),
        }
    }

    /// Creates the error when an entry already exists at the move target.
    fn existing_target_error(self, file_type: std::fs::FileType) -> Error {
        if file_type.is_dir() {
            return Error::from_message(self.path.clone(), Move, "a folder is at the target path");
        }
        if file_type.is_file() {
            return Error::new(self.path.clone(), Move, FileAlreadyExists);
        }
        if file_type.is_symlink() {
            if std::fs::metadata(self.std_path()).is_ok_and(|metadata| metadata.is_file()) {
                return Error::new(self.path.clone(), Move, FileAlreadyExists);
            }
            return Error::from_message(self.path.clone(), Move, "a symlink is at the target path");
        }
        Error::from_message(
            self.path.clone(),
            Move,
            "the target path is an unknown entity on the local file system",
        )
    }

    /// Creates the error for a failed rename to the `target`.
    fn rename_error(self, target: LocalPath, error: io::Error) -> Error {
        if error.kind() == io::ErrorKind::AlreadyExists {
            match std::fs::symlink_metadata(target.std_path()) {
                Ok(metadata) => target.existing_target_error(metadata.file_type()),
                Err(_) => Error::new(target.path.clone(), Move, FileAlreadyExists),
            }
        } else if is_not_found(&error) {
            Error::new(self.path.clone(), Move, FileNotFound)
        } else if Self::is_unsupported(&error) {
            Error::new(self.path.clone(), Move, UnsupportedOperation)
        } else {
            Error::from_source(self.path.clone(), Move, error)
        }
    }
}

impl<'a> LocalPath<'a> {
    //! Rename

    /// Renames the file at `from` to `to`, failing with `AlreadyExists` if `to` exists.
    ///
    /// # Note
    /// - Calls `SYS_renameat2` directly so it links on musl and older glibc.
    #[cfg(target_os = "linux")]
    fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;

        const RENAME_NOREPLACE: libc::c_uint = 1;

        let from: CString = CString::new(from.as_os_str().as_bytes())?;
        let to: CString = CString::new(to.as_os_str().as_bytes())?;
        let dir: libc::c_int = libc::AT_FDCWD;
        // SAFETY: Both paths are NUL-terminated and live until the call returns.
        let result: libc::c_long = unsafe {
            libc::syscall(
                libc::SYS_renameat2,
                dir,
                from.as_ptr(),
                dir,
                to.as_ptr(),
                RENAME_NOREPLACE,
            )
        };
        if result == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// Renames the file at `from` to `to`, failing with `AlreadyExists` if `to` exists.
    #[cfg(target_vendor = "apple")]
    fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;

        let from: CString = CString::new(from.as_os_str().as_bytes())?;
        let to: CString = CString::new(to.as_os_str().as_bytes())?;
        // SAFETY: Both paths are NUL-terminated and live until the call returns.
        let result: libc::c_int =
            unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
        if result == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// Renames the file at `from` to `to`, failing with `AlreadyExists` if `to` exists.
    ///
    /// # Note
    /// - Without `MOVEFILE_REPLACE_EXISTING`, an existing `to` fails the move.
    /// - `MOVEFILE_WRITE_THROUGH` returns only once the move is on the disk.
    #[cfg(windows)]
    fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
        const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
        Self::move_file_ex(from, to, MOVEFILE_WRITE_THROUGH)
    }

    /// Renames the file at `from` to `to`, replacing `to` if it exists.
    #[cfg(windows)]
    fn rename_replace(from: &Path, to: &Path) -> io::Result<()> {
        const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
        const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
        Self::move_file_ex(from, to, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)
    }

    /// Calls Windows `MoveFileExW` with the given `flags`.
    #[cfg(windows)]
    fn move_file_ex(from: &Path, to: &Path, flags: u32) -> io::Result<()> {
        use std::os::windows::ffi::OsStrExt;

        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
        }

        let wide = |path: &Path| -> io::Result<Vec<u16>> {
            let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
            if wide.contains(&0) {
                return Err(io::Error::from(io::ErrorKind::InvalidInput));
            }
            wide.push(0);
            Ok(wide)
        };
        let from: Vec<u16> = wide(from)?;
        let to: Vec<u16> = wide(to)?;
        // SAFETY: Both paths are NUL-terminated and live until the call returns.
        let result: i32 = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), flags) };
        if result != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// Renames the file at `from` to `to`, replacing `to` if it exists.
    #[cfg(not(windows))]
    fn rename_replace(from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    /// Fails, since this host has no rename that refuses to replace a file.
    #[cfg(not(any(target_os = "linux", target_vendor = "apple", windows)))]
    fn rename_no_replace(_from: &Path, _to: &Path) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    /// Checks if the rename `error` means the move cannot be done atomically here.
    ///
    /// # Note
    /// - A move to another file system or drive cannot be a rename.
    /// - Some file systems do not support a rename that refuses to replace a file.
    fn is_unsupported(error: &io::Error) -> bool {
        if error.kind() == io::ErrorKind::Unsupported {
            return true;
        }
        let Some(code) = error.raw_os_error() else {
            return false;
        };
        #[cfg(unix)]
        {
            [libc::EXDEV, libc::EINVAL, libc::ENOTSUP, libc::EOPNOTSUPP].contains(&code)
        }
        #[cfg(windows)]
        {
            const ERROR_NOT_SAME_DEVICE: i32 = 17;
            code == ERROR_NOT_SAME_DEVICE
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = code;
            false
        }
    }
}
