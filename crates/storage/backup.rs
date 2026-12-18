//! Explicit, local, unencrypted backups.
//!
//! The host must supply a local-volume check for every operation. This module
//! resolves the chosen directory, rejects known cloud locations and calls the
//! check before touching any archive content. Only a fresh folder can be used
//! for export. Restore validates the complete snapshot before merging entries.

use clipboard_core::{History, MAX_CLIP_BYTES, StoreError};
use std::fs::{self, DirBuilder, Metadata};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

const INDEX: &str = "ClipboardStudio.index";
const RECORDS: &str = "ClipboardStudio.index.d";
const MAX_RECORDS: usize = 5_000;
const MAX_TOTAL: u64 = 64 * 1024 * 1024;

/// A backup cannot be completed or accepted.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The selected directory or its volume could not be verified.
    #[error("Bu Mac’te eşzamanlanmayan yerel bir klasör seçin.")]
    NonLocal,
    /// Exporting locked boards would bypass their display restrictions.
    #[error("Kilitli panolar yedeklenemez.")]
    Locked,
    /// The current history contains no entries to export.
    #[error("Yedeklenecek öğe yok.")]
    Empty,
    /// The selected backup is incomplete, exceeds a limit or contains links.
    #[error("Geçerli bir Clipboard Studio yedek klasörü seçin.")]
    Invalid,
    /// A backup never replaces a file, directory or symlink.
    #[error("Bu ad kullanılıyor. Yeni bir klasör adı seçin.")]
    AlreadyExists,
    /// The destination refused to create a fresh folder.
    #[error("Yedek klasörü oluşturulamadı ({0})")]
    Create(#[source] io::Error),
    /// The destination did not honor owner-only permissions.
    #[error("Bu disk özel klasör izinlerini desteklemiyor.")]
    Permissions,
    /// The core archive codec rejected a read or write.
    #[error(transparent)]
    Archive(#[from] StoreError),
}

/// Check export eligibility before presenting a save dialog. The writer
/// repeats this check so a caller cannot accidentally skip it.
pub fn check_export(history: &History) -> Result<(), Error> {
    if !history.settings.locked.is_empty() {
        return Err(Error::Locked);
    }
    if history.items().is_empty() {
        return Err(Error::Empty);
    }
    Ok(())
}

fn local_directory(dir: &Path, is_local: impl FnOnce(&Path) -> bool) -> Result<PathBuf, Error> {
    if !dir.is_absolute() {
        return Err(Error::NonLocal);
    }
    let selected = dir.symlink_metadata().map_err(|_| Error::NonLocal)?;
    if !selected.is_dir() {
        return Err(Error::NonLocal);
    }
    let directory = dir.canonicalize().map_err(|_| Error::NonLocal)?;
    if directory.ancestors().any(|path| {
        path.parent()
            .and_then(Path::file_name)
            .is_some_and(|s| s.eq_ignore_ascii_case("Library"))
            && path.file_name().is_some_and(|s| {
                s.eq_ignore_ascii_case("CloudStorage") || s.eq_ignore_ascii_case("Mobile Documents")
            })
    }) {
        return Err(Error::NonLocal);
    }
    if !is_local(&directory) || !same_directory(&directory, &selected) {
        return Err(Error::NonLocal);
    }
    Ok(directory)
}

fn same_directory(dir: &Path, selected: &Metadata) -> bool {
    dir.symlink_metadata().is_ok_and(|current| {
        current.is_dir() && current.dev() == selected.dev() && current.ino() == selected.ino()
    })
}

/// Export history into a new owner-only folder, omitting user preferences.
///
/// The host's `is_local` predicate receives the canonical parent directory
/// and must reject network mounts and cloud-backed storage.
pub fn save_new(
    path: &Path,
    h: &History,
    is_local: impl FnOnce(&Path) -> bool,
) -> Result<(), Error> {
    check_export(h)?;
    let dir = local_directory(path.parent().ok_or(Error::NonLocal)?, is_local)?
        .join(path.file_name().ok_or(Error::NonLocal)?);
    DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => Error::AlreadyExists,
            _ => Error::Create(error),
        })?;
    let created = dir.symlink_metadata().map_err(|_| Error::NonLocal)?;
    if !created.is_dir() || created.mode() & 0o077 != 0 {
        let _ = fs::remove_dir(&dir);
        return Err(Error::Permissions);
    }
    if let Err(error) = h.save_backup(&dir.join(INDEX)) {
        discard_failed_export(&dir, &created, h);
        return Err(error.into());
    }
    Ok(())
}

/// A user can move other files into the new folder during a large export.
/// Never recursively remove that folder or descend through a replacement link.
fn discard_failed_export(dir: &Path, created: &Metadata, h: &History) {
    if !same_directory(dir, created) {
        return;
    }
    let _ = fs::remove_file(dir.join(INDEX));
    let _ = fs::remove_file(dir.join(format!("{INDEX}.part")));
    let records = dir.join(RECORDS);
    if records.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        for entry in h.items() {
            let _ = fs::remove_file(records.join(format!("{:016x}.clip", entry.id)));
        }
        let _ = fs::remove_dir(records);
    }
    let _ = fs::remove_dir(dir);
}

fn file_size(path: &Path, limit: u64) -> Result<u64, Error> {
    let meta = path.symlink_metadata().map_err(|_| Error::Invalid)?;
    if !meta.is_file() || meta.nlink() != 1 || meta.len() > limit {
        return Err(Error::Invalid);
    }
    Ok(meta.len())
}

/// Validate a local backup and merge new, eligible entries without replacing
/// preferences or evicting existing entries. Returns (added, skipped) counts.
///
/// The host's `is_local` predicate receives the canonical backup directory
/// and must reject network mounts and cloud-backed storage.
pub fn restore(
    path: &Path,
    h: &mut History,
    is_local: impl FnOnce(&Path) -> bool,
) -> Result<(usize, usize), Error> {
    let dir = local_directory(path, is_local)?;
    let index = dir.join(INDEX);
    let mut bytes = file_size(&index, 16 * 1024 * 1024)?;
    let records = dir.join(RECORDS);
    if !records.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(Error::Invalid);
    }
    let mut count = 0;
    for item in fs::read_dir(&records).map_err(|_| Error::Invalid)? {
        let item = item.map_err(|_| Error::Invalid)?;
        let name = item.file_name();
        if name == ".DS_Store" {
            continue;
        }
        let stem = name
            .to_str()
            .and_then(|s| s.strip_suffix(".clip"))
            .ok_or(Error::Invalid)?;
        if stem.len() != 16 || !stem.as_bytes().iter().all(u8::is_ascii_hexdigit) {
            return Err(Error::Invalid);
        }
        count += 1;
        bytes += file_size(&item.path(), MAX_CLIP_BYTES as u64 + 4096)?;
        if count > MAX_RECORDS || bytes > MAX_TOTAL {
            return Err(Error::Invalid);
        }
    }
    let source = History::load(&index)?;
    if count == 0 || source.items().len() != count || !source.settings.locked.is_empty() {
        return Err(Error::Invalid);
    }
    let added = h.merge_import(&source);
    Ok((added, count - added))
}

#[cfg(test)]
mod tests;
