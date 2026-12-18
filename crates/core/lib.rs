//! Bounded history, search and the versioned on-disk archive.
//!
//! The host supplies calendar boundaries, clipboard contents and the identity
//! of the authenticated board. This crate has no UI, platform framework or
//! clipboard dependency. Archive validation stays beside the history limits.

#![forbid(unsafe_code)]

mod history;

pub use history::{
    Content, Entry, Filter, History, MAX_CLIP_BYTES, MAX_FILES, Removed, Rich, Settings,
    StoreError, excluded_app,
};

/// Stable archive ID for the default keyboard shortcut. Earlier choices use 0–2.
pub const WIN_V: usize = 3;

/// Number of stable shortcut IDs shared by preferences and native registration.
pub const PANEL_SHORTCUT_COUNT: usize = 4;

/// Resolve a folded date qualifier and the current Unix time in seconds into
/// a half-open range of Unix seconds. Return `None` for invalid dates.
///
/// The host receives values such as `bugun`, `dun`, `today`, `yesterday` or
/// `2026-12-18`. Its calendar determines local midnight and daylight saving.
pub type Calendar = fn(&str, u64) -> Option<std::ops::Range<u64>>;
