//! The data directory's lock: a serving app holds `<data_dir>/<app>.lock`, so a restore
//! (or a second copy of the app) can tell it's running.

use std::fs::{File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// Held while the app serves; released when dropped.
#[derive(Debug)]
pub struct DataLock {
    _file: File,
}

/// Taking the lock failed.
#[derive(Debug, thiserror::Error)]
pub enum LockError {
    /// Another process holds it: the app is running.
    #[error("{app} is running (it holds {path}); stop it first: systemctl stop {app}")]
    Running {
        /// The app.
        app: String,
        /// The lock file.
        path: PathBuf,
    },
    /// The lock file couldn't be opened.
    #[error("{path}: {message}")]
    Io {
        /// The lock file.
        path: PathBuf,
        /// What went wrong.
        message: String,
    },
}

/// Takes `<data_dir>/<app>.lock`, or says the app already holds it.
///
/// # Errors
/// [`LockError::Running`] if another process holds it; [`LockError::Io`] otherwise.
pub fn lock(data_dir: &Path, app: &str) -> Result<DataLock, LockError> {
    let path = data_dir.join(format!("{app}.lock"));
    let io = |e: std::io::Error| LockError::Io { path: path.clone(), message: e.to_string() };
    // Never through a symlink: a restore run as root opens this file in a directory the app
    // owns, and then gives it to the app.
    let nofollow = i32::try_from(rustix::fs::OFlags::NOFOLLOW.bits()).unwrap_or(0);
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .custom_flags(nofollow)
        .open(&path)
        .map_err(io)?;
    if !file.metadata().map_err(|e| LockError::Io { path: path.clone(), message: e.to_string() })?.is_file() {
        return Err(LockError::Io { path, message: "not a regular file".into() });
    }
    // Created by root (a restore run with sudo), it must still be the app's to open.
    {
        use std::os::unix::fs::MetadataExt as _;
        if let (Ok(dir), Ok(mine)) = (std::fs::metadata(data_dir), file.metadata())
            && (mine.uid() != dir.uid() || mine.gid() != dir.gid())
        {
            let _ = std::os::unix::fs::fchown(&file, Some(dir.uid()), Some(dir.gid()));
        }
    }
    match file.try_lock() {
        Ok(()) => Ok(DataLock { _file: file }),
        Err(std::fs::TryLockError::WouldBlock) => Err(LockError::Running { app: app.to_owned(), path }),
        Err(std::fs::TryLockError::Error(e)) => Err(io(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_holder_is_refused_until_the_first_lets_go() {
        let dir = tempfile::tempdir().unwrap();
        let held = lock(dir.path(), "halite-x").unwrap();
        let err = lock(dir.path(), "halite-x").unwrap_err();
        assert!(err.to_string().contains("halite-x is running"), "{err}");
        drop(held);
        // A lock belongs to the open file, and a child process another test starts holds a copy
        // of every open file from its fork until its exec: allow that moment (up to 5 seconds).
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut again = lock(dir.path(), "halite-x");
        while matches!(again, Err(LockError::Running { .. })) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
            again = lock(dir.path(), "halite-x");
        }
        assert!(again.is_ok(), "{:?}", again.err());
    }

    #[test]
    fn a_symlinked_lock_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("elsewhere");
        std::fs::write(&target, b"x").unwrap();
        std::os::unix::fs::symlink(&target, dir.path().join("halite-x.lock")).unwrap();
        assert!(lock(dir.path(), "halite-x").is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"x");
    }
}
