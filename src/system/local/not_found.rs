use std::io;
use std::io::ErrorKind;

/// Checks if the `error` means nothing exists at the path.
///
/// # Note
/// - A path under a file fails with `NotADirectory`, such as `ENOTDIR` or `ERROR_DIRECTORY`.
/// - Nothing can exist there either.
pub(in crate::system::local) fn is_not_found(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

#[cfg(test)]
mod tests {
    use super::is_not_found;
    use std::io;
    use std::io::ErrorKind;

    #[test]
    fn is_not_found_matches_missing_paths() {
        assert!(is_not_found(&io::Error::from(ErrorKind::NotFound)));
        assert!(is_not_found(&io::Error::from(ErrorKind::NotADirectory)));
        #[cfg(unix)]
        assert!(is_not_found(&io::Error::from_raw_os_error(libc::ENOTDIR)));
        #[cfg(windows)]
        assert!(is_not_found(&io::Error::from_raw_os_error(267)));
        assert!(!is_not_found(&io::Error::from(ErrorKind::PermissionDenied)));
    }
}
