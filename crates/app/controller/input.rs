//! Window-scoped keyboard, mouse, dragging and trackpad handling.
use super::*;

pub fn scroll(e: &NSEvent) -> bool {
    with(|a| {
        if !matches!(a.page(), Some(Page::Shelf(_))) {
            return false;
        }
        let dx = e.scrollingDeltaX();
        let dy = e.scrollingDeltaY();
        let amount = if dx.abs() > dy.abs() { dx } else { dy };
        if amount == 0. || !amount.is_finite() {
            return true;
        }
        if a.last_scroll.elapsed() > Duration::from_millis(250) {
            a.wheel = 0.
        }
        a.last_scroll = Instant::now();
        a.wheel -= if e.hasPreciseScrollingDeltas() {
            amount / 55.
        } else {
            amount.signum()
        };
        let steps = a.wheel.trunc() as isize;
        if steps != 0 {
            a.wheel -= steps as f64;
            a.scroll_cards(steps);
        }
        true
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Symbol(char),
    Physical(u16),
}

use Key::{Physical, Symbol};

/// Interpret printable Command shortcuts in the active keyboard layout.
/// Keep navigation keys physical. Shift may turn a number into punctuation.
fn shortcut(code: u16, symbol: Option<char>) -> Key {
    if let Some(ch) = symbol
        && (ch.is_ascii_alphanumeric() || matches!(ch, '[' | ']' | ','))
    {
        return Symbol(ch.to_ascii_lowercase());
    }
    if let Some(i) = [18, 19, 20, 21, 23, 22, 26, 28, 25]
        .iter()
        .position(|k| *k == code)
    {
        return Symbol(char::from(b'1' + i as u8));
    }
    // Preserve the conventional positions on non-Latin layouts, but never
    // infer a quit request from a physical letter key alone.
    if symbol.is_some_and(|ch| ch.is_alphabetic() && !ch.is_ascii()) {
        let fallback = match code {
            0 => 'a',
            1 => 's',
            3 => 'f',
            6 => 'z',
            7 => 'x',
            8 => 'c',
            9 => 'v',
            13 => 'w',
            14 => 'e',
            15 => 'r',
            17 => 't',
            30 => ']',
            31 => 'o',
            33 => '[',
            35 => 'p',
            38 => 'j',
            43 => ',',
            45 => 'n',
            _ => return Physical(code),
        };
        return Symbol(fallback);
    }
    Physical(code)
}

/// Whether a key without a shortcut should move typing into the search field.
/// AppKit reports function keys as private-use characters that never produce
/// text. No characters at all means a dead key, the first half of a letter.
fn starts_search(characters: &str) -> bool {
    characters.is_empty()
        || characters
            .chars()
            .any(|c| !c.is_control() && !matches!(c, '\u{f700}'..='\u{f7ff}'))
}

pub fn key(e: &NSEvent) -> bool {
    // An input method owns Return, Esc and the arrows until it has finished
    // composing the current characters.
    if with(|a| a.panel.as_ref().is_some_and(Panel::composing)) {
        return false;
    }
    let flags = e.modifierFlags();
    let cmd = flags.contains(Flags::Command);
    let shift = flags.contains(Flags::Shift);
    let code = if cmd {
        let symbol = e.charactersIgnoringModifiers().and_then(|s| {
            (s.length() == 1)
                .then(|| char::from_u32(u32::from(s.characterAtIndex(0))))
                .flatten()
        });
        shortcut(e.keyCode(), symbol)
    } else {
        Physical(e.keyCode())
    };
    let writing = with(|a| {
        if let Some(Page::Editor(page)) = a.page() {
            Some((page.text.clone(), page.rename))
        } else {
            None
        }
    });
    if let Some((text, rename)) = writing {
        match (cmd, code) {
            (_, Physical(53)) => command(ESCAPE),
            (true, Physical(36 | 76)) if shift && !rename => command(USE_DRAFT),
            (_, Physical(36 | 76)) if cmd || rename => command(COMMIT),
            (true, Symbol('z')) => {
                undo_typing(&text, shift);
            }
            (true, Symbol('s')) => command(COMMIT),
            (true, Symbol('w')) => command(CLOSE),
            (true, Symbol('q')) => command(QUIT),
            (true, _) => return text_action(&text, code),
            _ => return false,
        }
        return true;
    }
    if cmd
        && let Some(text) = with(|a| a.panel.as_ref().and_then(Panel::preview_text))
        && (code == Symbol('a')
            || (code == Symbol('c') && !shift && text.selectedRange().length > 0))
    {
        return text_action(&text, code);
    }
    let editor = with(|a| a.panel.as_ref().and_then(Panel::editor));
    if cmd && let Some(field) = &editor {
        // SAFETY: These standard NSText editing selectors accept nil senders.
        // The field editor is retained through the complete editing action.
        unsafe {
            match code {
                Symbol('a') => field.selectAll(None),
                Symbol('x') => field.cut(None),
                Symbol('c') if !shift && field.selectedRange().length > 0 => field.copy(None),
                Symbol('v') => field.paste(None),
                // With no typing left to undo, a shelf shortcut still applies.
                Symbol('z') if undo_typing(field, shift) => {}
                _ => return key_action(code, cmd, shift, true, e),
            }
        }
        return true;
    }
    key_action(code, cmd, shift, editor.is_some(), e)
}

/// A menu-bar application has no Edit menu that would forward these.
fn undo_typing(text: &NSText, redo: bool) -> bool {
    let Some(manager) = text.undoManager() else {
        return false;
    };
    match redo {
        true if manager.canRedo() => manager.redo(),
        false if manager.canUndo() => manager.undo(),
        _ => return false,
    }
    true
}

fn text_action(text: &NSTextView, code: Key) -> bool {
    // SAFETY: Standard NSText actions accept a nil sender. The retained editor
    // remains live until the action completes.
    unsafe {
        match code {
            Symbol('a') => text.selectAll(None),
            Symbol('x') => text.cut(None),
            Symbol('c') => text.copy(None),
            Symbol('v') => text.paste(None),
            _ => return false,
        }
    }
    true
}

fn key_action(code: Key, cmd: bool, shift: bool, editing: bool, e: &NSEvent) -> bool {
    let (shelf, settings, board, preview) = with(|a| {
        (
            matches!(a.page(), Some(Page::Shelf(_))),
            matches!(a.page(), Some(Page::Settings(_))),
            matches!(a.page(), Some(Page::Board(_))),
            matches!(a.page(), Some(Page::Preview)),
        )
    });
    let tag = match (cmd, code) {
        (_, Physical(53)) => ESCAPE,
        (true, Symbol('w')) => CLOSE,
        (true, Symbol('q')) => QUIT,
        (true, Symbol(',')) => SETTINGS,
        (true, Symbol('t')) => PAUSE,
        (false, Physical(36 | 76)) if settings => EXCLUDE,
        (false, Physical(36 | 76)) if board => SAVE_BOARD,
        _ if settings || board => return false,
        (true, Symbol('s')) if shelf && e.modifierFlags().contains(Flags::Option) => RECORD_QUEUE,
        (true, Symbol('f')) if editing && shelf => FILTERS,
        (true, Symbol('f')) if shelf => SEARCH,
        (true, Physical(51 | 123 | 124)) if editing => return false,
        (true, Symbol('a')) => ALL,
        (true, Symbol('z')) if shift => return false,
        (true, Symbol('z')) => UNDO,
        (true, Symbol('j')) if shelf => SMART,
        (true, Symbol('e')) if shift => MERGE,
        (true, Symbol('e')) => EDIT,
        (true, Symbol('r')) => RENAME,
        (true, Symbol('o')) => OPEN_ORIGINAL,
        (true, Symbol('c')) if shift => ENQUEUE,
        (true, Symbol('[')) => STACK_LEFT,
        (true, Symbol(']')) => STACK_RIGHT,
        (true, Symbol('p')) => PIN,
        (true, Symbol('n')) if shift => ASSIGN,
        (true, Symbol('n')) => NEW,
        (true, Symbol('c')) => COPY,
        (true, Physical(51)) => DELETE,
        (true, Physical(123)) if shelf => PREVIOUS_TAB,
        (true, Physical(124)) if shelf => NEXT_TAB,
        (true, Physical(126)) => FIRST,
        (true, Physical(125)) => LAST,
        (true, Symbol(n @ '1'..='9')) => {
            let slot = n as isize - '1' as isize;
            if shift {
                QUICK_PLAIN + slot
            } else {
                QUICK + slot
            }
        }
        (true, _) => return false,
        (false, Physical(36 | 76)) => {
            if shift {
                PLAIN
            } else {
                USE
            }
        }
        (false, Physical(48)) if shelf => {
            if editing {
                FOCUS
            } else {
                SEARCH
            }
        }
        (false, Physical(125)) => NEXT,
        (false, Physical(126)) => PREVIOUS,
        (false, Physical(123)) if shift && !editing => EXTEND_PREV,
        (false, Physical(124)) if shift && !editing => EXTEND_NEXT,
        (false, Physical(123)) if !editing => PREVIOUS,
        (false, Physical(124)) if !editing => NEXT,
        (false, Physical(116)) => PAGE_UP,
        (false, Physical(121)) => PAGE_DOWN,
        (false, Physical(115)) if !editing => FIRST,
        (false, Physical(119)) if !editing => LAST,
        (false, Physical(51 | 117)) if !editing => DELETE,
        (false, Physical(49)) if !editing || preview => PREVIEW,
        _ => {
            if shelf
                && !editing
                && !e.modifierFlags().contains(Flags::Control)
                && e.characters()
                    .is_some_and(|s| starts_search(&s.to_string()))
            {
                with(App::continue_search)
            }
            return false;
        }
    };
    if !e.isARepeat()
        || matches!(
            tag,
            PREVIOUS | NEXT | PAGE_UP | PAGE_DOWN | EXTEND_NEXT | EXTEND_PREV
        )
    {
        command(tag)
    }
    true
}

pub fn items_menu() -> Option<Retained<NSMenu>> {
    with(|a| {
        Some(
            a.native.items_menu(
                a.browse
                    .current()
                    .and_then(|id| a.history.get(id))
                    .map(|e| Selection {
                        kind: e.kind(),
                        multiple: a.browse.marked.len() > 1,
                        color: e.rgb().is_some(),
                        source: a.ignorable_source(),
                    }),
                a.browse.queuing,
                a.recording,
                a.undo.is_some(),
                (!a.browse.board.is_empty()).then_some(a.browse.unlocked.is_some()),
            ),
        )
    })
}

const DRAG_THRESHOLD: f64 = 5.0;

fn distance(a: &NSEvent, b: &NSEvent) -> f64 {
    let start = a.locationInWindow();
    let end = b.locationInWindow();
    (start.x - end.x).hypot(start.y - end.y)
}

/// A modifier-assisted selection or drag must not paste. In single-click
/// mode ignore a second click instead of sending the item twice.
fn click_action(single: bool, flags: Flags, clicks: isize, distance: f64) -> Option<isize> {
    if distance >= DRAG_THRESHOLD
        || flags.intersects(Flags::Shift | Flags::Control | Flags::Command | Flags::Option)
    {
        return None;
    }
    (clicks == if single { 1 } else { 2 }).then_some(USE)
}

/// Keep AppKit's nested drag and menu tracking loops outside the controller borrow.
pub fn mouse(event: &NSEvent) -> bool {
    if event.r#type() == NSEventType::LeftMouseDown
        && with(|a| {
            if !matches!(a.page(), Some(Page::Shelf(_))) {
                return false;
            }
            if let Some(window) = event.window(a.mtm)
                && event.locationInWindow().y > window.frame().size.height - 11.
            {
                a.resize = Some(NSEvent::mouseLocation().y);
                return true;
            }
            false
        })
    {
        return true;
    }
    if event.r#type() == NSEventType::LeftMouseUp {
        return with(|a| {
            if a.resize.take().is_some() {
                a.drag = None;
                return true;
            }
            let Some((down, _, id)) = a.drag.take() else {
                return false;
            };
            // Release must still be over the originally pressed card. A copy
            // may have arrived while the pointer was held down.
            if let Some(Page::Shelf(s)) = a.page()
                && let Some((slot, _)) = s.hit(event)
                && a.browse.ids.get(a.browse.offset + slot) == Some(&id)
                && a.browse.current() == Some(id)
                && a.browse.marked.is_empty()
                && down.windowNumber() == event.windowNumber()
                && let Some(action) = click_action(
                    a.history.settings.direct,
                    down.modifierFlags() | event.modifierFlags(),
                    down.clickCount(),
                    distance(&down, event),
                )
            {
                a.command(action);
            }
            true
        });
    }
    if event.r#type() == NSEventType::LeftMouseDragged {
        if with(|a| {
            let Some(y) = a.resize else { return false };
            let dy = NSEvent::mouseLocation().y - y;
            if dy.abs() > 18. && a.history.settings.compact != (dy < 0.) {
                a.resize = Some(NSEvent::mouseLocation().y);
                a.command(COMPACT);
            }
            true
        }) {
            return true;
        }
        let drag = with(|a| {
            let (down, _, _) = a.drag.as_ref()?;
            if distance(down, event) < DRAG_THRESHOLD {
                return None;
            }
            let (down, view, id) = a.drag.take()?;
            let Some(Page::Shelf(s)) = a.page() else {
                return None;
            };
            let (slot, _) = s.hit(&down)?;
            if a.browse.ids.get(a.browse.offset + slot) != Some(&id)
                || !a.history.visible(id, a.browse.unlocked.as_deref())
            {
                return None;
            }
            Some((down, view, a.history.get(id)?.content.clone()))
        });
        if let Some((down, view, clip)) = drag {
            return clipboard_macos::drag::start(&view, &down, &clip);
        }
        return with(|a| a.drag.is_some());
    }
    let hit = with(|a| {
        a.drag = None;
        let Some(Page::Shelf(s)) = a.page() else {
            return None;
        };
        let (slot, view) = s.hit(event)?;
        let position = a.browse.offset + slot;
        let id = *a.browse.ids.get(position)?;
        let flags = event.modifierFlags();
        let context =
            event.r#type() == NSEventType::RightMouseDown || flags.contains(Flags::Control);
        if !(context && a.browse.marked.contains(&id)) {
            a.browse.choose(
                position,
                flags.contains(Flags::Shift),
                flags.contains(Flags::Command),
            );
        }
        a.command(FOCUS);
        a.render_selection();
        if !context {
            a.drag = Some((event.retain(), view.clone(), id));
        }
        Some((view, context))
    });
    if let Some((view, context)) = hit {
        if context && let Some(menu) = items_menu() {
            NSMenu::popUpContextMenu_withEvent_forView(&menu, event, &view);
        }
        true
    } else {
        false
    }
}

pub(super) fn show_filters() {
    // Menu tracking runs a nested event loop. Release the mutable app borrow
    // before it can call back into the target to apply the selected filter.
    if let Some(button) = with(|a| {
        let Some(Page::Shelf(s)) = a.page() else {
            return None;
        };
        Some(s.filters.clone())
    }) {
        // SAFETY: The main-thread control is retained through the tracking loop.
        // AppKit permits a nil sender for keyboard activation.
        unsafe { button.performClick(None) };
    }
}

pub fn update_filters(menu: &NSMenu) {
    with(|a| clipboard_ui::filters(menu, &a.history, &a.native.target));
}

pub fn apply_filter(token: &str) {
    with(|app| app.insert_filter(token))
}

impl App {
    /// Scrolling moves the viewport without cancelling a multi-selection.
    pub(super) fn scroll_cards(&mut self, steps: isize) {
        self.browse.step(steps);
        self.render_selection();
    }

    pub(super) fn insert_filter(&mut self, token: &str) {
        if !matches!(self.page(), Some(Page::Shelf(_))) {
            return;
        }
        if token.is_empty() {
            self.command(CLEAR_SEARCH);
            return;
        }
        self.browse.queuing = false;
        self.browse.query = filtered(&self.browse.query, token);
        self.refresh(true);
        self.continue_search();
    }

    /// AppKit selects the entire field on focus. Typing on the shelf should
    /// extend the current query, including non-BMP characters, at its end.
    fn continue_search(&mut self) {
        self.command(SEARCH);
        if let Some(editor) = self.panel.as_ref().and_then(Panel::editor) {
            editor.setSelectedRange(objc2_foundation::NSRange::new(editor.string().length(), 0));
        }
    }
}

/// Replace the selected category without breaking quoted phrases or values.
fn filtered(query: &str, token: &str) -> String {
    let family = |value: &str| match value
        .split_once(':')
        .map(|(k, _)| k.to_lowercase())
        .as_deref()
    {
        Some("app" | "source" | "kaynak" | "uygulama") => 1,
        Some("son" | "tarih" | "date" | "age" | "yas" | "yaş") => 2,
        Some("tür" | "tur" | "type" | "tip") => 3,
        _ => 0,
    };
    let group = family(token);
    let mut text = String::with_capacity(query.len() + token.len() + 2);
    for term in
        clipboard_core::search_tokens(query).filter(|term| group == 0 || family(term) != group)
    {
        text.push_str(term);
        text.push(' ');
    }
    text.push_str(token);
    text.push(' ');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_symbols_follow_the_layout_without_guessing_quit() {
        assert_eq!(shortcut(12, Some('a')), Symbol('a'));
        assert_eq!(shortcut(12, Some('F')), Symbol('f'));
        assert_eq!(shortcut(12, Some('й')), Physical(12));
        assert_eq!(shortcut(0, Some('q')), Symbol('q'));
        assert_eq!(shortcut(18, Some('!')), Symbol('1'));
        assert_eq!(shortcut(8, Some('с')), Symbol('c'));
        for (code, turkish, expected) in [(33, 'ğ', '['), (30, 'ü', ']'), (43, 'ö', ',')] {
            assert_eq!(shortcut(code, Some(turkish)), Symbol(expected));
        }
        assert_eq!(shortcut(123, None), Physical(123));
    }

    #[test]
    fn only_text_and_dead_keys_start_a_search() {
        for typed in ["a", "İ", "5", "é", "🍀", "", "\u{f8ff}"] {
            assert!(starts_search(typed), "{typed:?}");
        }
        // F1, F5, F19, Insert, Print Screen and Help, then control characters.
        for key in [
            "\u{f704}", "\u{f708}", "\u{f716}", "\u{f727}", "\u{f72e}", "\u{f746}", "\t", "\u{1b}",
            "\u{7f}",
        ] {
            assert!(!starts_search(key), "{key:?}");
        }
    }

    #[test]
    fn click_only_commits_once_and_keeps_selection_gestures() {
        assert_eq!(click_action(true, Flags::empty(), 1, 1.2), Some(USE));
        assert_eq!(click_action(true, Flags::empty(), 2, 0.), None);
        assert_eq!(click_action(false, Flags::empty(), 1, 0.), None);
        assert_eq!(click_action(false, Flags::empty(), 2, 0.), Some(USE));
        assert_eq!(click_action(true, Flags::empty(), 1, 5.), None);
        for modifier in [Flags::Command, Flags::Shift, Flags::Control, Flags::Option] {
            assert_eq!(click_action(true, modifier, 1, 0.), None);
        }
    }

    #[test]
    fn replaces_one_filter_preserving_spaces_and_quoted_words() {
        assert_eq!(
            filtered("app:“Visual Studio Code” rapor tarih:dün", "app:Notlar"),
            "rapor tarih:dün app:Notlar "
        );
        assert_eq!(
            filtered("„rapor tür:renk taslak” tür:metin", "tür:kod"),
            "„rapor tür:renk taslak” tür:kod "
        );
        assert_eq!(
            filtered(
                r#"app:"Visual Studio" "ad:örnek rapor" son:1g"#,
                "tarih:dün"
            ),
            r#"app:"Visual Studio" "ad:örnek rapor" tarih:dün "#
        );
        assert_eq!(
            filtered(r#"apple app:"Visual Studio" tür:kod"#, "app:Zed"),
            "apple tür:kod app:Zed "
        );
    }
}
