//! Domain types, content limits, capture settings and retention policy.
//!
//! A snapshot for a background save shares immutable clipboard payloads and search
//! indexes. No disk I/O is performed when receiving or searching a clip.
mod boards;
mod capture;
mod editing;
mod import;
mod query;
mod search;
mod secrets;
mod storage;

use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

pub use editing::Removed;
pub use storage::StoreError;

/// All limits concern original clipboard bytes, before any search indexing.
pub const MAX_CLIP_BYTES: usize = 8 * 1024 * 1024;
const MAX_HISTORY_BYTES: usize = 48 * 1024 * 1024;
const MAX_ENTRIES: usize = 5_000;
pub const MAX_FILES: usize = 256;
const MAX_APP_BYTES: usize = 1_024;
const MAX_EXCLUDED: usize = 1_024;
const MAX_BOARD_CHARS: usize = 32;
const MAX_LABEL_CHARS: usize = 120;

/// The archive limits Unicode scalars. One extra scalar reveals whether the
/// cutoff splits a grapheme, even if the rest of that cluster is enormous.
fn bounded_name(value: &str, limit: usize) -> String {
    use unicode_segmentation::UnicodeSegmentation;
    let value = value.trim_start();
    if value.len() <= limit && !value.chars().any(char::is_control) {
        return value.trim_end().to_owned();
    }
    let mut chars = value.chars().filter(|ch| !ch.is_control());
    let mut name: String = chars.by_ref().take(limit).collect();
    if let Some(extra) = chars.next() {
        name.push(extra);
        let end = name
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i);
        name.truncate(end);
    }
    name.trim().to_owned()
}

/// Optional formatting paired with a plain-text representation.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Rich {
    Rtf(Vec<u8>),
    Html(Vec<u8>),
}

/// A complete clipboard item. Size and content checks run before acceptance.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Content {
    Text {
        plain: String,
        rich: Option<Rich>,
    },
    Image {
        data: Vec<u8>,
        png: bool,
    },
    /// Absolute file URLs in their original order. No file data is read.
    Files(Vec<String>),
}

/// Content identity ignoring rich text styling and the image container tag.
#[derive(PartialEq, Eq, Hash)]
enum Payload<'a> {
    Text(&'a str),
    Image(&'a [u8]),
    Files(&'a [String]),
}

impl Content {
    fn payload(&self) -> Payload<'_> {
        match self {
            Self::Text { plain, .. } => Payload::Text(plain),
            Self::Image { data, .. } => Payload::Image(data),
            Self::Files(files) => Payload::Files(files),
        }
    }

    /// Validate complete representations. A partial clip could silently corrupt
    /// a later paste, so over-budget items are rejected instead of truncated.
    fn validated_size(&self) -> Result<usize, Refusal> {
        let bytes = match self {
            Self::Text { plain, rich } => {
                if plain.trim().is_empty() {
                    return Err(Refusal::Empty);
                }
                let extra = match rich {
                    Some(Rich::Html(data) | Rich::Rtf(data)) => data.len(),
                    None => 0,
                };
                plain.len().saturating_add(extra)
            }
            Self::Image { data, .. } => data.len(),
            Self::Files(urls) => {
                if urls.len() > MAX_FILES || urls.iter().any(|url| !url.starts_with("file://")) {
                    return Err(Refusal::Unsupported);
                }
                urls.iter().map(String::len).sum()
            }
        };
        match bytes {
            0 => Err(Refusal::Empty),
            1..=MAX_CLIP_BYTES => Ok(bytes),
            _ => Err(Refusal::TooLarge),
        }
    }
}

/// Why a copy, or a card that the user wrote or edited, cannot be stored.
/// Messages are short enough for the editor's single status line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum Refusal {
    #[error("Boş içerik kaydedilemez.")]
    Empty,
    #[error("İçerik 8 MiB sınırını aşıyor.")]
    TooLarge,
    /// A list of files is too long or contains something other than file URLs.
    #[error("İçerik desteklenmiyor.")]
    Unsupported,
    /// Automatic capture is paused, or the settings leave this copy out.
    #[error("Ayarlar bu kopyayı kayıt dışı bırakıyor.")]
    Unwanted,
    #[error("Gizli anahtar filtresine takıldı.")]
    Secret,
    /// The same payload is protected by a locked board.
    #[error("Aynı içerik kilitli bir panoda var.")]
    Locked,
    #[error("Aynı içerikte başka bir kart var.")]
    Duplicate,
    /// Only pinned cards are left, or the byte budget is used up.
    #[error("Geçmiş sınırı dolu. Önce kart silin.")]
    Full,
    #[error("Kart artık mevcut değil.")]
    Missing,
}

/// Text also includes links and source code. Pins can have any content type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Pinned,
    Text,
    Links,
    Images,
    Files,
    Code,
}

/// A read-only history record with its original payload and display metadata.
#[derive(Clone)]
pub struct Entry {
    pub id: u64,
    pub content: Arc<Content>,
    pub source: String,
    /// Seconds since the Unix epoch.
    pub timestamp: u64,
    pub pinned: bool,
    /// Custom pinboard. An empty label denotes no board.
    pub board: String,
    /// Optional display name, independent of the pasted payload.
    pub label: String,
    bytes: usize,
    kind: Filter,
    rgb: Option<[u8; 3]>,
    index: Arc<search::Index>,
}

impl Entry {
    fn new(
        id: u64,
        content: Content,
        source: String,
        timestamp: u64,
        pinned: bool,
        bytes: usize,
    ) -> Self {
        let (kind, rgb) = search::classify(&content);
        Self {
            id,
            kind,
            rgb,
            content: Arc::new(content),
            source,
            timestamp,
            pinned,
            board: String::new(),
            label: String::new(),
            bytes,
            index: Arc::default(),
        }
    }

    pub fn kind(&self) -> Filter {
        self.kind
    }

    /// Exact #RGB or #RRGGBB text, expanded into sRGB components.
    pub fn rgb(&self) -> Option<[u8; 3]> {
        self.rgb
    }
}

/// Capture, retention and display choices. History starts in memory only.
#[derive(Clone, PartialEq, Eq)]
pub struct Settings {
    pub paused: bool,
    pub persistent: bool,
    pub capture_images: bool,
    pub skip_secrets: bool,
    pub direct: bool,
    pub compact: bool,
    pub excluded: Vec<String>,
    /// Canonical names of boards hidden until the UI authenticates the user.
    /// This is a display restriction. The optional disk archive is plaintext.
    pub locked: Vec<String>,
    /// Zero disables time-based expiration.
    pub retention_days: u64,
    pub shortcut: usize,
    pub limit: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            paused: false,
            persistent: false,
            capture_images: true,
            skip_secrets: true,
            direct: true,
            compact: false,
            excluded: Vec::new(),
            locked: Vec::new(),
            retention_days: 7,
            shortcut: crate::WIN_V,
            limit: 500,
        }
    }
}

/// Match a source against excluded app names with the same folding used in search.
pub fn excluded_app(name: &str, excluded: &[String]) -> bool {
    if excluded.is_empty() {
        return false;
    }
    let folded = search::fold(name.trim());
    excluded
        .iter()
        .any(|app| search::fold(app.trim()) == folded)
}

impl Settings {
    fn protects(&self, entry: &Entry) -> bool {
        !entry.board.is_empty() && self.locked.contains(&entry.board)
    }

    pub fn excludes(&self, name: &str) -> bool {
        excluded_app(name, &self.excluded)
    }

    /// Replace the exclusion list. A list that the archive could not store is
    /// refused as a whole, so that no name is dropped silently.
    pub fn set_excluded(&mut self, apps: Vec<String>) -> bool {
        let fits = apps.len() <= MAX_EXCLUDED && apps.iter().all(|app| app.len() <= MAX_APP_BYTES);
        if fits {
            self.excluded = apps;
        }
        fits
    }

    /// Whether [`Self::exclude`] would change anything for this application.
    /// Commas separate names in the preferences and cannot be part of one.
    pub fn can_exclude(&self, name: &str) -> bool {
        let name = name.trim();
        !name.is_empty()
            && !name.contains(',')
            && name.len() <= MAX_APP_BYTES
            && self.excluded.len() < MAX_EXCLUDED
            && !self.excludes(name)
    }

    /// Ignore future copies from one application. Existing cards are kept.
    pub fn exclude(&mut self, name: &str) -> bool {
        let allowed = self.can_exclude(name);
        if allowed {
            self.excluded.push(name.trim().to_owned());
        }
        allowed
    }

    /// Content rules shared by automatic capture and imported backups. A pause
    /// is not one of them, because it only stops automatic capture.
    fn accepts(&self, content: &Content, source: &str) -> bool {
        source.len() <= MAX_APP_BYTES
            && !self.excludes(source)
            && !self.withholds(content)
            && (self.capture_images || !matches!(content, Content::Image { .. }))
    }

    /// The secret filter also covers text the user writes or edits by hand.
    fn withholds(&self, content: &Content) -> bool {
        self.skip_secrets
            && matches!(content, Content::Text { plain, .. } if secrets::sensitive(plain))
    }
}

/// Entries are ordered newest first. Pinned entries survive aging, clearing
/// and capacity pressure. Explicit deletion still works on a pinned item.
#[derive(Default)]
pub struct History {
    pub settings: Settings,
    entries: Vec<Entry>,
    last_id: u64,
    capture: Option<capture::Capture>,
}

impl Clone for History {
    fn clone(&self) -> Self {
        Self {
            settings: self.settings.clone(),
            entries: self.entries.clone(),
            last_id: self.last_id,
            // A save snapshot never needs the live duplicate lookup table.
            capture: None,
        }
    }
}

fn since_epoch() -> std::time::Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn epoch_seconds() -> u64 {
    since_epoch().as_secs()
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    /// All entries in capture order, including protected boards. Use search for display.
    pub fn items(&self) -> &[Entry] {
        &self.entries
    }

    /// Resolve a stable ID. The caller must verify visibility before showing the item.
    pub fn get(&self, id: u64) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    fn next_id(&mut self) -> Option<u64> {
        self.id_at(since_epoch())
    }

    fn id_at(&mut self, when: std::time::Duration) -> Option<u64> {
        let clock = when.as_nanos() as u64;
        let next = self.last_id.checked_add(1)?.max(clock);
        // The on-disk format reserves the upper sentinel.
        if next == u64::MAX {
            return None;
        }
        self.last_id = next;
        Some(next)
    }

    pub fn clear_unpinned(&mut self) -> bool {
        self.capture = None;
        let before = self.entries.len();
        self.entries
            .retain(|entry| entry.pinned || self.settings.protects(entry));
        self.release_spare_capacity();
        before != self.entries.len()
    }

    pub fn clear_all(&mut self) -> bool {
        self.capture = None;
        let before = self.entries.len();
        self.entries.retain(|entry| self.settings.protects(entry));
        self.release_spare_capacity();
        before != self.entries.len()
    }

    /// Release storage after a large clear or retention change. Keep headroom
    /// during normal capture and undo so they never alternate shrink and grow.
    fn release_spare_capacity(&mut self) {
        let len = self.entries.len();
        let capacity = self.entries.capacity();
        if len == 0 {
            self.entries = Vec::new();
        } else if capacity >= 256 && len <= capacity / 4 {
            self.entries.shrink_to(len * 2);
        }
    }

    /// Re-apply retention and count limits, for example after a settings change.
    pub fn purge_expired(&mut self) -> bool {
        let now = epoch_seconds();
        // If even the oldest unpinned clip is still current, a maintenance
        // timer need not walk all entries. Drop capture-only allocations
        // after one quiet minute, keeping the search index warm.
        if self
            .capture
            .as_ref()
            .is_some_and(|cache| cache.valid(self, now))
        {
            if self
                .entries
                .first()
                .is_some_and(|e| now.saturating_sub(e.timestamp) >= 60)
                && let Some(cache) = &mut self.capture
            {
                cache.release_samples();
            }
            return false;
        }
        self.trim(now)
    }

    /// Evaluate a proposed pin state using the same newest-first pass as
    /// the actual purge. The predicate owns its counters, not the history.
    fn retention<P>(&self, now: u64, pinned: P) -> impl FnMut(&Entry) -> bool + use<P>
    where
        P: Fn(&Entry) -> bool,
    {
        let mut slots = self.settings.limit.clamp(1, MAX_ENTRIES);
        let mut remaining = MAX_HISTORY_BYTES;
        for entry in self.entries.iter().filter(|entry| pinned(entry)) {
            slots = slots.saturating_sub(1);
            remaining = remaining.saturating_sub(entry.bytes);
        }
        let lifetime = self.settings.retention_days.saturating_mul(86_400);
        move |entry| {
            if pinned(entry) {
                return true;
            }
            if lifetime > 0 && now.saturating_sub(entry.timestamp) >= lifetime {
                return false;
            }
            if slots == 0 || entry.bytes > remaining {
                // Evict from the oldest end even when an older item is smaller.
                slots = 0;
                return false;
            }
            slots -= 1;
            remaining -= entry.bytes;
            true
        }
    }

    fn trim(&mut self, now: u64) -> bool {
        self.capture = None;
        let before = self.entries.len();
        let keep = self.retention(now, |entry| entry.pinned);
        self.entries.retain(keep);
        self.release_spare_capacity();
        before != self.entries.len()
    }

    /// Persist a consistent snapshot. Calls targeting the same path must be
    /// serialized by the owning application.
    pub fn save(&self, path: &Path) -> Result<(), StoreError> {
        storage::save(self, path)
    }

    /// A missing index is a first launch. Invalid data is never silently reset.
    pub fn load(path: &Path) -> Result<Self, StoreError> {
        storage::load(path)
    }
}

#[cfg(test)]
mod tests;
