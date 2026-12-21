//! Local storage for Clipboard Studio.
//!
//! [`Storage`] holds an exclusive archive lock for its lifetime. Rapid changes
//! coalesce into the latest snapshot, with no background thread while idle.
//! Explicit [`backup`] operations share the core archive format but exclude
//! personal preferences. Neither archive format encrypts clipboard contents.
#![forbid(unsafe_code)]

pub mod backup;

use clipboard_core::{History, Settings, StoreError};
use std::{
    env,
    fs::{self, File},
    io,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
};
use thiserror::Error;

/// Failure to establish a private, single-writer archive.
///
/// An unreadable existing history is recoverable. [`Storage::open`] returns
/// a paused, memory-only history with [`Storage::blocked`] set in that case.
#[derive(Debug, Error)]
pub enum OpenError {
    /// The user's home directory is unavailable.
    #[error("Kullanıcı dizini bulunamadı.")]
    MissingHome,
    /// The archive folder is a symlink or another unexpected file type.
    #[error("Arşiv klasörü geçersiz.")]
    InvalidDirectory,
    /// A valid lock must be a regular file with a single link.
    #[error("Arşiv kilidi geçersiz.")]
    InvalidLock,
    /// A second writer cannot safely share this archive.
    #[error("Clipboard Studio zaten açık. Menü çubuğundaki simgesini kullanın.")]
    Locked,
    /// The filesystem could not open or secure the archive.
    #[error(transparent)]
    Io(#[from] io::Error),
}

struct Writer {
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<Result<(), StoreError>>,
}

/// Keeps the files of an archive that could not be read.
const SET_ASIDE: &str = "Okunamayan arşiv";

/// Create an empty private folder without reusing an earlier one.
fn fresh_folder(parent: &Path) -> io::Result<PathBuf> {
    let mut path = parent.join(SET_ASIDE);
    let mut number = 1;
    loop {
        match fs::DirBuilder::new().mode(0o700).create(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && number < 1000 => {
                number += 1;
                path = parent.join(format!("{SET_ASIDE} {number}"));
            }
            Err(error) => return Err(error),
        }
    }
}

/// A dangling symlink or an inspection failure still needs the normal
/// cleanup/error path. Only a missing entry lets us skip that work.
fn absent(path: &Path) -> bool {
    path.symlink_metadata()
        .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

/// Owns the application archive and serializes writes to it.
///
/// Call [`Self::poll`] while [`Self::pending`] is true. Call [`Self::flush`]
/// with the latest history before shutdown to commit queued changes.
pub struct Storage {
    path: PathBuf,
    _lock: File,
    writer: Option<Writer>,
    pending: bool,
    /// Includes payloads staged by a writer that has not yet committed.
    disk_history: bool,
    /// Startup could not validate the archive, so all writes are disabled.
    pub blocked: bool,
    /// The most recent write failed. A subsequent save or flush will retry.
    pub error: bool,
}

impl Storage {
    /// Open the current user's macOS Application Support folder.
    ///
    /// Returns the storage owner, the loaded history and a first-launch flag.
    /// A missing index beside existing records is never treated as first launch.
    pub fn open() -> Result<(Self, History, bool), OpenError> {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .ok_or(OpenError::MissingHome)?;
        let dir = home.join("Library/Application Support/Clipboard Studio");
        Self::open_in(dir)
    }

    fn open_in(dir: PathBuf) -> Result<(Self, History, bool), OpenError> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)?;
        let meta = dir.symlink_metadata()?;
        if !meta.is_dir() {
            return Err(OpenError::InvalidDirectory);
        }
        if meta.mode() & 0o077 != 0 {
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        }
        let lock = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            // Darwin <sys/fcntl.h> O_NOFOLLOW | O_NONBLOCK. A link or
            // named pipe in place of the lock must never redirect or hang us.
            .custom_flags(0x0100 | 0x0004)
            .mode(0o600)
            .open(dir.join(".lock"))?;
        let meta = lock.metadata()?;
        if !meta.is_file() || meta.nlink() != 1 {
            return Err(OpenError::InvalidLock);
        }
        lock.try_lock().map_err(|e| match e {
            fs::TryLockError::WouldBlock => OpenError::Locked,
            fs::TryLockError::Error(error) => OpenError::Io(error),
        })?;
        let path = dir.join("history.bin");
        let (history, blocked) = match History::load(&path) {
            Ok(h) => (h, false),
            Err(error) => {
                eprintln!("Geçmiş korunuyor. Salt bellekte çalışılıyor. {error}");
                let mut h = History::new();
                h.settings.paused = true;
                (h, true)
            }
        };
        let first = !blocked && absent(&path);
        let disk_history = history.settings.persistent || !absent(&dir.join("history.bin.d"));
        Ok((
            Self {
                path,
                _lock: lock,
                writer: None,
                pending: false,
                disk_history,
                blocked,
                error: false,
            },
            history,
            first,
        ))
    }

    /// Move an unreadable archive into its own folder and allow saving again.
    /// Nothing is deleted or overwritten, so a copy can still be examined.
    ///
    /// # Errors
    /// If a file cannot be moved, those already moved return to their place
    /// and the archive stays [`Self::blocked`].
    pub fn set_aside(&mut self) -> io::Result<()> {
        if !self.blocked {
            return Ok(());
        }
        let index = &self.path;
        let folder = fresh_folder(index.parent().ok_or(io::ErrorKind::NotFound)?)?;
        let mut moved = Vec::new();
        for path in [
            index.clone(),
            index.with_extension("bin.part"),
            index.with_extension("bin.d"),
        ] {
            let Some(name) = path.file_name().filter(|_| !absent(&path)) else {
                continue;
            };
            let kept = folder.join(name);
            if let Err(error) = fs::rename(&path, &kept) {
                for (path, kept) in &moved {
                    fs::rename(kept, path)?;
                }
                fs::remove_dir(&folder)?;
                return Err(error);
            }
            moved.push((path, kept));
        }
        if moved.is_empty() {
            fs::remove_dir(&folder)?;
        }
        self.blocked = false;
        self.disk_history = false;
        Ok(())
    }

    /// An unchanged preferences-only index has nothing to flush on relaunch.
    /// Disk history still needs a pass for expiration and orphaned payloads.
    pub fn save_on_startup(&mut self, history: &History, changed: bool) {
        if self.blocked {
            return;
        }
        if changed
            || self.disk_history
            || history.settings.persistent
            || !absent(&self.path.with_extension("bin.part"))
            || !self.path.symlink_metadata().is_ok_and(|meta| {
                meta.is_file() && meta.nlink() == 1 && meta.mode() & 0o777 == 0o600
            })
        {
            self.save(history);
        }
    }

    /// Schedule the newest snapshot. Disabling persistence waits for any
    /// older writer, commits preferences and removes payloads before returning.
    /// Check [`Self::error`] to detect cleanup failures.
    pub fn save(&mut self, history: &History) {
        if self.blocked {
            return;
        }
        if self.disk_history && !history.settings.persistent {
            // Once opt-out has returned, no old writer can resurrect a clip.
            // Retry interrupted cleanup here on launch and on a failed flush.
            self.cancel();
            self.join();
            self.commit(history);
            return;
        }
        if self.writer.is_some() {
            self.pending = true;
            return;
        }
        self.pending = false;
        let path = self.path.clone();
        self.disk_history = history.settings.persistent;
        let snapshot = if self.disk_history {
            history.clone()
        } else {
            // A preference change in RAM-only mode needs no clipboard data.
            let mut snapshot = History::new();
            snapshot.settings = Settings {
                excluded: history.settings.excluded.clone(),
                locked: Vec::new(),
                ..history.settings
            };
            snapshot
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&cancel);
        let result = thread::Builder::new()
            .name("clipboard-storage".into())
            .spawn(move || snapshot.save_unless_cancelled(&path, &stop));
        match result {
            Ok(handle) => self.writer = Some(Writer { cancel, handle }),
            Err(error) => self.fail(error),
        }
    }

    fn commit(&mut self, history: &History) {
        self.pending = false;
        // A failed index write can still leave newly staged payloads.
        self.disk_history |= history.settings.persistent;
        match history.save(&self.path) {
            Ok(()) => {
                self.disk_history = history.settings.persistent;
                self.error = false;
            }
            Err(error) => self.fail(error),
        }
    }

    fn fail(&mut self, error: impl std::fmt::Display) {
        self.error = true;
        eprintln!("Kayıt başarısız. {error}");
    }

    fn cancel(&self) {
        if let Some(writer) = &self.writer {
            writer.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn join(&mut self) {
        if let Some(writer) = self.writer.take() {
            match writer.handle.join() {
                Ok(Ok(())) => self.error = false,
                Ok(Err(error)) => self.fail(error),
                Err(_) => self.fail(io::Error::other("Yazıcı durdu.")),
            }
        }
    }

    /// A finished worker still needs a poll to collect its result and start
    /// any queued save. With neither pending, a paused app can sleep.
    pub fn pending(&self) -> bool {
        self.writer.is_some() || self.pending
    }

    /// Reap a finished writer and start any coalesced save without waiting.
    pub fn poll(&mut self, history: &History) {
        if self.writer.as_ref().is_some_and(|w| w.handle.is_finished()) {
            self.join();
            if self.pending {
                self.save(history)
            }
        }
    }

    /// Wait for outstanding writes, then synchronously commit any newer
    /// snapshot or retry a failed save. A blocked archive is never written.
    pub fn flush(&mut self, history: &History) {
        if self.pending {
            self.cancel();
        }
        self.join();
        if !self.blocked && (self.pending || self.error) {
            self.commit(history)
        }
    }
}

impl Drop for Storage {
    fn drop(&mut self) {
        // Keep the exclusive file lock alive until the worker has stopped.
        self.join();
    }
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
