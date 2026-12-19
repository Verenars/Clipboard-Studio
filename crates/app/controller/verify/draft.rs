//! Test temporary editor suspension against the isolated demo history.
use super::*;
use objc2_foundation::NSRange;

fn write_draft(a: &App) -> Result<(), String> {
    let Some(Page::Editor(editor)) = a.page() else {
        return Err("Taslak düzenleyicisi açılmadı.".into());
    };
    editor.text.setString(ns_string!("📎 Taslak"));
    editor.text.setSelectedRange(NSRange::new(3, 6));
    Ok(())
}

pub(super) fn check_resume(a: &mut App) -> Result<(), String> {
    let count = a.history.items().len();
    a.command(NEW);
    write_draft(a)?;
    a.suspend_panel();
    check(a.panel.is_none() && a.draft.is_some(), "Taslağı gizle")?;
    a.command(TOGGLE);
    check(
        matches!(a.page(), Some(Page::Editor(e))
            if e.text.string().to_string() == "📎 Taslak"
                && e.text.selectedRange() == NSRange::new(3, 6))
            && a.history.items().len() == count,
        "Taslağı seçimiyle geri getir",
    )?;
    a.command(TOGGLE);
    let draft = a.draft.as_mut().ok_or("Taslak saklanmadı.")?;
    draft.deadline = Instant::now();
    a.on_timer();
    a.command(TOGGLE);
    check(
        matches!(a.page(), Some(Page::Shelf(_))),
        "Taslak zaman aşımı",
    )?;

    a.command(TAB + 2);
    let source = a.browse.current().ok_or("Metin kartı yok.")?;
    a.command(EDIT);
    write_draft(a)?;
    a.command(TOGGLE);
    a.command(TOGGLE);
    check(
        matches!(a.page(), Some(Page::Editor(e)) if e.id == Some(source))
            && a.browse.current() == Some(source),
        "Düzenlenen kartı koru",
    )?;
    a.command(CLOSE);
    check(a.draft.is_none(), "Açıkça kapatılan taslağı bırak")?;
    a.command(OPEN);
    a.command(NEW);
    write_draft(a)?;
    a.browse.unlocked = Some("Özel".into());
    a.suspend_panel();
    check(a.draft.is_none(), "Kilitli panoda taslak saklama")?;
    a.command(OPEN);
    Ok(())
}
