//! Explicitly ordered paste queue. Locked IDs are pruned even while viewing an unlocked board.
use super::{Browse, HashSet, History};
use clipboard_core::Entry;

fn visible_ids<'a>(
    items: &'a [Entry],
    locked: &'a [String],
) -> impl Iterator<Item = (usize, u64)> + 'a {
    items
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.board.is_empty() || !locked.contains(&entry.board))
        .map(|(index, entry)| (index, entry.id))
}

/// Index visible entries by one-based position. A zero slot ends the search.
/// The table borrows no queue state and is discarded after each refresh.
fn indexed_membership<'a>(
    items: &'a [Entry],
    locked: &[String],
) -> Option<impl Fn(&u64) -> bool + 'a> {
    const PROBES: usize = 32;
    if items.is_empty() || items.len() > usize::from(u16::MAX) {
        return None;
    }
    // Fibonacci hashing spreads timestamp-based IDs across power-of-two
    // buckets, even when the clock produces aligned or consecutive IDs.
    let buckets = (items.len() * 2).next_power_of_two();
    let shift = u64::BITS - buckets.ilog2();
    let window = move |id: u64| {
        let start = (id.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> shift) as usize;
        start..start + PROBES
    };
    // A padded tail avoids wraparound. On a long cluster abandon the index
    // before touching the queue and use the standard randomized set.
    let mut slots = vec![0u16; buckets + PROBES - 1];
    for (index, id) in visible_ids(items, locked) {
        let free = slots[window(id)].iter_mut().find(|slot| **slot == 0)?;
        *free = u16::try_from(index + 1).ok()?;
    }
    Some(move |&id: &u64| {
        for &slot in &slots[window(id)] {
            if slot == 0 {
                return false;
            }
            // A bucket match alone never grants access to a card.
            if items[usize::from(slot) - 1].id == id {
                return true;
            }
        }
        false
    })
}

fn retain_visible(queue: &mut Vec<u64>, items: &[Entry], locked: &[String]) {
    if items.is_empty() {
        queue.clear();
        return;
    }
    if let Some(contains) = indexed_membership(items, locked) {
        queue.retain(contains);
    } else {
        let mut eligible = HashSet::with_capacity(items.len());
        eligible.extend(visible_ids(items, locked).map(|(_, id)| id));
        queue.retain(|id| eligible.contains(id));
    }
}

impl Browse {
    /// Check long queues in one bounded pass. Never reveal a protected card,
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
            retain_visible(&mut self.stack, history.items(), &history.settings.locked);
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

#[cfg(test)]
mod tests {
    use super::*;
    use clipboard_core::Content;

    #[test]
    fn collision_fallback_preserves_order_and_visibility() -> Result<(), &'static str> {
        let mut history = History::new();
        history
            .push(
                Content::Text {
                    plain: "test".into(),
                    rich: None,
                },
                String::new(),
            )
            .map_err(|_| "clip")?;
        let mut items = vec![history.items()[0].clone(); 40];
        // The multiplicative inverse modulo 2^64 makes every probe start
        // in the last bucket, exercising the padded tail and overflow path.
        for (i, entry) in items.iter_mut().enumerate() {
            entry.id = (u64::MAX - i as u64).wrapping_mul(0xf1de_83e1_9937_733d);
        }
        let ids: Vec<_> = items.iter().map(|e| e.id).collect();
        let first = indexed_membership(&items[..32], &[]).ok_or("bounded index")?;
        assert!(first(&ids[31]));
        assert!(!first(&ids[32]));
        drop(first);
        assert!(indexed_membership(&items, &[]).is_none());
        items[17].board = "private".into();
        let mut queue = vec![ids[39], ids[17], 0, ids[1]];
        retain_visible(&mut queue, &items, &["private".into()]);
        assert_eq!(queue, [ids[39], ids[1]]);
        Ok(())
    }
}
