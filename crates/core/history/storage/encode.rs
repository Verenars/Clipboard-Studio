//! Versioned index encoding and immutable per-clip payload records.

use super::{INDEX, Invalid, MAX_EXCLUDED, PAYLOAD, Result, VERSION, commit};
use crate::history::{
    Content, Entry, MAX_APP_BYTES, MAX_BOARD_CHARS, MAX_ENTRIES, MAX_LABEL_CHARS, Rich, Settings,
};
use std::path::Path;

fn append(out: &mut Vec<u8>, data: &[u8]) {
    // Field sizes are bounded by MAX_CLIP_BYTES or MAX_APP_BYTES.
    out.extend((data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
}

pub(super) fn save_record(path: &Path, entry: &Entry) -> Result<()> {
    const INLINE: usize = 4096;
    let mut out = Vec::with_capacity(entry.bytes.min(INLINE) + 64);
    out.extend(PAYLOAD);
    out.extend(entry.id.to_le_bytes());
    let tail: &[u8] = match &*entry.content {
        Content::Text { plain, rich } => {
            out.push(match rich {
                None => 0,
                Some(Rich::Rtf(_)) => 1,
                Some(Rich::Html(_)) => 2,
            });
            if let Some(Rich::Html(data) | Rich::Rtf(data)) = rich {
                append(&mut out, plain.as_bytes());
                data
            } else {
                plain.as_bytes()
            }
        }
        Content::Image { data, png } => {
            out.push(if *png { 3 } else { 4 });
            data
        }
        Content::Files(urls) => {
            out.push(5);
            out.extend((urls.len() as u32).to_le_bytes());
            for url in urls {
                append(&mut out, url.as_bytes());
            }
            return commit(path, out, &[]);
        }
    };
    // One write for short clips. Borrow large payloads directly from the
    // immutable entry so an 8 MiB image needs no second 8 MiB allocation.
    if tail.len() <= INLINE {
        append(&mut out, tail);
        commit(path, out, &[])
    } else {
        out.extend((tail.len() as u32).to_le_bytes());
        commit(path, out, tail)
    }
}

pub(super) fn encode_index(settings: &Settings, entries: &[Entry]) -> Result<Vec<u8>> {
    if entries.len() > MAX_ENTRIES
        || settings.excluded.len() > MAX_EXCLUDED
        || settings
            .excluded
            .iter()
            .any(|app| app.len() > MAX_APP_BYTES)
        || !(1..=MAX_ENTRIES).contains(&settings.limit)
    {
        return Err(Invalid);
    }
    let mut out = INDEX.to_vec();
    out.push(VERSION);
    out.extend([
        settings.paused as u8,
        settings.persistent as u8,
        settings.capture_images as u8,
        settings.skip_secrets as u8,
        settings.direct as u8,
        settings.compact as u8,
    ]);
    out.extend(settings.retention_days.to_le_bytes());
    out.extend((settings.shortcut as u64).to_le_bytes());
    out.extend((settings.limit as u32).to_le_bytes());
    out.extend((settings.excluded.len() as u32).to_le_bytes());
    for app in &settings.excluded {
        append(&mut out, app.as_bytes());
    }
    out.extend((entries.len() as u32).to_le_bytes());
    for entry in entries {
        if matches!(entry.id, 0 | u64::MAX)
            || entry.source.len() > MAX_APP_BYTES
            || !entry.pinned && !entry.board.is_empty()
            || entry.board.chars().count() > MAX_BOARD_CHARS
            || entry.label.chars().count() > MAX_LABEL_CHARS
            || entry
                .board
                .chars()
                .chain(entry.label.chars())
                .any(char::is_control)
        {
            return Err(Invalid);
        }
        out.extend(entry.id.to_le_bytes());
        out.extend(entry.timestamp.to_le_bytes());
        out.push(entry.pinned as u8);
        append(&mut out, entry.source.as_bytes());
        append(&mut out, entry.board.as_bytes());
        append(&mut out, entry.label.as_bytes());
    }
    // Board names are private history metadata, not ordinary preferences.
    // A RAM-only save must leave no board names (locked or otherwise) on disk.
    let locked = if settings.persistent {
        settings.locked.as_slice()
    } else {
        &[]
    };
    if locked.len() > MAX_ENTRIES {
        return Err(Invalid);
    }
    out.extend((locked.len() as u32).to_le_bytes());
    for board in locked {
        if board.is_empty()
            || board.chars().count() > MAX_BOARD_CHARS
            || board.chars().any(char::is_control)
        {
            return Err(Invalid);
        }
        append(&mut out, board.as_bytes());
    }
    Ok(out)
}
