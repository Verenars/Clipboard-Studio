//! Ten-second deletion undo. Queue entries carry IDs only, never payloads.
use super::*;
use std::collections::{HashMap, HashSet};

pub(super) struct Deletion {
    cards: Vec<Removed>,
    pub(super) queue: Vec<u64>,
}

impl App {
    pub(super) fn remove_cards(&mut self, ids: Vec<u64>) {
        let cards = self.history.take_many(&ids);
        if cards.is_empty() {
            return;
        }
        self.notice(format!(
            "{} kart silindi. 10 saniye içinde geri al   ⌘Z",
            cards.len()
        ));
        let deletion = Deletion {
            cards,
            queue: self.browse.stack.clone(),
        };
        self.undo = Some((deletion, Instant::now()));
    }

    pub(super) fn undo_deletion(&mut self) {
        let Some((deleted, time)) = self.undo.take() else {
            return;
        };
        if time.elapsed() >= Duration::from_secs(10) {
            return;
        }
        let count = deleted.cards.len();
        let restored = self.history.restore_many(deleted.cards);
        let n = restored.len();
        restore_queue(&mut self.browse.stack, &deleted.queue, restored);
        self.notice(if n == count {
            format!("{n} kart geri alındı.")
        } else {
            format!("{count} karttan {n} tanesi geri alındı. Kapasiteyi ve süreyi kontrol edin.")
        });
        self.modified();
    }
}

/// Only reinsert restored items. Never resurrect consumed items or replace
/// the user's current queue with an old snapshot. A recopy can have a new ID.
fn restore_queue(current: &mut Vec<u64>, before: &[u64], restored: Vec<(u64, u64)>) {
    if before.is_empty() || restored.is_empty() {
        return;
    }
    let ids: HashMap<_, _> = restored.into_iter().collect();
    if !before.iter().any(|id| ids.contains_key(id)) {
        return;
    }
    let mut present: HashSet<_> = current.iter().copied().collect();
    let mut merged = Vec::with_capacity(current.len() + before.len().min(ids.len()));
    let mut next = 0;
    for previous in before {
        if current.get(next) == Some(previous) {
            merged.push(*previous);
            next += 1;
        } else if let Some(&id) = ids.get(previous)
            && present.insert(id)
        {
            merged.push(id);
        }
    }
    merged.extend_from_slice(&current[next..]);
    *current = merged;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_consumption_new_arrivals_and_recopied_ids() {
        let mut stack = vec![3, 5, 6];
        restore_queue(&mut stack, &[1, 2, 3, 4], vec![(4, 4), (2, 20), (8, 8)]);
        assert_eq!(stack, [20, 3, 4, 5, 6]);
        let mut stack = vec![1, 3, 20];
        restore_queue(&mut stack, &[1, 2, 3], vec![(2, 20)]);
        assert_eq!(stack, [1, 3, 20]);
    }

    #[test]
    fn respects_explicit_clear_partial_undo_and_reordering() {
        let mut stack = vec![5];
        restore_queue(&mut stack, &[], vec![(1, 1)]);
        assert_eq!(stack, [5]);
        let mut stack = vec![4, 1];
        restore_queue(&mut stack, &[1, 2, 3, 4], vec![(3, 3)]);
        assert_eq!(stack, [3, 4, 1]);
    }
}
