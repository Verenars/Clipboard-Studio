//! Merge validated backup contents without importing preferences or evicting
//! existing clips. References used for duplicate checks never clone payloads.

use super::{History, MAX_ENTRIES, MAX_HISTORY_BYTES, epoch_seconds, search};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

impl History {
    /// Accept newest eligible backup entries first, up to the unused capacity.
    /// Assign fresh IDs so a backup never aliases an existing archive record.
    /// Choosing a backup is explicit, so a pause of automatic capture does not
    /// turn it into a silent no-op.
    pub fn merge_import(&mut self, source: &History) -> usize {
        let limit = self.settings.limit.clamp(1, MAX_ENTRIES);
        if !source.settings.locked.is_empty() || self.entries.len() >= limit {
            return 0;
        }

        let now = epoch_seconds();
        let lifetime = self.settings.retention_days.saturating_mul(86_400);
        let used = self.entries.iter().map(|e| e.bytes).sum::<usize>();
        let mut remaining = MAX_HISTORY_BYTES.saturating_sub(used);
        let mut seen: HashSet<_> = self.entries.iter().map(|e| &*e.content).collect();
        let locked: HashSet<_> = self
            .settings
            .locked
            .iter()
            .map(|name| search::fold(name.trim()))
            .collect();
        let protected: HashSet<_> = self
            .entries
            .iter()
            .filter(|e| {
                !locked.is_empty()
                    && !e.board.is_empty()
                    && locked.contains(&search::fold(e.board.trim()))
            })
            .map(|e| e.content.payload())
            .collect();
        let mut boards: HashMap<_, _> = self
            .entries
            .iter()
            .map(|e| e.board.as_str())
            .filter(|name| !name.is_empty())
            .map(|name| (search::fold(name.trim()), name))
            .collect();
        let mut accepted = Vec::new();

        for item in &source.entries {
            if self.entries.len() + accepted.len() >= limit || remaining == 0 {
                break;
            }
            if item.bytes > remaining
                || (!item.pinned && lifetime != 0 && now.saturating_sub(item.timestamp) >= lifetime)
                || !self.settings.accepts(&item.content, &item.source)
                || protected.contains(&item.content.payload())
            {
                continue;
            }
            // Backup labels may predate canonicalization. Never create a
            // public lookalike of a locked board via whitespace or accents.
            let board = item.board.trim();
            let key = (!item.board.is_empty()).then(|| search::fold(board));
            if key
                .as_ref()
                .is_some_and(|k| k.is_empty() || locked.contains(k))
                || !seen.insert(&*item.content)
            {
                continue;
            }
            let mut entry = item.clone();
            if let Some(key) = key {
                let canonical = *boards.entry(key).or_insert(board);
                if entry.board != canonical {
                    entry.board = canonical.to_owned();
                    entry.metadata_changed();
                }
            }
            remaining -= item.bytes;
            accepted.push(entry);
        }

        let before = self.entries.len();
        for mut entry in accepted {
            let Some(id) = self.next_id() else { break };
            entry.id = id;
            self.entries.push(entry);
        }
        if self.entries.len() > before {
            self.entries.sort_by_key(|entry| Reverse(entry.timestamp));
        }
        self.entries.len() - before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Content;

    fn add(h: &mut History, value: &str) -> Result<u64, &'static str> {
        h.push(
            Content::Text {
                plain: value.into(),
                rich: None,
            },
            "Test".into(),
        )
        .map_err(|_| "push")
    }

    #[test]
    fn imported_alias_cannot_create_an_unlocked_copy_of_a_private_board() -> Result<(), &'static str>
    {
        let mut local = History::new();
        let id = add(&mut local, "local")?;
        assert!(local.assign_board(id, "İş"));
        assert!(local.set_locked("İş", true));
        let mut source = History::new();
        add(&mut source, "private")?;
        source.entries[0].pinned = true;
        source.entries[0].board = "  IS  ".into();
        assert_eq!(local.merge_import(&source), 0);
        assert_eq!(local.boards(), ["İş"]);
        Ok(())
    }

    #[test]
    fn rejected_duplicate_does_not_choose_imported_board_spelling() -> Result<(), &'static str> {
        let mut local = History::new();
        add(&mut local, "known")?;
        let mut source = History::new();
        let accepted = add(&mut source, "new")?;
        assert!(source.assign_board(accepted, "İş"));
        add(&mut source, "known")?;
        source.entries[0].pinned = true;
        source.entries[0].board = "IS".into();
        assert_eq!(local.merge_import(&source), 1);
        assert_eq!(local.boards(), ["İş"]);
        Ok(())
    }
}
