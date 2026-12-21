//! Keep one unsaved edit while its editor is off screen.
//!
//! A draft is bounded plain text, never the view or its undo history. It is
//! not part of History or a disk snapshot, expires after ten minutes and is
//! never kept for a card on a locked board. While its editor is on screen the
//! text lives only there, so closing that editor discards it.
use super::*;
use clipboard_core::MAX_CLIP_BYTES;
use objc2_foundation::NSRange;

const LIFETIME: Duration = Duration::from_secs(600);

pub(super) struct Draft {
    id: Option<u64>,
    text: String,
    selection: NSRange,
    pub(super) deadline: Instant,
}

impl App {
    /// Whether the open editor differs from its card. A card name is short
    /// and is never kept.
    pub(super) fn has_unsaved_text(&self) -> bool {
        let Some(Page::Editor(editor)) = self.page() else {
            return false;
        };
        let card = editor.id.and_then(|id| self.history.get(id));
        let saved = match card.map(|entry| &*entry.content) {
            Some(Content::Text { plain, .. }) => plain.as_str(),
            _ => "",
        };
        !editor.rename
            && !editor
                .text
                .string()
                .isEqualToString(&NSString::from_str(saved))
    }

    fn pending_edit(&self) -> Option<Draft> {
        let Page::Editor(editor) = self.page()? else {
            return None;
        };
        if !self.has_unsaved_text()
            || self.browse.unlocked.is_some()
            || editor.id.is_some_and(|id| self.is_locked(id))
        {
            return None;
        }
        // Measure before converting. One UTF-16 unit takes at least one byte.
        let value = editor.text.string();
        if value.length() > MAX_CLIP_BYTES {
            return None;
        }
        let text = value.to_string();
        (text.len() <= MAX_CLIP_BYTES).then_some(Draft {
            id: editor.id,
            text,
            selection: editor.text.selectedRange(),
            deadline: Instant::now().checked_add(LIFETIME)?,
        })
    }

    /// Locked cards exist but are not visible in the general history.
    fn is_locked(&self, id: u64) -> bool {
        self.history.get(id).is_some() && !self.history.visible(id, None)
    }

    /// Close the panel but keep its unsaved text.
    pub(super) fn suspend_panel(&mut self) {
        if self.panel.is_some() {
            if let Some(draft) = self.pending_edit() {
                self.draft = Some(draft);
            }
            self.close();
        }
    }

    /// Menu items and global shortcuts also arrive while text is being
    /// edited. Set the text aside for commands that need another page. Return
    /// true to leave the editor on screen, because it already is what the
    /// user asked for or its text may not be kept.
    pub(super) fn holds_edit(&mut self, tag: isize) -> bool {
        if !self.has_unsaved_text() {
            return false;
        }
        if tag != OPEN
            && tag != NEW
            && let Some(draft) = self.pending_edit()
        {
            self.draft = Some(draft);
            return false;
        }
        if let Some(panel) = &self.panel {
            if tag != OPEN
                && let Page::Editor(editor) = &panel.page
            {
                editor.say("Önce bu metni kaydedin veya Vazgeç’i seçin.");
            }
            panel.show();
        }
        true
    }

    /// Put the draft back on screen. Drop it if it has expired or its card
    /// was locked in the meantime. Text outlives a card that was deleted.
    pub(super) fn resume_draft(&mut self) -> bool {
        let Some(mut draft) = self.draft.take() else {
            return false;
        };
        if Instant::now() >= draft.deadline || draft.id.is_some_and(|id| self.is_locked(id)) {
            return false;
        }
        let mut message = "Kaydedilmemiş metin geri yüklendi.";
        if let Some(id) = draft.id {
            if self.history.get(id).is_none() {
                draft.id = None;
                message = "Asıl kart silindi. Metin yeni karta kaydedilir.";
            } else if let Some(index) = self.browse.ids.iter().position(|item| *item == id) {
                self.browse.select(index);
            }
        }
        let direct = self.is_direct();
        let Some(panel) = &mut self.panel else {
            return false;
        };
        panel.edit(&self.native.target, draft.id, false, &draft.text, direct);
        let Page::Editor(editor) = &panel.page else {
            return false;
        };
        let range = draft.selection;
        if range.location.saturating_add(range.length) <= editor.text.string().length() {
            editor.text.setSelectedRange(range);
        }
        editor.say(message);
        true
    }

    /// Hidden text must not outlast the visibility of its card.
    pub(super) fn drop_locked_draft(&mut self) {
        if self
            .draft
            .as_ref()
            .and_then(|draft| draft.id)
            .is_some_and(|id| self.is_locked(id))
        {
            self.draft = None;
        }
    }
}
