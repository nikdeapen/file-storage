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

    /// See `FilePath::move_to`.
    ///
    /// # Note
    /// - On Unix the folders that gain or lose an entry are synced after the rename.
    /// - If that sync fails, the file is already moved. The error is still returned.
    pub(crate) fn move_to(self, target: LocalPath) -> Result<(), Error> {
        if self.file_metadata(Move)?.is_none() {
            return Err(Error::new(self.path.clone(), Move, FileNotFound));
        }
        let mut folders: Vec<PathBuf> = target.prepare(target.std_path(), Move)?;
        Self::rename_no_replace(self.std_path(), target.std_path())
            .map_err(|error| self.rename_error(target, error))?;
        if cfg!(unix) {
            folders.extend(self.std_path().parent().map(Path::to_path_buf));
            for folder in &folders {
                let result: io::Result<()> = File::open(folder).and_then(|f| f.sync_all());
                result.map_err(|error| Error::from_source(target.path.clone(), Move, error))?;
            }
        }
        Ok(())
    }

    /// Creates the error for a failed rename to the `target`.
    fn rename_error(self, target: LocalPath, error: io::Error) -> Error {
        if error.kind() == io::ErrorKind::AlreadyExists {
            Error::new(target.path.clone(), Move, FileAlreadyExists)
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
    #[cfg(all(target_os = "linux", any(target_env = "gnu", target_env = "musl")))]
    fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;

        let from: CString = CString::new(from.as_os_str().as_bytes())?;
        let to: CString = CString::new(to.as_os_str().as_bytes())?;
        let (dir, flags) = (libc::AT_FDCWD, libc::RENAME_NOREPLACE);
        // SAFETY: Both paths are NUL-terminated and live until the call returns.
        let result: libc::c_int =
            unsafe { libc::renameat2(dir, from.as_ptr(), dir, to.as_ptr(), flags) };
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
        use std::os::windows::ffi::OsStrExt;

        const MOVEFILE_WRITE_THROUGH: u32 = 0x8;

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
        let result: i32 =
            unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) };
        if result != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }

    /// Fails, since this host has no rename that refuses to replace a file.
    #[cfg(not(any(
        all(target_os = "linux", any(target_env = "gnu", target_env = "musl")),
        target_vendor = "apple",
        windows
    )))]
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
