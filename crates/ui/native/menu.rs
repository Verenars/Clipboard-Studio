//! Menu construction is separate from system-wide shortcut registration.
use super::*;

/// The selected card, as far as it decides which commands the menu offers.
pub struct Selection<'a> {
    pub kind: clipboard_core::Filter,
    pub multiple: bool,
    pub color: bool,
    /// An application whose future copies can be ignored.
    pub source: Option<&'a str>,
}

/// Application names are chosen by their authors. Keep the menu narrow.
fn ignore_title(source: &str) -> String {
    const MAX: usize = 28;
    let mut name: String = source.chars().take(MAX).collect();
    if source.chars().nth(MAX).is_some() {
        name = format!("{}…", name.trim_end());
    }
    format!("“{name}” kopyalarını kaydetme")
}

impl Native {
    /// These equivalents belong only to the transient AppKit menu. The
    /// application's global shortcuts are registered separately in shortcut.rs.
    fn menu_key(tag: isize, panel_key: Option<usize>) -> (&'static str, NSEventModifierFlags) {
        use NSEventModifierFlags as Flags;
        let none = Flags::empty();
        let cmd = Flags::Command;
        match tag {
            OPEN => match panel_key {
                Some(0) => ("v", Flags::Shift | cmd),
                Some(1) => ("v", Flags::Control | Flags::Shift),
                Some(2) => ("v", Flags::Control | Flags::Option),
                Some(clipboard_core::WIN_V) => ("v", Flags::Control),
                _ => ("", none),
            },
            STACK_NEXT => ("v", Flags::Control | Flags::Option | cmd),
            RECORD_QUEUE => ("s", Flags::Option | cmd),
            USE => ("\r", none),
            PLAIN => ("\r", Flags::Shift),
            PREVIEW => (" ", none),
            // NSMenuItem uses NSBackspaceCharacter, unlike NSEvent's 0x7f.
            DELETE | REMOVE_STACK => ("\u{8}", none),
            COPY => ("c", cmd),
            OPEN_ORIGINAL => ("o", cmd),
            EDIT => ("e", cmd),
            MERGE => ("e", cmd | Flags::Shift),
            RENAME => ("r", cmd),
            PIN => ("p", cmd),
            ASSIGN => ("n", Flags::Shift | cmd),
            ENQUEUE => ("c", Flags::Shift | cmd),
            STACK_LEFT => ("[", cmd),
            STACK_RIGHT => ("]", cmd),
            ALL => ("a", cmd),
            UNDO => ("z", cmd),
            NEW => ("n", cmd),
            PAUSE => ("t", cmd),
            SETTINGS => (",", cmd),
            QUIT => ("q", cmd),
            _ => ("", none),
        }
    }

    fn menu_command(
        &self,
        menu: &NSMenu,
        tag: isize,
        title: &str,
        symbol: &str,
        panel_key: Option<usize>,
    ) {
        let (key, modifiers) = Self::menu_key(tag, panel_key);
        // SAFETY: The application owns Target throughout menu tracking and
        // its menuItem: action accepts exactly one NSMenuItem sender.
        let item = unsafe {
            let item = NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(self.target.mtm()),
                &NSString::from_str(title),
                Some(sel!(menuItem:)),
                &NSString::from_str(key),
            );
            item.setTarget(Some(&self.target));
            item
        };
        item.setTag(tag);
        item.setKeyEquivalentModifierMask(modifiers);
        let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str(symbol),
            None,
        );
        item.setImage(image.as_deref());
        menu.addItem(&item);
    }

    pub fn items_menu(
        &self,
        selection: Option<Selection>,
        in_queue: bool,
        recording: bool,
        can_undo: bool,
        board_lock: Option<bool>,
    ) -> Retained<NSMenu> {
        use clipboard_core::Filter;
        let mtm = self.target.mtm();
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Kart işlemleri"));
        menu.setAutoenablesItems(false);
        let add =
            |tag, title: &str, symbol: &str| self.menu_command(&menu, tag, title, symbol, None);
        let line = || menu.addItem(&NSMenuItem::separatorItem(mtm));
        let any = selection.is_some();
        if let Some(Selection {
            kind,
            multiple,
            color,
            source,
        }) = selection
        {
            add(USE, "Seçimi kullan", "return");
            add(COPY, "Kopyala", "doc.on.doc");
            if kind != Filter::Images {
                add(PLAIN, "Düz metin olarak kullan", "textformat");
            }
            match kind {
                Filter::Links => add(OPEN_ORIGINAL, "Tarayıcıda aç", "safari"),
                Filter::Files => add(OPEN_ORIGINAL, "Finder’da göster", "folder"),
                _ => {}
            }
            line();
            add(PREVIEW, "Önizle", "eye");
            if kind == Filter::Images && board_lock != Some(true) {
                add(OCR, "Görseldeki metni çıkar…", "text.viewfinder");
                add(ROTATE, "90° sağa döndür", "rotate.right");
            } else if !matches!(kind, Filter::Files | Filter::Images) {
                add(EDIT, "Düzenle…", "pencil");
            }
            if board_lock != Some(true) {
                if multiple {
                    add(MERGE, "Birleştirip düzenle…", "text.append");
                } else if color {
                    add(COLOR_RGB, "RGB olarak düzenle…", "paintpalette");
                    add(COLOR_HEX, "HEX olarak düzenle…", "number");
                }
            }
            if !multiple && kind != Filter::Files && board_lock != Some(true) {
                add(SAVE_FILE, "Dosya olarak kaydet…", "square.and.arrow.down");
            }
            add(RENAME, "Yeniden adlandır…", "character.cursor.ibeam");
            if board_lock != Some(true) {
                add(PIN, "Sabitle veya kaldır", "pin");
                add(ASSIGN, "Panoya ekle…", "folder.badge.plus");
            }
            if in_queue {
                line();
                add(STACK_LEFT, "Sırada öne taşı", "arrow.left");
                add(STACK_RIGHT, "Sırada geri taşı", "arrow.right");
                add(REMOVE_STACK, "Sıradan çıkar", "minus.circle");
                add(STACK_ALL, "Tüm sırayı kullan", "square.stack");
                add(STACK_CLEAR, "Sırayı boşalt", "clear");
            } else if board_lock != Some(true) {
                add(ENQUEUE, "Sıraya ekle", "text.badge.plus");
            }
            line();
            add(ALL, "Tümünü seç", "checkmark.circle");
            // Backspace removes the item from the queue in queue mode.
            if !in_queue && board_lock != Some(true) {
                add(DELETE, "Kartı sil", "trash");
            }
            if let Some(source) = source.filter(|_| !multiple) {
                add(IGNORE_SOURCE, &ignore_title(source), "nosign");
            }
        }
        if let Some(lock) = board_lock {
            if lock {
                add(LOCK, "Pano kilidini kaldır", "lock.open");
            } else {
                add(LOCK, "Panoyu kilitle…", "lock");
            }
        }
        if can_undo {
            add(UNDO, "Silmeyi geri al", "arrow.uturn.backward");
        }
        if any || board_lock.is_some() || can_undo {
            line();
        }
        add(
            RECORD_QUEUE,
            if recording {
                "Sıraya kaydı bitir"
            } else {
                "Yeni kopyaları sıraya al"
            },
            "square.stack",
        );
        add(NEW, "Yeni metin…", "square.and.pencil");
        add(
            COMPACT,
            "Kompakt görünümü değiştir",
            "rectangle.compress.vertical",
        );
        add(SETTINGS, "Ayarlar…", "gearshape");
        menu
    }

    pub fn menu(&self, paused: bool, recording: bool, key: Option<usize>) -> Retained<NSMenu> {
        let mtm = self.target.mtm();
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Clipboard Studio"));
        menu.setAutoenablesItems(false);
        let add = |tag, title, symbol| self.menu_command(&menu, tag, title, symbol, key);
        add(OPEN, "Pano geçmişi", "doc.on.clipboard");
        add(
            RECORD_QUEUE,
            if recording {
                "Sıraya kaydı bitir"
            } else {
                "Yeni kopyaları sıraya al"
            },
            "square.stack",
        );
        add(NEW, "Yeni metin…", "square.and.pencil");
        add(STACK_NEXT, "Sıradakini kullan", "forward.end");
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        if paused {
            add(PAUSE, "Kayda devam et", "play.circle");
        } else {
            add(PAUSE, "Kaydı duraklat", "pause.circle");
            add(PAUSE_FIVE, "5 dakika duraklat", "timer");
            add(PAUSE_FIFTEEN, "15 dakika duraklat", "timer");
            add(PAUSE_HOUR, "1 saat duraklat", "timer");
        }
        add(SETTINGS, "Ayarlar…", "gearshape");
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        add(QUIT, "Clipboard Studio’dan çık", "power");
        menu
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_application_names_do_not_widen_the_menu() {
        assert_eq!(ignore_title("Safari"), "“Safari” kopyalarını kaydetme");
        let name = "Örnek Uygulamalar Şirketi Pro 2026";
        assert_eq!(
            ignore_title(name),
            "“Örnek Uygulamalar Şirketi Pr…” kopyalarını kaydetme"
        );
        assert_eq!(ignore_title(&name[..5]).matches('…').count(), 0);
    }

    #[test]
    fn panel_equivalents_follow_the_registration_id() {
        use NSEventModifierFlags as Flags;
        for (index, flags) in [
            (0, Flags::Shift | Flags::Command),
            (1, Flags::Control | Flags::Shift),
            (2, Flags::Control | Flags::Option),
            (clipboard_core::WIN_V, Flags::Control),
        ] {
            assert_eq!(Native::menu_key(OPEN, Some(index)), ("v", flags));
        }
        for unavailable in [None, Some(usize::MAX)] {
            assert_eq!(Native::menu_key(OPEN, unavailable), ("", Flags::empty()));
        }
    }
}
