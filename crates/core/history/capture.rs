//! Fast path for consecutive captures. Keep the newest-first slice for the UI,
//! but avoid walking every entry for deduplication, aging and capacity on each copy.

use super::{
    Content, Entry, History, MAX_APP_BYTES, MAX_ENTRIES, MAX_HISTORY_BYTES, Refusal, Settings,
    since_epoch,
};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

impl Content {
    /// A negative lookup rules out both exact duplicates and stripped copies of
    /// protected items. Sample large payloads so capturing a large image never
    /// requires hashing all its bytes. A hit always goes through full equality.
    pub(super) fn sample(&self) -> u64 {
        fn bytes(data: &[u8], hash: &mut DefaultHasher) {
            const BLOCK: usize = 64;
            if data.len() <= 3 * BLOCK {
                data.hash(hash);
            } else {
                let mid = (data.len() - BLOCK) / 2;
                data.len().hash(hash);
                hash.write(&data[..BLOCK]);
                hash.write(&data[mid..mid + BLOCK]);
                hash.write(&data[data.len() - BLOCK..]);
            }
        }
        let mut hash = DefaultHasher::new();
        std::mem::discriminant(self).hash(&mut hash);
        match self {
            Self::Text { plain, .. } => bytes(plain.as_bytes(), &mut hash),
            Self::Image { data, .. } => bytes(data, &mut hash),
            Self::Files(files) => {
                for file in files {
                    bytes(file.as_bytes(), &mut hash);
                }
            }
        }
        hash.finish()
    }
}

/// A unique sample points directly to a candidate ID. On collision, use the
/// slow path until all but one variant have been evicted. XORing each ID in
/// and out recovers the survivor without storing a list or rehashing clips.
#[derive(Default)]
struct Bucket {
    count: usize,
    ids: u64,
}

/// Explicit edits invalidate this cache. Bulk loads and imports change its length.
pub(super) struct Capture {
    samples: HashMap<u64, Bucket>,
    len: usize,
    bytes: usize,
    pins: usize,
    pinned_bytes: usize,
    oldest: u64,
    retention_days: u64,
    limit: usize,
}

impl Capture {
    fn new(entries: &[Entry], settings: &Settings) -> Self {
        let mut cache = Self {
            samples: HashMap::with_capacity(entries.len()),
            len: 0,
            bytes: 0,
            pins: 0,
            pinned_bytes: 0,
            oldest: u64::MAX,
            retention_days: settings.retention_days,
            limit: settings.limit.clamp(1, MAX_ENTRIES),
        };
        for entry in entries {
            cache.add(entry, entry.content.sample());
        }
        cache
    }

    pub(super) fn valid(&self, history: &History, now: u64) -> bool {
        self.len == history.entries.len()
            && self.limit == history.settings.limit.clamp(1, MAX_ENTRIES)
            && self.retention_days == history.settings.retention_days
            && (self.retention_days == 0
                || now.saturating_sub(self.oldest) < self.retention_days.saturating_mul(86_400))
    }

    /// Keep the retention bounds for subsequent timer checks while releasing
    /// the table used only when a new clip arrives.
    pub(super) fn release_samples(&mut self) {
        if !self.samples.is_empty() {
            self.samples = HashMap::new();
        }
    }

    fn add(&mut self, entry: &Entry, sample: u64) {
        self.len += 1;
        self.bytes += entry.bytes;
        let bucket = self.samples.entry(sample).or_default();
        bucket.count += 1;
        bucket.ids ^= entry.id;
        if entry.pinned {
            self.pins += 1;
            self.pinned_bytes += entry.bytes;
        } else {
            // Recopies and evictions can leave an earlier bound. In that case
            // the next aging pass runs early, never late.
            self.oldest = self.oldest.min(entry.timestamp);
        }
    }

    /// Drop just the oldest unpinned suffix, compacting interspersed pins once.
    fn make_room(&mut self, entries: &mut Vec<Entry>, bytes: usize) {
        let mut first = entries.len();
        while self.len >= self.limit || self.bytes + bytes > MAX_HISTORY_BYTES {
            first -= 1;
            let entry = &entries[first];
            if !entry.pinned {
                self.len -= 1;
                self.bytes -= entry.bytes;
            }
        }
        if first < entries.len() {
            for old in entries.extract_if(first.., |e| !e.pinned) {
                let sample = old.content.sample();
                if let Some(bucket) = self.samples.get_mut(&sample) {
                    bucket.count -= 1;
                    bucket.ids ^= old.id;
                    if bucket.count == 0 {
                        self.samples.remove(&sample);
                    }
                }
            }
        }
    }
}

impl History {
    /// Whether another aging pass can expire a clip or retire a lookup table.
    /// Constant time, including while capture is paused. Limit changes are
    /// enforced separately by purge_expired when preferences are committed.
    pub fn needs_maintenance(&self) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        match &self.capture {
            Some(cache) => {
                !cache.samples.is_empty()
                    || (self.settings.retention_days != 0
                        && (cache.len != self.entries.len() || cache.pins < cache.len))
            }
            None => self.settings.retention_days != 0,
        }
    }

    /// Accept a complete clip from automatic capture, subject to the pause,
    /// excluded applications, the image switch and the secret filter.
    ///
    /// # Errors
    /// The history is unchanged, except that expired clips may be removed.
    /// [`Refusal::Full`] recurs on every copy until the user makes room.
    pub fn push(&mut self, content: Content, source: String) -> Result<u64, Refusal> {
        let bytes = content.validated_size()?;
        if self.settings.paused || !self.settings.accepts(&content, &source) {
            return Err(Refusal::Unwanted);
        }
        self.insert(content, source, bytes)
    }

    /// Store a card the user asked for explicitly, such as new or recognized
    /// text. A pause and the list of excluded applications only concern
    /// automatic capture. The secret filter and all size limits still apply.
    ///
    /// # Errors
    /// Says why the card was refused. The history is unchanged, except that
    /// expired clips may be removed.
    pub fn add(&mut self, content: Content, source: String) -> Result<u64, Refusal> {
        let bytes = content.validated_size()?;
        if source.len() > MAX_APP_BYTES {
            return Err(Refusal::TooLarge);
        }
        if self.settings.withholds(&content) {
            return Err(Refusal::Secret);
        }
        self.insert(content, source, bytes)
    }

    /// Re-copying an exact match preserves its identity, pin, metadata and
    /// indexed body, moving only the entries ahead of it.
    fn insert(&mut self, content: Content, source: String, bytes: usize) -> Result<u64, Refusal> {
        let when = since_epoch();
        let now = when.as_secs();
        if !self.capture.as_ref().is_some_and(|c| c.valid(self, now)) {
            self.trim(now);
        }
        if self.capture.as_ref().is_none_or(|c| c.samples.is_empty()) {
            self.capture = Some(Capture::new(&self.entries, &self.settings));
        }
        let sample = content.sample();
        let cache = self.capture.as_ref().ok_or(Refusal::Full)?;
        if let Some(bucket) = cache.samples.get(&sample) {
            let duplicate = if bucket.count == 1 {
                // Compare a single integer per row instead of chasing up to
                // thousands of equally sized allocations for a byte comparison.
                let pos = self
                    .entries
                    .iter()
                    .position(|e| e.id == bucket.ids)
                    .ok_or(Refusal::Missing)?;
                let entry = &self.entries[pos];
                if self.settings.protects(entry) && entry.content.payload() == content.payload() {
                    return Err(Refusal::Locked);
                }
                (entry.bytes == bytes && *entry.content == content).then_some(pos)
            } else {
                if self.repeats_locked(&content, None) {
                    return Err(Refusal::Locked);
                }
                self.entries
                    .iter()
                    .position(|e| e.bytes == bytes && *e.content == content)
            };
            if let Some(pos) = duplicate {
                self.entries[..=pos].rotate_right(1);
                let entry = &mut self.entries[0];
                if entry.source != source {
                    entry.source = source;
                    entry.metadata_changed();
                }
                entry.timestamp = now;
                if !entry.pinned
                    && let Some(cache) = &mut self.capture
                {
                    cache.oldest = cache.oldest.min(now);
                }
                return Ok(entry.id);
            }
        }
        if cache.pins >= cache.limit || cache.pinned_bytes + bytes > MAX_HISTORY_BYTES {
            return Err(Refusal::Full);
        }
        let id = self.id_at(when).ok_or(Refusal::Full)?;
        let entry = Entry::new(id, content, source, now, false, bytes);
        let cache = self.capture.as_mut().ok_or(Refusal::Full)?;
        cache.make_room(&mut self.entries, bytes);
        cache.add(&entry, sample);
        self.entries.insert(0, entry);
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{Filter, epoch_seconds};

    #[test]
    fn idle_samples_are_rebuilt_before_duplicate_and_lock_checks() -> Result<(), &'static str> {
        let mut h = History::new();
        let text = |value: &str| Content::Text {
            plain: value.into(),
            rich: None,
        };
        let hidden = h
            .push(text("Kilitli"), String::new())
            .map_err(|_| "private")?;
        h.assign_board(hidden, "Kişisel");
        h.set_locked("Kişisel", true);
        let public = h
            .push(text("Güncel"), String::new())
            .map_err(|_| "public")?;
        assert_eq!(h.search("guncel", Filter::All), [public]);
        h.entries[0].timestamp = epoch_seconds().saturating_sub(61);
        assert!(!h.purge_expired());
        assert_eq!(
            h.capture.as_ref().map(|cache| cache.samples.capacity()),
            Some(0)
        );
        assert!(h.entries[0].index.body.get().is_some());
        assert_eq!(h.push(text("Kilitli"), String::new()), Err(Refusal::Locked));
        assert_eq!(h.push(text("Güncel"), String::new()), Ok(public));
        assert_eq!(h.items().len(), 2);
        Ok(())
    }
}
