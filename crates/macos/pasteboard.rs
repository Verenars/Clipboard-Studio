//! AppKit boundary. During idle polling only the change counter is consulted.
//! Clipboard data is never logged, rendered as HTML, or fetched from a file URL.

mod read;
mod urls;
mod write;

use clipboard_core::{Content, MAX_FILES, excluded_app};
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSPasteboard, NSPasteboardAccessBehavior, NSWorkspace};
use objc2_foundation::NSArray;
use read::read_items;
use write::{append_items, joined_text};

pub(crate) use write::prepare_items;

/// Tracks a single pasteboard's generation across reads and writes.
///
/// Create this once at startup. Use [`Self::poll`] to capture subsequent
/// changes, and [`Self::skip_current`] when resuming after private activity.
pub struct Pasteboard {
    board: Retained<NSPasteboard>,
    seen: isize,
    retry_empty: bool,
    owns_unique: bool,
}

impl Drop for Pasteboard {
    fn drop(&mut self) {
        if self.owns_unique {
            // SAFETY: releaseGlobally is a void method with no parameters.
            // Only isolated() owns a unique pasteboard on the AppKit server.
            // The general pasteboard never enters this branch.
            unsafe {
                let _: () = objc2::msg_send![&*self.board, releaseGlobally];
            }
        }
    }
}

impl Pasteboard {
    /// Do not acquire the contents already on the pasteboard at startup.
    pub fn new(_: MainThreadMarker) -> Self {
        Self::with_board(NSPasteboard::generalPasteboard())
    }

    /// Create a separate AppKit pasteboard for tests and the demo GUI.
    pub fn isolated() -> Self {
        let mut board = Self::with_board(NSPasteboard::pasteboardWithUniqueName());
        board.owns_unique = true;
        board
    }

    /// The live receiver can only access a dedicated test pasteboard.
    pub fn private_board(&self) -> Option<&NSPasteboard> {
        self.owns_unique.then_some(&self.board)
    }

    /// Simulate an external write, retaining the previous change counter.
    /// Reject general pasteboards even if a caller accidentally passes one.
    pub fn demo_feed(&self, content: &Content) -> bool {
        if !self.owns_unique {
            return false;
        }
        let Some(items) = prepare_items(content, false) else {
            return false;
        };
        self.board.clearContents();
        self.board.writeObjects(&items)
    }

    fn with_board(board: Retained<NSPasteboard>) -> Self {
        Self {
            seen: board.changeCount(),
            board,
            retry_empty: false,
            owns_unique: false,
        }
    }

    /// Read the remembered generation immediately after a successful write.
    /// Later polls also update this value, so save it before scheduling paste.
    pub fn last_write(&self) -> isize {
        self.seen
    }

    /// Check a saved generation without reading data or advancing the cursor.
    pub fn unchanged_since(&self, generation: isize) -> bool {
        self.board.changeCount() == generation
    }

    /// Used on resuming capture so the last private copy stays private.
    pub fn skip_current(&mut self) {
        self.seen = self.board.changeCount();
        self.retry_empty = false;
    }

    /// In Ask mode, background reads could show repeated system prompts.
    pub fn needs_permission(&self) -> bool {
        !self.owns_unique
            && matches!(
                self.board.accessBehavior(),
                NSPasteboardAccessBehavior::Ask | NSPasteboardAccessBehavior::AlwaysDeny
            )
    }

    /// Capture at most one external change, subject to the image preference,
    /// excluded applications and privacy markers. An idle poll reads only
    /// the generation, except for one retry after a clear/write race.
    ///
    /// Source attribution is best-effort. AppKit does not identify the writer.
    pub fn poll(&mut self, capture_images: bool, excluded: &[String]) -> Option<(Content, String)> {
        let count = self.board.changeCount();
        let changed = count != self.seen;
        if !changed && !self.retry_empty {
            return None;
        }
        self.seen = count;
        self.retry_empty = false;
        if self.needs_permission() {
            return None;
        }
        let app = if self.owns_unique || cfg!(test) {
            None
        } else {
            NSWorkspace::sharedWorkspace().frontmostApplication()
        };
        let name = app.as_ref().and_then(|app| app.localizedName());
        let identifier = if name.is_none() || !excluded.is_empty() {
            app.as_ref().and_then(|app| app.bundleIdentifier())
        } else {
            None
        };
        let source = name
            .or_else(|| identifier.clone())
            .map_or_else(|| String::from("macOS"), |name| name.to_string());
        if !excluded.is_empty()
            && (excluded_app(&source, excluded)
                || identifier.is_some_and(|id| excluded_app(&id.to_string(), excluded)))
        {
            return None;
        }
        // Another process may be between clearContents and writeObjects.
        let Some(items) = self
            .board
            .pasteboardItems()
            .filter(|items| !items.is_empty())
        else {
            self.retry_empty = changed;
            return None;
        };
        let content = read_items(&items, capture_images, excluded)?;
        // A lazy provider can take time. Discard torn snapshots.
        (count == self.board.changeCount()).then_some((content, source))
    }

    /// A group of text snippets can be pasted in any editor. Files and images
    /// are passed as separate native objects so Finder keeps their identity.
    pub fn write_many(&mut self, clips: &[&Content], plain: bool) -> bool {
        if let [clip] = clips {
            return self.write(clip, plain);
        }
        if clips.is_empty() {
            return false;
        }
        if clips
            .iter()
            .all(|item| matches!(item, Content::Text { .. }))
            || plain
        {
            let Some(plain) = joined_text(clips) else {
                return false;
            };
            return self.write(&Content::Text { plain, rich: None }, true);
        }
        // Reject oversized selections before materializing image data in AppKit.
        let mut count = 0;
        for clip in clips {
            let n = match clip {
                Content::Files(files) => files.len(),
                _ => 1,
            };
            if n == 0 || n > MAX_FILES - count {
                return false;
            }
            count += n;
        }
        let mut items = Vec::with_capacity(count);
        for clip in clips {
            if append_items(&mut items, clip, false).is_none() {
                return false;
            }
        }
        let items = NSArray::from_retained_slice(&items);
        self.seen = self.board.clearContents();
        self.retry_empty = false;
        self.board.writeObjects(&items)
    }

    /// Prepare every representation before replacing the user's current copy.
    /// The count returned by clearContents belongs to this write. A subsequent
    /// external write is therefore still visible to the next poll.
    pub fn write(&mut self, content: &Content, plain_only: bool) -> bool {
        let Some(items) = prepare_items(content, plain_only) else {
            return false;
        };
        self.seen = self.board.clearContents();
        self.retry_empty = false;
        self.board.writeObjects(&items)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod group_tests;
