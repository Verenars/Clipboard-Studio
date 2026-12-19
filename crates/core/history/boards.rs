//! Pinboard names, pin lifetime and the visibility of protected entries.
//! The host controls authentication and discards its authorization on blur.

use super::{Content, Entry, History, MAX_BOARD_CHARS, epoch_seconds, search};
use std::collections::HashSet;

impl History {
    /// Set a UI lock only for an existing named board. Authentication and
    /// temporary reveal state belong to the controller, never to the archive.
    pub fn set_locked(&mut self, name: &str, locked: bool) -> bool {
        let key = search::fold(name.trim());
        if key.is_empty() {
            return false;
        }
        let Some(board) = self
            .entries
            .iter()
            .map(|entry| &entry.board)
            .find(|board| !board.is_empty() && search::fold(board) == key)
        else {
            return false;
        };
        if self.settings.locked.contains(board) == locked {
            return false;
        }
        if locked {
            self.settings.locked.push(board.clone());
        } else {
            self.settings.locked.retain(|item| item != board);
        }
        true
    }

    pub fn is_locked(&self, id: u64) -> bool {
        self.get(id)
            .is_some_and(|entry| self.settings.protects(entry))
    }

    /// A successful authentication reveals exactly the named board. The caller
    /// passes None immediately on focus loss or a change of board.
    pub fn visible(&self, id: u64, unlocked: Option<&str>) -> bool {
        self.get(id).is_some_and(|entry| {
            !self.settings.protects(entry) || unlocked == Some(entry.board.as_str())
        })
    }

    /// A paste target may discard rich text or re-encode its formatting. Never
    /// create a public copy merely because the plain text lost its styling.
    pub(super) fn repeats_locked(&self, content: &Content, except: Option<u64>) -> bool {
        !self.settings.locked.is_empty()
            && self.entries.iter().any(|entry| {
                Some(entry.id) != except
                    && self.settings.protects(entry)
                    && entry.content.payload() == content.payload()
            })
    }

    pub fn toggle_pin(&mut self, id: u64) -> bool {
        self.toggle_pins(&[id], |_| true)
    }

    /// Pin a mixed selection, or unpin an entirely pinned selection. Confirm
    /// any immediate removals before changing even one card or board name.
    pub fn toggle_pins(&mut self, ids: &[u64], confirm: impl FnOnce(usize) -> bool) -> bool {
        let lookup = (ids.len() > 16).then(|| ids.iter().copied().collect::<HashSet<_>>());
        let selected = |entry: &Entry| {
            lookup
                .as_ref()
                .map_or_else(|| ids.contains(&entry.id), |set| set.contains(&entry.id))
                && !self.settings.protects(entry)
        };
        let pin = self
            .entries
            .iter()
            .any(|entry| !entry.pinned && selected(entry));
        let now = epoch_seconds();
        if !pin {
            let mut keep = self.retention(now, |entry| entry.pinned && !selected(entry));
            // Visit all entries to account for newer cards consuming space.
            let removed = self
                .entries
                .iter()
                .filter(|e| !keep(e) && selected(e))
                .count();
            if removed > 0 && !confirm(removed) {
                return false;
            }
        }
        let mut changed = false;
        for entry in &mut self.entries {
            if entry.pinned == pin || !selected(entry) {
                continue;
            }
            changed = true;
            entry.pinned = pin;
            if !pin {
                entry.board.clear();
                entry.metadata_changed();
            }
        }
        if changed {
            self.trim(now);
        }
        changed
    }

    /// Assigning a board pins the item. Removing just the label keeps the pin.
    /// Reuse the spelling of an existing label when accents or case differ.
    pub fn assign_board(&mut self, id: u64, name: &str) -> bool {
        let Some(pos) = self.entries.iter().position(|item| item.id == id) else {
            return false;
        };
        if self.settings.protects(&self.entries[pos]) {
            return false;
        }
        let label = super::bounded_name(name, MAX_BOARD_CHARS);
        let folded = search::fold(&label);
        let board = if folded.is_empty() {
            String::new()
        } else {
            self.entries
                .iter()
                .find(|item| !item.board.is_empty() && search::fold(&item.board) == folded)
                .map_or(label, |item| item.board.clone())
        };
        let entry = &mut self.entries[pos];
        if entry.board == board {
            return false;
        }
        entry.pinned |= !board.is_empty();
        entry.board = board;
        entry.metadata_changed();
        self.capture = None;
        true
    }

    /// Only non-empty pinboards are visible, sorted by their search spelling.
    pub fn boards(&self) -> Vec<String> {
        let unique: std::collections::HashSet<_> = self
            .entries
            .iter()
            .map(|entry| entry.board.as_str())
            .filter(|name| !name.is_empty())
            .collect();
        let mut names: Vec<_> = unique
            .into_iter()
            .map(|name| (search::fold(name), name))
            .collect();
        // The original name breaks ties between equal folded keys so that
        // display order does not depend on the set's randomized iteration.
        names.sort_unstable();
        names.into_iter().map(|(_, name)| name.to_owned()).collect()
    }
}
