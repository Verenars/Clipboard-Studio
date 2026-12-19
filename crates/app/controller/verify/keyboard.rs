//! Dispatch synthetic keys inside the demo controller only.
use super::*;
use objc2_foundation::NSPoint;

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
        a.message = None;
        a.command(CLEAR_SEARCH);
        a.command(FOCUS);
    });
    Ok(())
}
