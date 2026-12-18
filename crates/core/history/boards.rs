//! Pinboard names, pin lifetime and the visibility of protected entries.
//! The host controls authentication and discards its authorization on blur.

use super::{Content, History, MAX_BOARD_CHARS, search};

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
        if !self.settings.locked.is_empty() && self.is_locked(id) {
            return false;
        }
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
            entry.pinned = !entry.pinned;
            if !entry.pinned {
                entry.board.clear();
                entry.metadata_changed();
            }
            self.capture = None;
            self.purge_expired();
            true
        } else {
            false
        }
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
        let label: String = name
            .trim()
            .chars()
            .filter(|ch| !ch.is_control())
            .take(MAX_BOARD_CHARS)
            .collect();
        let label = label.trim();
        let folded = search::fold(label);
        let board = if folded.is_empty() {
            String::new()
        } else {
            self.entries
                .iter()
                .find(|item| !item.board.is_empty() && search::fold(&item.board) == folded)
                .map_or_else(|| label.to_owned(), |item| item.board.clone())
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
