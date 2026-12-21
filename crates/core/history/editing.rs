//! Metadata changes, immutable replacement IDs and ordered undo.

use super::{
    Content, Entry, History, MAX_ENTRIES, MAX_HISTORY_BYTES, MAX_LABEL_CHARS, Refusal,
    epoch_seconds, search,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// A single-use undo token. Only the controller retains it, never the archive.
pub struct Removed {
    entry: Entry,
    older: usize,
}

/// A Fenwick tree of occupied positions, numbered from the oldest card.
/// It lets a selection in any order produce the same relative offsets as
/// repeated removals, without moving every later entry on each operation.
struct Positions(Vec<usize>);

impl Positions {
    fn new(len: usize) -> Self {
        Self((0..=len).map(usize::isolate_lowest_one).collect())
    }

    fn remove(&mut self, index: usize) -> usize {
        let mut older = 0;
        let mut i = index;
        while i != 0 {
            older += self.0[i];
            i &= i - 1;
        }
        i = index + 1;
        while i < self.0.len() {
            self.0[i] -= 1;
            i += i.isolate_lowest_one();
        }
        older
    }

    /// Select the zero-based rank among positions still available.
    fn locate(&self, mut rank: usize) -> usize {
        let mut index = 0;
        let mut step = self.0.len().next_power_of_two() / 2;
        while step > 0 {
            let next = index + step;
            if next < self.0.len() && self.0[next] <= rank {
                rank -= self.0[next];
                index = next;
            }
            step /= 2;
        }
        index
    }
}

impl History {
    /// Rename without modifying the actual clipboard representations.
    pub fn rename(&mut self, id: u64, value: &str) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) else {
            return false;
        };
        let label = super::bounded_name(value, MAX_LABEL_CHARS);
        if entry.label == label {
            return false;
        }
        entry.label = label;
        entry.metadata_changed();
        true
    }

    /// Editing keeps the item's position and metadata but needs a fresh ID:
    /// archive payloads are immutable, and a view may cache the previous ID.
    ///
    /// # Errors
    /// Reports a missing card, a duplicate, a secret or a size violation. The
    /// history is unchanged.
    pub fn replace(&mut self, id: u64, content: Content) -> Result<u64, Refusal> {
        let bytes = content.validated_size()?;
        if self.repeats_locked(&content, Some(id)) {
            return Err(Refusal::Locked);
        }
        if self.settings.withholds(&content) {
            return Err(Refusal::Secret);
        }
        let pos = self
            .entries
            .iter()
            .position(|entry| entry.id == id)
            .ok_or(Refusal::Missing)?;
        let mut used = bytes;
        for item in self.entries.iter().filter(|item| item.id != id) {
            if item.bytes == bytes && *item.content == content {
                return Err(Refusal::Duplicate);
            }
            used += item.bytes;
        }
        if used > MAX_HISTORY_BYTES {
            return Err(Refusal::Full);
        }
        let fresh = self.next_id().ok_or(Refusal::Full)?;
        let entry = &mut self.entries[pos];
        entry.id = fresh;
        entry.bytes = bytes;
        (entry.kind, entry.rgb) = search::classify(&content);
        entry.content = Arc::new(content);
        entry.index = Arc::default();
        self.capture = None;
        Ok(fresh)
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

    /// Remove each eligible ID once, retaining request order for undo priority.
    pub fn take_many(&mut self, ids: &[u64]) -> Vec<Removed> {
        if ids.len() <= 4 {
            return ids.iter().filter_map(|&id| self.take(id)).collect();
        }
        let mut selected: HashMap<_, _> = ids.iter().map(|&id| (id, None)).collect();
        let locked = (self.settings.locked.len() > 8).then(|| {
            self.settings
                .locked
                .iter()
                .map(String::as_str)
                .collect::<HashSet<_>>()
        });
        let len = self.entries.len();
        let original = std::mem::take(&mut self.entries);
        self.entries.reserve(len.saturating_sub(selected.len()));
        for (i, entry) in original.into_iter().enumerate() {
            if let Some(slot) = selected.get_mut(&entry.id)
                && !locked.as_ref().map_or_else(
                    || self.settings.protects(&entry),
                    |set| !entry.board.is_empty() && set.contains(entry.board.as_str()),
                )
            {
                *slot = Some(Removed {
                    entry,
                    older: len - i - 1,
                });
            } else {
                self.entries.push(entry);
            }
        }
        if len == self.entries.len() {
            return Vec::new();
        }
        self.capture = None;
        let mut positions = Positions::new(len);
        let mut removed = Vec::with_capacity(len - self.entries.len());
        for id in ids {
            if let Some(Some(mut card)) = selected.remove(id) {
                card.older = positions.remove(card.older);
                removed.push(card);
            }
        }
        removed
    }

    /// Restore without evicting another card. A fresh copy keeps its own
    /// source, search index and recency, and inherits any missing pin or board.
    pub fn restore(&mut self, removed: Removed) -> bool {
        self.restore_id(removed).is_some()
    }

    /// Undo a selection in reverse removal order. Each success maps the old
    /// ID to the actual card, which can be a newer copy with a different ID.
    pub fn restore_many(&mut self, removed: Vec<Removed>) -> Vec<(u64, u64)> {
        let mut restored = Vec::with_capacity(removed.len());
        if removed.len() <= 4 || !self.can_merge_all(&removed) {
            for card in removed.into_iter().rev() {
                let old = card.entry.id;
                if let Some(id) = self.restore_id(card) {
                    restored.push((old, id));
                }
            }
            return restored;
        }
        // Reconstruct the final layout by simulating the removals on empty
        // positions. Remaining history fills the gaps in its current order.
        let total = self.entries.len() + removed.len();
        let mut positions = Positions::new(total);
        let mut layout = vec![None; total];
        for (i, card) in removed.into_iter().enumerate() {
            let index = positions.locate(card.older.min(total - i - 1));
            positions.remove(index);
            self.last_id = self.last_id.max(card.entry.id);
            restored.push((card.entry.id, card.entry.id));
            layout[total - index - 1] = Some(card.entry);
        }
        self.capture = None;
        let mut retained = std::mem::take(&mut self.entries).into_iter();
        self.entries = layout
            .into_iter()
            .filter_map(|slot| slot.or_else(|| retained.next()))
            .collect();
        restored.reverse();
        restored
    }

    /// The fast merge needs no metadata reconciliation or skipped insertions.
    /// A sample collision always defers to the exact single-item comparison.
    fn can_merge_all(&self, removed: &[Removed]) -> bool {
        let total = self.entries.len() + removed.len();
        if total > self.settings.limit.clamp(1, MAX_ENTRIES) {
            return false;
        }
        let lifetime = self.settings.retention_days.saturating_mul(86_400);
        let now = epoch_seconds();
        if lifetime != 0
            && removed
                .iter()
                .any(|r| !r.entry.pinned && now.saturating_sub(r.entry.timestamp) >= lifetime)
        {
            return false;
        }
        let locked = self
            .settings
            .locked
            .iter()
            .map(|name| search::fold(name))
            .collect::<HashSet<_>>();
        let mut ids = HashSet::with_capacity(total);
        let mut samples = HashSet::with_capacity(total);
        let mut boards = HashMap::new();
        let mut bytes = 0;
        for (i, entry) in self
            .entries
            .iter()
            .chain(removed.iter().map(|r| &r.entry))
            .enumerate()
        {
            bytes += entry.bytes;
            if bytes > MAX_HISTORY_BYTES
                || !ids.insert(entry.id)
                || !samples.insert(entry.content.sample())
            {
                return false;
            }
            if !entry.board.is_empty() {
                let key = search::fold(&entry.board);
                // Older archives can carry untrimmed names. Let assign_board
                // canonicalize them just as for a single-item undo.
                if i >= self.entries.len()
                    && (key.is_empty()
                        || entry.board.trim() != entry.board
                        || locked.contains(&key))
                {
                    return false;
                }
                let canonical = boards.entry(key).or_insert(entry.board.as_str());
                if *canonical != entry.board {
                    return false;
                }
            }
        }
        true
    }

    fn restore_id(&mut self, removed: Removed) -> Option<u64> {
        let Removed { mut entry, older } = removed;
        if self.repeats_locked(&entry.content, None) {
            return None;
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
                return Some(current.id);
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
                return None;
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
        Some(id)
    }
}
