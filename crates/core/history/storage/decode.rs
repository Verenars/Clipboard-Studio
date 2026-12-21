//! Bounded decoding for current and earlier archive versions. Validate records
//! before exposing a complete history, including the aggregate byte limit.

use super::{
    INDEX, Invalid, MAX_EXCLUDED, MAX_INDEX_BYTES, MAX_RECORD_BYTES, PAYLOAD, Result, VERSION,
    directory_exists, read_checked, record_name, record_path, records_dir,
};
use crate::history::{
    Content, Entry, History, MAX_APP_BYTES, MAX_BOARD_CHARS, MAX_CLIP_BYTES, MAX_ENTRIES,
    MAX_FILES, MAX_HISTORY_BYTES, MAX_LABEL_CHARS, Rich, Settings,
};
use std::collections::HashSet;
use std::path::Path;
use std::{fs, io};

/// Checked length-prefixed decoding. Never allocate based on a length field
/// until the bytes are present and the field satisfies its individual limit.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        self.0.split_off(..count).ok_or(Invalid)
    }

    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn flag(&mut self) -> Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Invalid),
        }
    }

    fn number(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| Invalid)?,
        ))
    }

    fn count(&mut self, max: usize) -> Result<usize> {
        let size = u32::from_le_bytes(self.take(4)?.try_into().map_err(|_| Invalid)?) as usize;
        (size <= max).then_some(size).ok_or(Invalid)
    }

    fn data(&mut self, max: usize) -> Result<&'a [u8]> {
        let count = self.count(max)?;
        self.take(count)
    }

    fn text(&mut self, max: usize) -> Result<String> {
        std::str::from_utf8(self.data(max)?)
            .map(str::to_owned)
            .map_err(|_| Invalid)
    }

    fn strings(&mut self, max_count: usize, max_bytes: usize) -> Result<Vec<String>> {
        (0..self.count(max_count)?)
            .map(|_| self.text(max_bytes))
            .collect()
    }

    fn label(&mut self, max_chars: usize) -> Result<String> {
        let value = self.text(4 * max_chars)?;
        if value.chars().count() > max_chars || value.chars().any(char::is_control) {
            return Err(Invalid);
        }
        Ok(value)
    }

    fn finish(self) -> Result<()> {
        self.0.is_empty().then_some(()).ok_or(Invalid)
    }

    fn settings(&mut self) -> Result<Settings> {
        let settings = Settings {
            paused: self.flag()?,
            persistent: self.flag()?,
            capture_images: self.flag()?,
            skip_secrets: self.flag()?,
            direct: self.flag()?,
            compact: self.flag()?,
            retention_days: self.number()?,
            shortcut: usize::try_from(self.number()?).map_err(|_| Invalid)?,
            limit: self.count(MAX_ENTRIES)?,
            excluded: self.strings(MAX_EXCLUDED, MAX_APP_BYTES)?,
            locked: Vec::new(),
        };
        (settings.limit > 0).then_some(settings).ok_or(Invalid)
    }
}

fn load_record(dir: &Path, id: u64) -> Result<Content> {
    let mut bytes = read_checked(&record_path(dir, id), MAX_RECORD_BYTES, PAYLOAD)?;
    let mut input = Reader(&bytes[PAYLOAD.len()..]);
    if input.number()? != id {
        return Err(Invalid);
    }
    let tag = input.byte()?;
    if tag > 5 {
        return Err(Invalid);
    }
    if tag == 5 {
        let urls = input.strings(MAX_FILES, MAX_CLIP_BYTES)?;
        input.finish()?;
        return Ok(Content::Files(urls));
    }
    let plain = if matches!(tag, 1 | 2) {
        input.text(MAX_CLIP_BYTES)?
    } else {
        String::new()
    };
    let length = input.data(MAX_CLIP_BYTES)?.len();
    input.finish()?;
    // Reuse the checked allocation for the last (usually largest) field.
    bytes.drain(..bytes.len() - length);
    if plain.len() > length.max(4096) {
        bytes.shrink_to_fit();
    }
    match tag {
        0 => Ok(Content::Text {
            plain: String::from_utf8(bytes).map_err(|_| Invalid)?,
            rich: None,
        }),
        1 | 2 => Ok(Content::Text {
            plain,
            rich: Some(if tag == 1 {
                Rich::Rtf(bytes)
            } else {
                Rich::Html(bytes)
            }),
        }),
        3 | 4 => Ok(Content::Image {
            data: bytes,
            png: tag == 3,
        }),
        _ => Err(Invalid),
    }
}

pub(in crate::history) fn load(path: &Path) -> Result<History> {
    let dir = records_dir(path);
    if let Err(error) = path.symlink_metadata() {
        if error.kind() != io::ErrorKind::NotFound {
            return Err(error.into());
        }
        // A lost index must never turn a populated archive into first launch:
        // the automatic preferences save would immediately erase its records.
        if directory_exists(&dir)? {
            for entry in fs::read_dir(&dir)? {
                if let Some((_, false)) = entry?.file_name().to_str().and_then(record_name) {
                    return Err(Invalid);
                }
            }
        }
        return Ok(History::new());
    }
    let bytes = read_checked(path, MAX_INDEX_BYTES, INDEX)?;
    let mut input = Reader(&bytes[INDEX.len()..]);
    let version = input.byte()?;
    if !(2..=VERSION).contains(&version) {
        return Err(Invalid);
    }
    let settings = input.settings()?;
    let count = input.count(if settings.persistent { MAX_ENTRIES } else { 0 })?;
    if count > 0 && !directory_exists(&dir)? {
        return Err(Invalid);
    }
    let mut history = History {
        settings,
        ..History::new()
    };
    let mut ids = HashSet::with_capacity(count);
    let mut remaining = MAX_HISTORY_BYTES;
    for _ in 0..count {
        let id = input.number()?;
        if id == 0 || id == u64::MAX || !ids.insert(id) {
            return Err(Invalid);
        }
        let timestamp = input.number()?;
        let pinned = input.flag()?;
        let source = input.text(MAX_APP_BYTES)?;
        let board = input.label(MAX_BOARD_CHARS)?;
        if !pinned && !board.is_empty() {
            return Err(Invalid);
        }
        let label = if version >= 3 {
            input.label(MAX_LABEL_CHARS)?
        } else {
            String::new()
        };
        let content = load_record(&dir, id)?;
        let bytes = content.validated_size().map_err(|_| Invalid)?;
        remaining = remaining.checked_sub(bytes).ok_or(Invalid)?;
        history.last_id = history.last_id.max(id);
        history.entries.push(Entry {
            board,
            label,
            ..Entry::new(id, content, source, timestamp, pinned, bytes)
        });
    }
    if version >= 4 {
        let num_locks = input.count(if history.settings.persistent {
            MAX_ENTRIES
        } else {
            0
        })?;
        if num_locks > 0 {
            let mut boards: HashSet<_> = history
                .entries
                .iter()
                .map(|item| item.board.as_str())
                .filter(|board| !board.is_empty())
                .collect();
            for _ in 0..num_locks {
                let board = input.label(MAX_BOARD_CHARS)?;
                // Discard orphan names and duplicate lock records at load.
                if boards.remove(board.as_str()) {
                    history.settings.locked.push(board);
                }
            }
        }
    }
    input.finish()?;
    history.purge_expired();
    Ok(history)
}
