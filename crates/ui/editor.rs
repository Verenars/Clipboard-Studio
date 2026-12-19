//! The editor never mutates the source entry before explicit confirmation.
use super::widgets::*;
use crate::{action::*, native::Target};
use clipboard_presentation::TextEdit;
use objc2::MainThreadOnly;
use objc2_app_kit::*;
use objc2_foundation::{NSRange, NSString, ns_string};

pub struct Editor {
    pub id: Option<u64>,
    pub rename: bool,
    pub text: Obj<NSTextView>,
    pub message: Obj<NSTextField>,
}

impl Editor {
    pub fn new(
        view: &NSView,
        target: &Target,
        id: Option<u64>,
        rename: bool,
        value: &str,
        direct: bool,
    ) -> Option<Self> {
        let heading = if rename {
            "Kart adı"
        } else if id.is_some() {
            "Metni düzenle"
        } else {
            "Yeni metin"
        };
        let height = if rename { 76. } else { 277. };
        label(view, rect(27., 21., 435., 30.), heading, 20., 0.32);
        note(view, rect(487., 26., 169., 21.), "Kaydet   ⌘↩", 13.)
            .setAlignment(NSTextAlignment::Right);
        plate(
            view,
            rect(21., 62., 638., height),
            14.,
            &NSColor::textBackgroundColor(),
        );
        let scroll = NSTextView::scrollableTextView(view.mtm());
        scroll.setFrame(rect(33., 73., 614., height - 22.));
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        scroll.setBorderType(NSBorderType::NoBorder);
        let text = scroll.documentView()?.downcast::<NSTextView>().ok()?;
        text.setRichText(false);
        text.setEditable(true);
        text.setSelectable(true);
        text.setAllowsUndo(true);
        text.setAutomaticQuoteSubstitutionEnabled(false);
        text.setAutomaticDashSubstitutionEnabled(false);
        text.setAutomaticTextReplacementEnabled(false);
        text.setDrawsBackground(false);
        text.setString(&NSString::from_str(value));
        text.setFont(Some(&NSFont::systemFontOfSize(16.)));
        text.setTextColor(Some(&NSColor::labelColor()));
        view.addSubview(&scroll);
        let y = height + 76.;
        if !rename {
            for (i, (action, title)) in [
                (TRIM, "Kırp"),
                (UPPER, "ABC"),
                (LOWER, "abc"),
                (SINGLE_LINE, "Tek satır"),
                (CLEAN_URL, "URL temizle"),
                (UNIQUE_LINES, "Tekilleştir"),
            ]
            .into_iter()
            .enumerate()
            {
                pill(
                    view,
                    target,
                    action,
                    rect(24. + i as f64 * 106., y, 102., 30.),
                    title,
                    false,
                );
            }
        }
        let hint = if rename {
            "Boş bırakılırsa özel ad kaldırılır."
        } else {
            "Seçili bölüme veya tüm metne uygula"
        };
        let message = note(
            view,
            rect(26., y + 51., if rename { 393. } else { 264. }, 21.),
            hint,
            12.5,
        );
        message.setToolTip(Some(&NSString::from_str(hint)));
        if !rename {
            pill(
                view,
                target,
                USE_DRAFT,
                rect(295., y + 43., 138., 34.),
                if direct {
                    "Yapıştır   ⇧⌘↩"
                } else {
                    "Kopyala   ⇧⌘↩"
                },
                false,
            )
            .setToolTip(Some(ns_string!(
                "Düz metin olarak kullan. Asıl kart ve sıra değişmez."
            )));
        }
        pill(
            view,
            target,
            ESCAPE,
            rect(439., y + 43., 104., 34.),
            "Vazgeç",
            false,
        );
        pill(
            view,
            target,
            COMMIT,
            rect(552., y + 43., 104., 34.),
            "Kaydet",
            true,
        );
        Some(Self {
            id,
            rename,
            text,
            message,
        })
    }

    pub fn transform(&self, action: isize) {
        let input = self.text.string();
        let selected = self.text.selectedRange();
        let range = if selected.length == 0 {
            NSRange::new(0, input.length())
        } else {
            selected
        };
        if range.location.saturating_add(range.length) > input.length() {
            return;
        }
        let value = input.substringWithRange(range).to_string();
        let edit = match action {
            TRIM => TextEdit::Trim,
            SINGLE_LINE => TextEdit::SingleLine,
            LOWER => TextEdit::Lowercase,
            UPPER => TextEdit::Uppercase,
            CLEAN_URL => TextEdit::CleanUrl,
            UNIQUE_LINES => TextEdit::UniqueLines,
            _ => return,
        };
        let Some(result) = edit.apply(&value) else {
            self.message.setStringValue(ns_string!(
                "En çok 50.000 farklı satır tekilleştirilebilir."
            ));
            return;
        };
        if value == result {
            if action == CLEAN_URL {
                self.message
                    .setStringValue(ns_string!("URL değiştirilmedi."));
            }
            return;
        }
        let replacement = NSString::from_str(&result);
        self.text.breakUndoCoalescing();
        if self
            .text
            .shouldChangeTextInRange_replacementString(range, Some(&replacement))
        {
            self.text
                .replaceCharactersInRange_withString(range, &replacement);
            self.text.didChangeText();
            if selected.length > 0 {
                self.text
                    .setSelectedRange(NSRange::new(range.location, replacement.length()));
            }
            self.text.breakUndoCoalescing();
            self.message
                .setStringValue(ns_string!("Değişiklik uygulandı    ·    Geri al  ⌘Z"));
        }
    }
}
