//! Dispatch synthetic keys inside the demo controller only.
use super::*;
use objc2_app_kit::NSTextInputClient;
use objc2_foundation::{NSPoint, NSRange};

/// Text input that AppKit places at the insertion point.
const AT_CURSOR: NSRange = NSRange {
    location: isize::MAX as usize,
    length: 0,
};

fn search_field() -> Result<Retained<NSTextView>, String> {
    with(|a| a.panel.as_ref().and_then(Panel::editor))
        .and_then(|text| text.downcast::<NSTextView>().ok())
        .ok_or_else(|| "Arama alanı odakta değil.".into())
}

pub(super) fn check_shortcuts() -> Result<(), String> {
    let window = with(|a| a.panel.as_ref().map(Panel::number)).ok_or("Deneme paneli yok")?;
    let event = |code, text: &str, flags, repeat| {
        let chars = NSString::from_str(text);
        NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown, NSPoint::new(0., 0.), flags, 1., window, None, &chars, &chars, repeat, code,
        ).ok_or("Tuş olayı üretilemedi")
    };
    // A physical A key with an F equivalent must start a search, not select all.
    let search = event(0, "f", Flags::Command, false)?;
    check(
        key(&search) && with(|a| a.panel.as_ref().and_then(Panel::editor).is_some()),
        "Klavye düzenine göre arama",
    )?;
    let enqueue = event(8, "C", Flags::Command | Flags::Shift, false)?;
    check(
        key(&enqueue) && with(|a| a.browse.stack.len() == 1),
        "Arama alanında sıraya ekleme",
    )?;
    with(|a| {
        a.command(STACK);
        a.command(ESCAPE);
        a.command(FOCUS);
    });
    check(
        with(|a| a.visible() && !a.browse.queuing && a.browse.stack.len() == 1),
        "Sıradan geçmişe dönüş",
    )?;
    let extend = event(124, "\u{f703}", Flags::Shift, true)?;
    check(
        key(&extend) && with(|a| a.browse.marked.len() == 2),
        "Basılı tutarak seçim genişletme",
    )?;
    let selection = with(|a| {
        let selected = a.browse.selection();
        a.scroll_cards(3);
        selected
    });
    check(
        with(|a| a.browse.selected == 4 && a.browse.selection() == selection),
        "Kaydırmada çoklu seçimi koruma",
    )?;
    with(|a| {
        a.command(STACK_CLEAR);
        a.insert_filter("📌 rap");
        a.command(FOCUS);
    });
    let typing = event(31, "o", Flags::empty(), false)?;
    check(
        !key(&typing)
            && with(|a| {
                a.panel
                    .as_ref()
                    .and_then(Panel::editor)
                    .is_some_and(|text| {
                        let range = text.selectedRange();
                        range.length == 0
                            && range.location > 0
                            && range.location == text.string().length()
                    })
            }),
        "Yazmaya devam ederken UTF-16 imleci",
    )?;
    with(|a| {
        a.command(CLEAR_SEARCH);
        a.command(FOCUS);
    });

    for (code, text) in [(96, "\u{f708}"), (105, "\u{f710}"), (114, "\u{f746}")] {
        let function = event(code, text, Flags::Function, false)?;
        check(
            !key(&function) && search_field().is_err(),
            "İşlev tuşlarında arama açmama",
        )?;
    }
    let dead_key = event(33, "", Flags::Option, false)?;
    check(
        !key(&dead_key) && search_field().is_ok(),
        "Ölü tuşla aramaya başlama",
    )?;

    let field = search_field()?;
    let undo = event(6, "z", Flags::Command, false)?;
    let redo = event(6, "z", Flags::Command | Flags::Shift, false)?;
    let query = |expected: &str| {
        field.string().to_string() == expected && with(|a| a.browse.query == expected)
    };
    let typed = NSString::from_str("rapor");
    // SAFETY: The text is an NSString and the range asks for the cursor.
    unsafe { field.insertText_replacementRange(&typed, AT_CURSOR) };
    check(query("rapor"), "Arama alanına yazma")?;
    check(key(&undo) && query(""), "Arama alanında geri alma")?;
    check(key(&redo) && query("rapor"), "Arama alanında yineleme")?;

    // While an input method composes text, these keys belong to it alone.
    let marked = NSString::from_str("´");
    // SAFETY: The text is an NSString and both ranges are valid.
    unsafe {
        field.setMarkedText_selectedRange_replacementRange(&marked, NSRange::new(1, 0), AT_CURSOR);
    }
    for (code, text) in [(53, "\u{1b}"), (36, "\r"), (125, "\u{f701}")] {
        let composing = event(code, text, Flags::empty(), false)?;
        check(
            !key(&composing) && with(|a| a.visible() && a.browse.selected == 0),
            "Bileşik karakter girişini bölmeme",
        )?;
    }
    field.unmarkText();
    with(|a| {
        a.command(CLEAR_SEARCH);
        a.command(FOCUS);
    });

    // The key left of the period on a Turkish keyboard keeps its position.
    let settings = event(43, "ö", Flags::Command, false)?;
    for open in [true, false] {
        check(
            key(&settings) && with(|a| matches!(a.page(), Some(Page::Settings(_)))) == open,
            "Türkçe klavyede ayar kısayolu",
        )?;
    }
    with(|a| {
        a.message = None;
        a.render();
    });
    Ok(())
}
