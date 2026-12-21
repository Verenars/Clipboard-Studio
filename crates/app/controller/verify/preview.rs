//! Exercise a real AppKit preview without reading the system pasteboard.
use super::*;
use objc2_foundation::NSRange;

fn text_view(view: Retained<NSView>) -> Option<Retained<NSTextView>> {
    match view.downcast::<NSTextView>() {
        Ok(text) => Some(text),
        Err(view) => view.subviews().iter().find_map(text_view),
    }
}

pub(super) fn check_reuse(a: &mut App) -> Result<(), String> {
    let text = |s: &str| Content::Text {
        plain: s.into(),
        rich: None,
    };
    let original = text("Önizleme seçimi");
    let id = a
        .history
        .push(original.clone(), "Notlar".into())
        .map_err(|error| format!("Önizleme metni eklenemedi. {error}"))?;
    a.command(TAB);
    a.command(PREVIEW);
    let number = a.panel.as_ref().ok_or("Panel yok")?.number();
    let window = NSApplication::sharedApplication(a.mtm)
        .windowWithWindowNumber(number)
        .ok_or("Önizleme penceresi bulunamadı.")?;
    let body = || window.contentView().ok_or("Önizleme görünümü yok.");
    let first = body()?;
    let field = text_view(first.clone()).ok_or("Önizleme metin görünümü yok.")?;
    window.makeFirstResponder(Some(&field));
    let range = NSRange::new(2, 4);
    field.setSelectedRange(range);
    check(a.board.demo_feed(&text("Başka kart")), "Özel panoya yaz")?;
    check(a.capture(), "Önizleme sırasında yakala")?;
    a.render();
    check(
        a.browse.current() == Some(id)
            && std::ptr::eq(&*first, &*body()?)
            && field.selectedRange() == range,
        "Önizlemede metin seçimini koru",
    )?;
    check(
        a.history.push(original, "Mail".into()) == Ok(id),
        "Önizleme kaynağını değiştir",
    )?;
    a.modified();
    let changed = body()?;
    check(!std::ptr::eq(&*first, &*changed), "Önizlemede yeni kaynak")?;
    a.command(PIN);
    let pinned = body()?;
    check(!std::ptr::eq(&*changed, &*pinned), "Önizlemede yeni sabit")?;
    a.command(NEXT);
    check(!std::ptr::eq(&*pinned, &*body()?), "Önizlemede yeni kart")?;
    a.command(ESCAPE);
    Ok(())
}
