//! Selection and scrolling are independent of AppKit. Results keep stable IDs
//! so a copy arriving mid-search cannot silently replace the highlighted item.
#![forbid(unsafe_code)]

mod edit;
mod empty;
mod format;
mod queue;
mod ranking;
#[cfg(test)]
mod workload;

use clipboard_core::{Calendar, Filter, History};
pub use edit::TextEdit;
pub use empty::{Recording, empty_message};
pub use format::{age, image_label, size_label};
use ranking::rank;
use std::collections::HashSet;

/// User-facing descriptions indexed by the stable archive IDs.
pub fn shortcut_name(index: usize) -> &'static str {
    const LABELS: [&str; clipboard_core::PANEL_SHORTCUT_COUNT] = ["⇧⌘V", "⌃⇧V", "⌃⌥V", "⌃V"];
    LABELS.get(index).copied().unwrap_or("—")
}

pub const ROWS: usize = 7;
pub const TABS: [Filter; 7] = [
    Filter::All,
    Filter::Pinned,
    Filter::Text,
    Filter::Links,
    Filter::Code,
    Filter::Images,
    Filter::Files,
];

/// Visible ordering and selection, identified by history IDs rather than indices.
/// Fields map to user interface state. Refresh after changing filters or scope.
pub struct Browse {
    pub filter: Filter,
    pub query: String,
    pub board: String,
    pub slots: usize,
    pub suggest_for: Option<String>,
    pub unlocked: Option<String>,
    pub ids: Vec<u64>,
    pub marked: Vec<u64>,
    pub stack: Vec<u64>,
    pub queuing: bool,
    anchor: Option<u64>,
    pub selected: usize,
    pub offset: usize,
}

impl Default for Browse {
    fn default() -> Self {
        Self {
            slots: ROWS,
            suggest_for: None,
            unlocked: None,
            board: String::new(),
            filter: Filter::All,
            query: String::new(),
            ids: vec![],
            marked: vec![],
            stack: vec![],
            queuing: false,
            anchor: None,
            selected: 0,
            offset: 0,
        }
    }
}

impl Browse {
    /// Reconcile selection with the current history. Resolve date queries
    /// through the host's calendar on demand.
    pub fn refresh(&mut self, history: &History, reset: bool, calendar: Calendar) {
        let current = self.current();
        if self.unlocked.as_deref() != Some(self.board.as_str()) {
            self.unlocked = None;
        }
        self.prune_queue(history);
        if self.queuing {
            self.ids.clone_from(&self.stack);
        } else if self.board.is_empty() {
            self.ids = history.search_with_calendar(&self.query, self.filter, "", calendar);
        } else if history.settings.locked.contains(&self.board) && self.unlocked.is_none() {
            self.ids.clear();
        } else {
            self.ids =
                history.search_with_calendar(&self.query, self.filter, &self.board, calendar);
        }
        if !self.queuing
            && let Some(app) = self.suggest_for.as_deref()
        {
            rank(&mut self.ids, history, app);
        }
        if !reset && !self.marked.is_empty() {
            let valid: HashSet<_> = self.ids.iter().copied().collect();
            self.marked.retain(|id| valid.contains(id));
        }
        if reset {
            self.unmark();
            self.offset = 0;
            self.select(0);
        } else {
            self.select(
                self.ids
                    .iter()
                    .position(|id| Some(*id) == current)
                    .unwrap_or(self.selected),
            );
        }
    }

    pub fn current(&self) -> Option<u64> {
        self.ids.get(self.selected).copied()
    }

    /// Carry references to a replacement's fresh history ID across the next
    /// refresh, including the starting point for extending a range with Shift.
    pub fn replace_id(&mut self, old: u64, new: u64) {
        for id in self
            .ids
            .iter_mut()
            .chain(&mut self.marked)
            .chain(&mut self.stack)
            .chain(&mut self.anchor)
        {
            if *id == old {
                *id = new;
            }
        }
    }

    pub fn select(&mut self, index: usize) {
        self.selected = index.min(self.ids.len().saturating_sub(1));
        self.offset = self
            .offset
            .min(self.ids.len().saturating_sub(self.slots))
            .clamp(
                (self.selected + 1).saturating_sub(self.slots),
                self.selected,
            );
    }

    pub fn step(&mut self, delta: isize) {
        self.select(self.selected.saturating_add_signed(delta));
    }

    pub fn unmark(&mut self) {
        self.anchor = None;
        self.marked.clear();
    }

    pub fn selection(&self) -> Vec<u64> {
        if self.marked.is_empty() {
            self.current().into_iter().collect()
        } else {
            self.marked.clone()
        }
    }

    pub fn choose(&mut self, index: usize, extend: bool, toggle: bool) {
        if self.ids.is_empty() {
            self.unmark();
            return;
        }
        let previous = self.current();
        self.select(index);
        if extend {
            let Some(start) = self.anchor.or(previous) else {
                return;
            };
            self.anchor = Some(start);
            let at = self
                .ids
                .iter()
                .position(|id| *id == start)
                .unwrap_or(self.selected);
            self.marked = self.ids[at.min(self.selected)..=at.max(self.selected)].to_vec();
        } else if toggle {
            self.anchor = None;
            if self.marked.is_empty() {
                self.marked.extend(previous)
            }
            if let Some(id) = self.current() {
                if self.marked.contains(&id) {
                    self.marked.retain(|x| *x != id);
                    if let Some(index) = self
                        .marked
                        .last()
                        .and_then(|last| self.ids.iter().position(|x| x == last))
                    {
                        self.select(index)
                    }
                } else {
                    self.marked.push(id)
                }
            }
        } else {
            self.unmark()
        }
    }

    pub fn next_filter(&mut self, backwards: bool) {
        let index = TABS
            .iter()
            .position(|t| *t == self.filter)
            .unwrap_or_default();
        self.filter = TABS[(index + if backwards { TABS.len() - 1 } else { 1 }) % TABS.len()];
    }
}

#[cfg(test)]
mod tests;
