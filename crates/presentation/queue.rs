//! Explicitly ordered paste queue. Locked IDs are pruned even while viewing an unlocked board.
use super::{Browse, HashSet, History};
impl Browse {
    /// Check each entry once for long queues. Never reveal a protected card,
    /// even if its board happens to be temporarily unlocked in this panel.
    pub fn prune_queue(&mut self, history: &History) {
        if self.stack.is_empty() {
            return;
        }
        // A range selection and its unconsumed suffix commonly occur in
        // history order. Check the entire range without allocating a set.
        // Any lock, gap, stale ID or reorder takes the regular filtering path.
        if self.stack.len() > 16 && history.settings.locked.is_empty() {
            let items = history.items();
            if let Some(start) = items.iter().position(|item| item.id == self.stack[0])
                && let Some(range) = items[start..].get(..self.stack.len())
                && range
                    .iter()
                    .map(|item| item.id)
                    .eq(self.stack.iter().copied())
            {
                return;
            }
        }
        if self.stack.len() <= 16 {
            self.stack.retain(|id| history.visible(*id, None));
        } else {
            // The filtered iterator has no useful lower size bound. Reserve
            // once instead of repeatedly growing and rehashing every refresh.
            let mut eligible = HashSet::with_capacity(history.items().len());
            for item in history.items() {
                if item.board.is_empty() || !history.settings.locked.contains(&item.board) {
                    eligible.insert(item.id);
                }
            }
            self.stack.retain(|id| eligible.contains(id));
        }
    }

    pub fn enqueue(&mut self) {
        // Range selection, command-click and Select All already produce unique IDs.
        if self.marked.is_empty() {
            if let Some(id) = self.current()
                && !self.stack.contains(&id)
            {
                self.stack.push(id)
            }
        } else if self.stack.is_empty() {
            // Copy once into a fresh queue, or reuse the previous allocation.
            if self.stack.capacity() == 0 {
                self.stack = self.marked.clone();
            } else {
                self.stack.extend_from_slice(&self.marked);
            }
        } else {
            let existing: HashSet<_> = self.stack.iter().copied().collect();
            self.stack.extend(
                self.marked
                    .iter()
                    .copied()
                    .filter(|id| !existing.contains(id)),
            );
        }
    }

    pub fn dequeue(&mut self, chosen: &[u64]) {
        if chosen.len() <= 16 {
            self.stack.retain(|id| !chosen.contains(id));
        } else {
            let removed: HashSet<_> = chosen.iter().copied().collect();
            self.stack.retain(|id| !removed.contains(id));
        }
        self.unmark();
    }
}
