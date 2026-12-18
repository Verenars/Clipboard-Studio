//! Metadata changes, immutable replacement IDs and single-card undo.

use super::{
    Content, Entry, History, MAX_ENTRIES, MAX_HISTORY_BYTES, MAX_LABEL_CHARS, epoch_seconds, search,
};
use std::sync::Arc;

/// A single-use undo token. Only the controller retains it, never the archive.
pub struct Removed {
    entry: Entry,
    older: usize,
}

impl History {
    /// Rename without modifying the actual clipboard representations.
    pub fn rename(&mut self, id: u64, value: &str) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) else {
            return false;
        };
        let label: String = value
            .trim()
            .chars()
            .filter(|ch| !ch.is_control())
            .take(MAX_LABEL_CHARS)
            .collect();
        let label = label.trim();
        if entry.label == label {
            return false;
        }
        entry.label = label.to_owned();
        entry.metadata_changed();
        true
    }

    /// Editing keeps the item's position and metadata but needs a fresh ID:
    /// archive payloads are immutable, and a view may cache the previous ID.
    /// Reject duplicates, unsafe text and size violations without removing data.
    pub fn replace(&mut self, id: u64, content: Content) -> Option<u64> {
        let bytes = content.validated_size()?;
        if self.repeats_locked(&content, Some(id)) {
            return None;
        }
        if self.settings.skip_secrets
            && matches!(&content, Content::Text { plain, .. } if search::sensitive(plain))
        {
            return None;
        }
        let pos = self.entries.iter().position(|entry| entry.id == id)?;
        let mut remaining = MAX_HISTORY_BYTES;
        for item in self.entries.iter().filter(|item| item.id != id) {
            if item.bytes == bytes && *item.content == content {
                return None;
            }
            remaining = remaining.checked_sub(item.bytes)?;
        }
        if bytes > remaining {
            return None;
        }
        let fresh = self.next_id()?;
        let entry = &mut self.entries[pos];
        entry.id = fresh;
        entry.bytes = bytes;
        (entry.kind, entry.rgb) = search::classify(&content);
        entry.content = Arc::new(content);
        entry.index = Arc::default();
        self.capture = None;
        Some(fresh)
    }

    /// Count from the oldest end so new arrivals stay ahead of a restored card.
    pub fn take(&mut self, id: u64) -> Option<Removed> {
        let pos = self.entries.iter().position(|entry| entry.id == id)?;
        if self.settings.protects(&self.entries[pos]) {
            return None;
        }
        let entry = self.entries.remove(pos);
        self.capture = None;
        self.release_spare_capacity();
        Some(Removed {
            entry,
            older: self.entries.len() - pos,
        })
    }

    /// Restore without evicting another card. A fresh copy keeps its own
    /// source, search index and recency, and inherits any missing pin or board.
    pub fn restore(&mut self, removed: Removed) -> bool {
        let Removed { mut entry, older } = removed;
        if self.repeats_locked(&entry.content, None) {
            return false;
        }
        self.capture = None;
        let board = std::mem::take(&mut entry.board);
        let id = if let Some(current) = self
            .entries
            .iter_mut()
            .find(|current| current.bytes == entry.bytes && current.content == entry.content)
        {
            current.pinned |= entry.pinned;
            if current.label.is_empty() && !entry.label.is_empty() {
                current.label = entry.label;
                current.metadata_changed();
            }
            if !current.board.is_empty() {
                return true;
            }
            current.id
        } else {
            let lifetime = self.settings.retention_days.saturating_mul(86_400);
            let expired =
                lifetime > 0 && epoch_seconds().saturating_sub(entry.timestamp) >= lifetime;
            if (expired && !entry.pinned)
                || self.entries.len() >= self.settings.limit.clamp(1, MAX_ENTRIES)
                || self.entries.iter().map(|e| e.bytes).sum::<usize>() + entry.bytes
                    > MAX_HISTORY_BYTES
                || self.get(entry.id).is_some()
            {
                return false;
            }
            let id = entry.id;
            self.last_id = self.last_id.max(id);
            self.entries
                .insert(self.entries.len().saturating_sub(older), entry);
            id
        };
        if !board.is_empty() {
            self.assign_board(id, &board);
        }
        true
    }
}
