//! Deliver a deterministic OCR result after the user has changed selection.
use super::*;

pub(super) fn check_selection(a: &mut App) -> Result<(), String> {
    a.command(CLEAR_SEARCH);
    a.command(TAB + 5);
    let source = a.browse.current().ok_or("Örnek görsel yok")?;
    a.command(TAB);
    let other = a.browse.current().ok_or("Örnek kart yok")?;
    check(other != source, "Görselden farklı seçim")?;
    let recognize = |a: &mut App| {
        a.apply_image_result(
            source,
            false,
            Ok(Content::Text {
                plain: "Örnek tanınan yazı".into(),
                rich: None,
            }),
        )
    };
    recognize(a);
    check(
        a.browse.current() == Some(other),
        "OCR sırasında seçim değişimi",
    )?;
    let image = a
        .browse
        .ids
        .iter()
        .position(|id| *id == source)
        .ok_or("Görsel kayıp")?;
    a.browse.choose(image, false, true);
    recognize(a);
    check(
        a.browse.current() == Some(source) && a.browse.selection() == [other, source],
        "OCR sırasında çoklu seçim",
    )?;
    a.browse.unmark();
    a.command(NEW);
    recognize(a);
    check(
        a.browse.current() == Some(source) && matches!(a.page(), Some(Page::Editor(_))),
        "OCR sırasında taslağı koru",
    )?;
    a.command(ESCAPE);
    recognize(a);
    check(
        a.browse.current() == a.browse.ids.first().copied() && a.browse.current() != Some(source),
        "Seçili görselin OCR sonucuna geçiş",
    )?;
    a.command(TAB + 5);
    a.command(ENQUEUE);
    a.command(ROTATE);
    a.command(RENAME);
    a.finish_image();
    let rotated = a.browse.current().ok_or("Döndürülen görsel kayıp")?;
    check(
        rotated != source
            && a.browse.stack.last() == Some(&rotated)
            && matches!(a.page(),Some(Page::Editor(e)) if e.id == Some(rotated)),
        "Döndürme sırasında sırayı ve ad düzenleyicisini koru",
    )?;
    a.command(ESCAPE);
    Ok(())
}
