//! Test unsaved edits against the isolated demo history.
use super::*;
use objc2_app_kit::NSTextInputClient;
use objc2_foundation::NSRange;

const TEXT: &str = "📎 Taslak";
const SELECTION: NSRange = NSRange {
    location: 3,
    length: 6,
};

fn write_draft(a: &App) -> Result<(), String> {
    let Some(Page::Editor(editor)) = a.page() else {
        return Err("Taslak düzenleyicisi açılmadı.".into());
    };
    editor.text.setString(&NSString::from_str(TEXT));
    editor.text.setSelectedRange(SELECTION);
    Ok(())
}

/// The editor is on screen with its text and selection, for this card.
fn editing(a: &App, id: Option<u64>) -> bool {
    a.visible()
        && matches!(a.page(), Some(Page::Editor(e))
            if e.id == id
                && e.text.string().to_string() == TEXT
                && e.text.selectedRange() == SELECTION)
}

pub(super) fn check_resume(a: &mut App) -> Result<(), String> {
    let count = a.history.items().len();
    a.command(NEW);
    write_draft(a)?;
    a.suspend_panel();
    check(a.panel.is_none() && a.draft.is_some(), "Taslağı gizle")?;
    a.command(TOGGLE);
    check(
        editing(a, None) && a.draft.is_none() && a.history.items().len() == count,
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
        editing(a, Some(source)) && a.browse.current() == Some(source),
        "Düzenlenen kartı koru",
    )?;
    a.command(CLOSE);
    check(a.draft.is_none(), "Açıkça kapatılan taslağı bırak")?;
    a.command(OPEN);
    check_navigation(a)?;
    check_missing_card(a)?;
    check_paused_save(a)?;
    check_locked_board(a)
}

/// The status menu and global shortcuts stay available during an edit.
fn check_navigation(a: &mut App) -> Result<(), String> {
    a.command(NEW);
    write_draft(a)?;
    a.command(SETTINGS);
    check(
        matches!(a.page(), Some(Page::Settings(_))) && a.draft.is_some(),
        "Düzenlerken ayarları aç",
    )?;
    a.command(ESCAPE);
    check(editing(a, None), "Ayarlardan taslağa dön")?;
    a.command(SETTINGS);
    a.command(CLOSE);
    a.command(NEW);
    check(
        editing(a, None),
        "Yeni metin saklanan taslağın yerine geçmez",
    )?;
    for tag in [OPEN, NEW] {
        a.command(tag);
        check(editing(a, None), "Açık düzenlemeyi menü komutunda koru")?;
    }

    // Undo history must not cross over from a removed text view.
    if let Some(Page::Editor(editor)) = a.page() {
        let end = NSRange::new(editor.text.string().length(), 0);
        // SAFETY: The text is an NSString and the range is at the end.
        unsafe {
            editor
                .text
                .insertText_replacementRange(ns_string!(" eki"), end)
        };
    }
    let undoable = |a: &App| match a.page() {
        Some(Page::Editor(e)) => e.text.undoManager().is_some_and(|m| m.canUndo()),
        _ => false,
    };
    check(undoable(a), "Düzenleyicide geri alma")?;
    a.command(SETTINGS);
    a.command(SETTINGS);
    check(
        !undoable(a)
            && matches!(a.page(), Some(Page::Editor(e)) if e.text.string().to_string() == format!("{TEXT} eki")),
        "Kaldırılan görünümün geri alma kayıtları",
    )?;

    // The queue shortcut uses a card without consuming the text.
    write_draft(a)?;
    a.browse.stack = a.browse.ids.first().copied().into_iter().collect();
    a.command(STACK_NEXT);
    check(
        a.browse.stack.is_empty() && editing(a, None),
        "Düzenlerken sıradaki kartı kullan",
    )?;
    a.command(STACK_NEXT);
    check(
        editing(a, None)
            && matches!(a.page(), Some(Page::Editor(e)) if e.message().starts_with("Sıra boş")),
        "Boş sırada düzenleyiciyi koru",
    )?;
    a.command(ESCAPE);
    check(
        a.draft.is_none() && matches!(a.page(), Some(Page::Shelf(_))),
        "Vazgeçilen taslağı bırak",
    )
}

/// A card can expire or be evicted while its text is being edited.
fn check_missing_card(a: &mut App) -> Result<(), String> {
    for hidden in [false, true] {
        a.command(TAB);
        let source = a
            .history
            .push(
                Content::Text {
                    plain: "Silinecek kart".into(),
                    rich: None,
                },
                "Test".into(),
            )
            .map_err(|error| format!("Geçici kart eklenemedi. {error}"))?;
        a.refresh(true);
        check(a.browse.current() == Some(source), "Geçici kartı seç")?;
        a.command(EDIT);
        write_draft(a)?;
        if hidden {
            a.command(TOGGLE);
        }
        a.history.take(source).ok_or("Geçici kart silinemedi.")?;
        a.modified();
        if hidden {
            a.command(TOGGLE);
            check(editing(a, None), "Kartı silinen taslağı geri getir")?;
        }
        a.command(COMMIT);
        let saved = a.browse.current().ok_or("Taslak kaydedilmedi.")?;
        check(
            saved != source
                && a.history.get(saved).is_some_and(
                    |e| matches!(&*e.content, Content::Text { plain, .. } if plain == TEXT),
                ),
            "Kartı silinen metni yeni karta kaydet",
        )?;
        a.history.take(saved).ok_or("Deneme kartı silinemedi.")?;
        a.modified();
    }
    Ok(())
}

/// A pause stops automatic capture, not text the user saves on purpose.
fn check_paused_save(a: &mut App) -> Result<(), String> {
    a.set_pause(true, None);
    a.command(NEW);
    a.command(COMMIT);
    check(
        matches!(a.page(), Some(Page::Editor(e)) if e.message() == "Boş içerik kaydedilemez."),
        "Kaydedilemeyen metnin nedeni",
    )?;
    write_draft(a)?;
    a.command(COMMIT);
    let saved = a.browse.current().ok_or("Metin kaydedilmedi.")?;
    check(
        matches!(a.page(), Some(Page::Shelf(_)))
            && a.history.settings.paused
            && a.history
                .get(saved)
                .is_some_and(|e| e.source == "Clipboard Studio"),
        "Duraklatma sırasında metin kaydet",
    )?;
    a.history.take(saved).ok_or("Deneme kartı silinemedi.")?;
    a.modified();
    // A hidden panel opens to explain why recording cannot start.
    a.command(CLOSE);
    a.command(RECORD_QUEUE);
    check(
        a.visible() && !a.recording && a.message.is_some(),
        "Duraklatılmışken sıraya kaydı açıkla",
    )?;
    a.set_pause(false, None);
    Ok(())
}

fn check_locked_board(a: &mut App) -> Result<(), String> {
    a.command(NEW);
    write_draft(a)?;
    a.browse.unlocked = Some("Özel".into());
    a.command(SETTINGS);
    check(
        editing(a, None) && a.draft.is_none(),
        "Saklanamayan metni ekranda tut",
    )?;
    a.suspend_panel();
    check(a.draft.is_none(), "Kilitli panoda taslak saklama")?;
    a.command(OPEN);

    // A card can also be locked behind its editor or while its text is kept.
    let id = a
        .browse
        .ids
        .iter()
        .copied()
        .find(|id| {
            a.history
                .get(*id)
                .is_some_and(|e| matches!(&*e.content, Content::Text { rich: None, .. }))
        })
        .ok_or("Düz metin kartı yok.")?;
    for locked_first in [true, false] {
        a.browse.select(
            a.browse
                .ids
                .iter()
                .position(|item| *item == id)
                .unwrap_or(0),
        );
        a.command(EDIT);
        write_draft(a)?;
        if !locked_first {
            a.suspend_panel();
            check(a.draft.is_some(), "Taslağı kilitten önce sakla")?;
        }
        with_locked_card(a, id, |a| {
            a.suspend_panel();
            check(
                a.draft.is_none() == locked_first,
                "Kilitlenen kartın metnini saklama",
            )?;
            a.command(OPEN);
            check(
                a.draft.is_none() && matches!(a.page(), Some(Page::Shelf(_))),
                "Kilitlenen kartın taslağını göstermeme",
            )
        })?;
        a.refresh(true);
    }
    a.message = None;
    a.render();
    Ok(())
}
