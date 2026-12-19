//! Construct filters only when requested. No text or app list is saved in
//! search-field recents, and locked cards never contribute suggestions.
use super::widgets::{Obj, muted, symbol};
use crate::Target;
use clipboard_core::History;
use objc2::{MainThreadOnly, runtime::ProtocolObject, sel};
use objc2_app_kit::*;
use objc2_foundation::{NSRect, NSString, ns_string};

pub(super) fn control(view: &NSView, target: &Target, frame: NSRect) -> Obj<NSPopUpButton> {
    let mtm = target.mtm();
    let button = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), frame, true);
    button.setBordered(false);
    button.setUsesItemFromMenu(true);
    button.setAltersStateOfSelectedItem(false);
    button.setImagePosition(NSCellImagePosition::ImageOnly);

    button.setContentTintColor(Some(&muted()));
    button.setToolTip(Some(ns_string!("Arama filtreleri  ⌘F ⌘F")));
    if let Some(cell) = button
        .cell()
        .and_then(|cell| cell.downcast::<NSPopUpButtonCell>().ok())
    {
        cell.setArrowPosition(NSPopUpArrowPosition::NoArrow);
    }
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), ns_string!("Arama filtreleri"));
    let face = NSMenuItem::new(mtm);
    face.setImage(symbol("line.3.horizontal.decrease.circle", 15.).as_deref());
    menu.addItem(&face);
    button.setMenu(Some(&menu));
    menu.setDelegate(Some(ProtocolObject::from_ref(target)));
    button.setFrame(frame);
    view.addSubview(&button);
    button
}

pub fn filters(menu: &NSMenu, history: &History, target: &Target) {
    let mtm = target.mtm();
    // AppKit reserves the first item of a pull-down button for its face.
    while menu.numberOfItems() > 1 {
        menu.removeItemAtIndex(menu.numberOfItems() - 1);
    }
    let section = |title: &str| {
        menu.addItem(&NSMenuItem::sectionHeaderWithTitle(
            &NSString::from_str(title),
            mtm,
        ));
    };
    let add = |label: &str, token: &str| {
        // SAFETY: Target implements filterTerm: for NSMenuItem and outlives the
        // tracking loop. representedObject is a retained immutable NSString.
        let item = unsafe {
            let item = NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &NSString::from_str(label),
                Some(sel!(filterTerm:)),
                ns_string!(""),
            );
            item.setTarget(Some(target));
            item.setRepresentedObject(Some(&NSString::from_str(token)));
            item
        };
        menu.addItem(&item);
    };
    section("Kopyalanma zamanı");
    for (name, token) in [
        ("Son bir saat", "son:1sa"),
        ("Bugün", "tarih:bugün"),
        ("Dün", "tarih:dün"),
        ("Son 7 gün", "son:7g"),
        ("Son 30 gün", "son:30g"),
    ] {
        add(name, token);
    }
    let mut buffer = [""; 10];
    let sources = visible_sources(history, &mut buffer);
    if !sources.is_empty() {
        section("Kaynak uygulama");
        for source in sources {
            add(source, &format!("app:\"{source}\""));
        }
    }
    section("İçerik");
    for (label, token) in [
        ("Sabitler", "tür:sabit"),
        ("Metin", "tür:metin"),
        ("Bağlantı", "tür:bağlantı"),
        ("Kod", "tür:kod"),
        ("Renk", "tür:renk"),
        ("Biçimli metin", "tür:biçimli"),
        ("Görsel", "tür:görsel"),
        ("Dosya", "tür:dosya"),
    ] {
        add(label, token);
    }
    menu.addItem(&NSMenuItem::separatorItem(mtm));
    add("Aramayı temizle", "");
}

fn visible_sources<'buf, 'cards>(
    history: &'cards History,
    sources: &'buf mut [&'cards str; 10],
) -> &'buf [&'cards str] {
    // The menu shows the first ten distinct visible sources, sorted by name.
    // Keep borrowed strings on the stack even for a full history.
    let mut used = 0;
    for entry in history.items() {
        if history.settings.locked.contains(&entry.board)
            || entry.source.is_empty()
            || entry.source.contains(clipboard_core::SEARCH_QUOTES)
            || entry.source.chars().any(char::is_control)
            || entry.source.chars().count() > 50
        {
            continue;
        }
        let source = entry.source.as_str();
        if let Err(at) = sources[..used].binary_search(&source) {
            sources.copy_within(at..used, at + 1);
            sources[at] = source;
            used += 1;
            if used == sources.len() {
                break;
            }
        }
    }
    &sources[..used]
}

#[cfg(test)]
mod tests {
    use super::*;
    use clipboard_core::Content;

    #[test]
    fn first_ten_visible_sources_are_unique_sorted_and_safe() -> Result<(), &'static str> {
        let mut history = History::new();
        for source in [
            "Oldest",
            "A",
            "B",
            "C",
            "D",
            "E",
            "F",
            "G",
            "H",
            "I",
            "J",
            "J",
            "bad\"name",
            "smart”quote",
            "Locked",
        ] {
            let plain = history.items().len().to_string();
            let id = history
                .push(Content::Text { plain, rich: None }, source.to_owned())
                .ok_or("missing item")?;
            if source == "Locked" {
                assert!(history.assign_board(id, "Özel"));
                assert!(history.set_locked("Özel", true));
            }
        }
        let mut slots = [""; 10];
        assert_eq!(
            visible_sources(&history, &mut slots),
            ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J"]
        );
        Ok(())
    }
}
