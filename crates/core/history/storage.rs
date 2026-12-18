//! Optional local archive. Each immutable clip has its own file, so a pin,
//! reorder or new copy never rewrites previous images. A versioned index
//! commits the complete snapshot by rename after all new payloads exist.
//!
//! The FNV-1a checksum detects accidental corruption. These files are private
//! to the current user but **not encrypted**. Disk history is opt-in.

mod decode;
mod encode;

use super::{Entry, History, Settings};
use super::{
    MAX_APP_BYTES, MAX_BOARD_CHARS, MAX_CLIP_BYTES, MAX_ENTRIES, MAX_FILES, MAX_LABEL_CHARS,
};
pub(super) use decode::load;
use encode::{encode_index, save_record};
use std::collections::HashSet;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;

const INDEX: &[u8] = b"CLPSIDX";
const VERSION: u8 = 4;
const PAYLOAD: &[u8] = b"CLPSREC\x01";
const MAX_EXCLUDED: usize = 1_024;
const MAX_INDEX_BYTES: usize = (MAX_ENTRIES + MAX_EXCLUDED)
    * (MAX_APP_BYTES + 4 * (2 * MAX_BOARD_CHARS + MAX_LABEL_CHARS) + 64);
const MAX_RECORD_BYTES: usize = MAX_CLIP_BYTES + 4 * MAX_FILES + 64;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("Pano arşivine erişilemiyor ({0})")]
    Io(#[from] io::Error),
    #[error("Pano arşivi bozuk veya bu sürümle uyumsuz")]
    Invalid,
}

use StoreError::Invalid;
type Result<T> = std::result::Result<T, StoreError>;

pub(super) fn checksum(bytes: &[u8]) -> u64 {
    extend_checksum(0xcbf29ce484222325, bytes)
}

fn extend_checksum(initial: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(initial, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}

fn records_dir(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".d");
    name.into()
}

fn record_path(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("{id:016x}.clip"))
}

fn directory_exists(dir: &Path) -> Result<bool> {
    match dir.symlink_metadata() {
        Ok(meta) if meta.is_dir() => Ok(true),
        Ok(_) => Err(Invalid),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn record_name(name: &str) -> Option<(u64, bool)> {
    let (filename, partial) = name
        .strip_suffix(".part")
        .map_or((name, false), |s| (s, true));
    let stem = filename.strip_suffix(".clip")?;
    if stem.len() != 16 || !stem.as_bytes().iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    Some((u64::from_str_radix(stem, 16).ok()?, partial))
}

fn existing_records(dir: &Path, clear: bool) -> Result<HashSet<u64>> {
    let mut ids = HashSet::new();
    let mut failed = None;
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some((id, partial)) = name.to_str().and_then(record_name) else {
            continue;
        };
        if clear || partial {
            // Unlink only this name, even if replaced by a symlink. One
            // inaccessible item must not prevent deleting all other clips.
            if let Err(error) = fs::remove_file(entry.path()) {
                failed = Some(error);
            }
        } else if !entry.file_type()?.is_file() || !ids.insert(id) {
            return Err(Invalid);
        }
    }
    if let Some(error) = failed {
        return Err(error.into());
    }
    Ok(ids)
}

fn create_private(dir: &Path) -> Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    if !dir.symlink_metadata()?.is_dir() {
        return Err(Invalid);
    }
    Ok(())
}

fn commit(path: &Path, mut bytes: Vec<u8>, tail: &[u8]) -> Result<()> {
    let digest = extend_checksum(checksum(&bytes), tail).to_le_bytes();
    if tail.is_empty() {
        bytes.extend(digest);
    }
    let mut staging = path.as_os_str().to_owned();
    staging.push(".part");
    let temp = PathBuf::from(staging);
    // A prior interruption may have left an uncommitted file. Only one writer
    // owns this archive. Never follow a stale link while creating a new file.
    if let Err(error) = fs::remove_file(&temp)
        && error.kind() != io::ErrorKind::NotFound
    {
        return Err(error.into());
    }
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temp)?;
    let result = (|| {
        file.write_all(&bytes)?;
        if !tail.is_empty() {
            file.write_all(tail)?;
            file.write_all(&digest)?;
        }
        file.sync_data()?;
        fs::rename(&temp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

fn read_checked(path: &Path, limit: usize, header: &[u8]) -> Result<Vec<u8>> {
    // Darwin <sys/fcntl.h> O_NOFOLLOW | O_NONBLOCK. Inspect the opened file
    // itself before allocating, even if the path changed since validation.
    let file = File::options()
        .read(true)
        .custom_flags(0x0100 | 0x0004)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.nlink() != 1 || metadata.len() > limit as u64 {
        return Err(Invalid);
    }
    let mut data = Vec::with_capacity(metadata.len() as usize);
    file.take(metadata.len() + 1).read_to_end(&mut data)?;
    if data.len() != metadata.len() as usize
        || data.len() < header.len() + 8
        || !data.starts_with(header)
    {
        return Err(Invalid);
    }
    let size = data.len() - 8;
    if checksum(&data[..size]).to_le_bytes() != data[size..] {
        return Err(Invalid);
    }
    data.truncate(size);
    Ok(data)
}

pub(super) fn save(history: &History, path: &Path) -> Result<()> {
    history.save_unless_cancelled(path, &AtomicBool::new(false))
}

impl History {
    /// The owner joins a cancelled writer before committing its replacement.
    /// A cancellation may leave unreferenced records for that commit to clear.
    pub fn save_unless_cancelled(&self, path: &Path, cancel: &AtomicBool) -> Result<()> {
        let entries = if self.settings.persistent {
            self.items()
        } else {
            &[]
        };
        write_snapshot(&self.settings, entries, path, cancel)
    }

    /// Export entries and their metadata with neutral preferences. Empty
    /// histories and histories containing a locked board cannot be exported.
    pub fn save_backup(&self, path: &Path) -> Result<()> {
        if !self.settings.locked.is_empty() || self.items().is_empty() {
            return Err(Invalid);
        }
        let settings = Settings {
            persistent: true,
            retention_days: 0,
            limit: MAX_ENTRIES,
            ..Settings::default()
        };
        write_snapshot(&settings, self.items(), path, &AtomicBool::new(false))
    }
}

fn write_snapshot(
    settings: &Settings,
    entries: &[Entry],
    path: &Path,
    cancel: &AtomicBool,
) -> Result<()> {
    let index = encode_index(settings, entries)?;
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    create_private(parent)?;
    let dir = records_dir(path);
    let mut stale = HashSet::new();
    if !entries.is_empty() {
        create_private(&dir)?;
        let permissions = dir.metadata()?.permissions();
        if permissions.mode() & 0o077 != 0 {
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        }
        stale = existing_records(&dir, false)?;
    }
    let mut wrote_records = false;
    for entry in entries {
        if cancel.load(Ordering::Relaxed) {
            return Ok(());
        }
        if !stale.remove(&entry.id) {
            save_record(&record_path(&dir, entry.id), entry)?;
            wrote_records = true;
        }
    }
    // Persist the payload directory entries before publishing the index, and
    // the index rename before reclaiming anything referenced by its predecessor.
    if wrote_records {
        File::open(&dir)?.sync_all()?;
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(());
    }
    commit(path, index, &[])?;
    let parent = File::open(parent)?;
    parent.sync_all()?;
    if entries.is_empty() && directory_exists(&dir)? {
        // Persist opt-out even if a damaged record prevents full cleanup.
        existing_records(&dir, true)?;
        match fs::remove_dir(&dir) {
            Ok(()) => parent.sync_all()?,
            Err(error) if error.kind() == io::ErrorKind::DirectoryNotEmpty => {
                File::open(&dir)?.sync_all()?;
            }
            Err(error) => return Err(error.into()),
        }
    } else if !stale.is_empty() {
        for id in stale {
            fs::remove_file(record_path(&dir, id))?;
        }
        File::open(&dir)?.sync_all()?;
    }
    Ok(())
}
