//! End-to-end check of real AppKit views on a private pasteboard. Run with
//! --check-ui. The public board, direct paste and saved state are never used.
use super::*;

mod draft;
mod image;
mod keyboard;
mod preview;

pub fn check_ui() -> Result<(), String> {
    check(
        access(|a| a.native.status_ready()),
        "Açılıştaki menü simgesi",
    )?;
    let menu = with(|a| {
        let Some(Page::Shelf(s)) = a.page() else {
            return None;
        };
        s.filters.menu()
    })
    .ok_or("Menü yok")?;
    update_filters(&menu);
    menu.update();
    check(menu.numberOfItems() > 15, "Filtre menüsü")?;
    // Let AppKit dispatch its selector outside the controller borrow, exactly
    // as it does during a tracking loop. Use only the isolated demo fixtures.
    for (item, count) in [
        (ns_string!("Safari"), 1),
        (ns_string!("Bugün"), 1),
        (ns_string!("Aramayı temizle"), 7),
    ] {
        let index = menu.indexOfItemWithTitle(item);
        check(index >= 0, "Menü komutu bulunamadı")?;
        menu.performActionForItemAtIndex(index);
        check(with(|a| a.browse.ids.len()) == count, "AppKit menü eylemi")?;
    }
    check_click()?;
    keyboard::check_shortcuts()?;
    let outcome = with(|a| Some(run(a))).ok_or("Denetleyici yok")?;
    with(App::hide);
    outcome
}

fn check(condition: bool, operation: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(format!("Arayüz testi başarısız oldu. {operation}"))
    }
}

/// Send local events only to the demo controller. No synthetic event ever
/// leaves this process and no call touches the general pasteboard.
fn check_click() -> Result<(), String> {
    use objc2_foundation::NSPoint;
    let (number, board, mtm) = with(|a| {
        Some((
            a.panel.as_ref()?.number(),
            a.board.private_board()?.retain(),
            a.mtm,
        ))
    })
    .ok_or("Özel test panosu bulunamadı")?;
    let event = |kind, x, flags| {
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,NSPoint::new(x,113.),flags,1.,number,None,1,1,1.)
            .ok_or("Tıklama olayı oluşturulamadı")
    };
    let initial = board.changeCount();
    let down = event(NSEventType::LeftMouseDown, 80., Flags::empty())?;
    let up = event(NSEventType::LeftMouseUp, 80., Flags::empty())?;
    let off = event(NSEventType::LeftMouseUp, 550., Flags::empty())?;
    check(
        mouse(&down) && mouse(&off) && initial == board.changeCount(),
        "Kart dışına bırakma",
    )?;
    let shift = event(NSEventType::LeftMouseDown, 80., Flags::Shift)?;
    check(
        mouse(&shift) && mouse(&up) && initial == board.changeCount(),
        "Çoklu seçim yapıştırmamalı",
    )?;
    check(
        mouse(&down) && initial == board.changeCount(),
        "Basarken yapıştırmamalı",
    )?;
    check(
        mouse(&up) && initial != board.changeCount(),
        "Bırakırken tek tık",
    )?;
    let done = board.changeCount();
    check(
        !mouse(&up) && done == board.changeCount(),
        "Çift gönderim engeli",
    )?;
    let target = NSTextView::new(mtm);
    check(
        target.readSelectionFromPasteboard(&board)
            && with(|a| {
                a.history.items().first().is_some_and(|e|matches!(&*e.content,Content::Text{plain,..} if *plain==target.string().to_string()))
            }),
        "Özel panodan AppKit metin alanına yapıştırma",
    )?;
    with(|a| {
        a.message = None;
        a.command(FOCUS);
        a.render();
    });
    println!("Tek tık ve AppKit metin alanı doğrulandı. Sistem panosu kullanılmadı.");
    Ok(())
}

fn run(a: &mut App) -> Result<(), String> {
    check(a.storage.is_none() && a.visible(), "Deneme paneli")?;
    check(a.browse.ids.len() == 7, "Yedi deneme kartı")?;
    check(
        a.panel.as_ref().and_then(Panel::editor).is_none(),
        "Açılışta klavye odağı",
    )?;
    // Compare pictures of the same appearance whatever the system uses now,
    // and enter the dark one by a switch, as an open application does.
    let application = NSApplication::sharedApplication(a.mtm);
    // SAFETY: Both constants are immutable and always available.
    let (light, dark) = unsafe {
        (
            objc2_app_kit::NSAppearanceNameAqua,
            objc2_app_kit::NSAppearanceNameDarkAqua,
        )
    };
    let appearance =
        |name| objc2_app_kit::NSAppearance::appearanceNamed(name).ok_or("Görünüm bulunamadı");
    let (light, dark) = (appearance(light)?, appearance(dark)?);
    application.setAppearance(Some(&light));
    a.show_shelf();
    let output = std::path::Path::new("target/ui");
    std::fs::create_dir_all(output).map_err(|e| e.to_string())?;
    let snapshot = |app: &App, name: &str| -> Result<(), String> {
        let panel = app.panel.as_ref().ok_or("Panel yok")?;
        let unnamed = panel.unnamed_controls();
        check(
            unnamed == 0,
            &format!("VoiceOver adı ({name}, {unnamed} düğme)"),
        )?;
        let bytes = panel.demo_png()?;
        std::fs::write(output.join(format!("{name}.png")), bytes).map_err(|e| e.to_string())
    };
    snapshot(a, "shelf")?;
    a.insert_filter("tür:biçimli");
    check(a.browse.ids.len() == 1, "Biçimli metin süzgeci")?;
    let rich = a.browse.current().ok_or("Biçimli test kartı yok")?;
    a.command(EDIT);
    a.command(COMMIT);
    check(
        a.history
            .get(rich)
            .is_some_and(|e| matches!(&*e.content, Content::Text { rich: Some(_), .. })),
        "Değişmeyen metinde HTML koruma",
    )?;
    a.command(CLEAR_SEARCH);
    application.setAppearance(Some(&dark));
    a.show_shelf();
    snapshot(a, "dark")?;
    application.setAppearance(Some(&light));
    a.show_shelf();
    a.insert_filter("app:\"Safari\"");
    check(a.browse.ids.len() == 1, "Kaynak filtresi")?;
    a.insert_filter("app:\"Notlar\"");
    check(
        a.browse.ids.len() == 1 && !a.browse.query.contains("Safari"),
        "Filtre değiştirme",
    )?;
    a.insert_filter("");
    check(a.browse.ids.len() == 7, "Aramayı temizleme")?;
    a.command(NEXT);
    check(a.browse.selected == 1, "Sonraki kart")?;
    a.command(PREVIEW);
    check(matches!(a.page(), Some(Page::Preview)), "Önizleme")?;
    snapshot(a, "preview")?;
    a.command(ESCAPE);
    a.command(TAB + 1);
    check(a.browse.ids.len() == 1, "Sabitler")?;
    a.command(TAB);
    a.command(EXTEND_NEXT);
    check(a.browse.selection().len() == 2, "Çoklu seçim")?;
    let original = a.browse.selection();
    a.command(MERGE);
    check(
        matches!(a.page(),Some(Page::Editor(e)) if e.text.string().to_string().contains("https://doc.rust-lang.org/book/")),
        "Birleşik taslak",
    )?;
    a.command(ESCAPE);
    check(
        a.browse.selection() == original && a.history.items().len() == 7,
        "Taslağı iptal ederken asılları koruma",
    )?;
    a.command(ENQUEUE);
    a.command(STACK);
    check(a.browse.ids.len() == 2, "Sıra")?;
    a.command(STACK_RIGHT);
    check(a.browse.selected == 1, "Sıra düzenleme")?;
    a.command(USE);
    check(a.browse.stack.len() == 1, "Sıradan kopyalama")?;
    a.command(STACK);
    a.command(NEW);
    if let Some(Page::Editor(e)) = a.page() {
        e.text.setString(ns_string!("🍀 izmir kalan"));
        e.text
            .setSelectedRange(objc2_foundation::NSRange::new(3, 5));
        e.transform(UPPER);
        check(
            e.text.string().to_string() == "🍀 İZMİR kalan",
            "Seçili metin ve UTF-16 aralığı",
        )?;
        if let Some(manager) = e.text.undoManager() {
            check(manager.canUndo(), "Dönüşüm geçmişi")?;
            manager.undo();
            check(
                e.text.string().to_string() == "🍀 izmir kalan",
                "Dönüşümü geri al",
            )?;
            manager.redo();
            check(
                e.text.string().to_string() == "🍀 İZMİR kalan",
                "Dönüşümü yinele",
            )?;
        } else {
            return Err("Metin düzenleyicide geri alma desteği yok".into());
        }
        e.text.setString(ns_string!("Birinci\nİkinci\nBirinci"));
        e.text
            .setSelectedRange(objc2_foundation::NSRange::new(0, 0));
        e.transform(UNIQUE_LINES);
        check(
            e.text.string().to_string() == "Birinci\nİkinci",
            "Tekrarlanan satırları temizle",
        )?;
        snapshot(a, "editor")?;
    }
    if let Some(Page::Editor(e)) = a.page() {
        e.text.setString(ns_string!("  örnek metin  "));
    } else {
        return Err("Düzenleyici yok".into());
    }
    a.command(TRIM);
    a.command(UPPER);
    a.command(COMMIT);
    check(
        a.history
            .search_with_calendar("ORNEK METIN", Filter::All, "", calendar::day)
            .len()
            == 1,
        "Metin oluşturma",
    )?;
    a.command(RENAME);
    if let Some(Page::Editor(e)) = a.page() {
        e.text.setString(ns_string!("İlk taslak"));
    }
    a.command(COMMIT);
    a.command(ASSIGN);
    if let Some(Page::Board(p)) = a.page() {
        p.name.setStringValue(ns_string!("Tasarım"));
    }
    a.command(SAVE_BOARD);
    check(
        a.history
            .search_with_calendar("pano:tasarim ad:taslak", Filter::All, "", calendar::day)
            .len()
            == 1,
        "Ad ve pano araması",
    )?;
    a.open_board("Tasarım".to_owned());
    a.apply_lock("Tasarım", true);
    check(
        a.history
            .search_with_calendar("ad:taslak", Filter::All, "", calendar::day)
            .is_empty(),
        "Kilitli kartın gizlenmesi",
    )?;
    a.command(TAB);
    let count = a.history.items().len();
    a.command(DELETE);
    check(a.history.items().len() + 1 == count, "Silme")?;
    a.command(UNDO);
    check(a.history.items().len() == count, "Geri alma")?;
    let before = a.browse.ids.clone();
    a.remove_cards(before.iter().rev().take(3).copied().collect());
    a.modified();
    check(a.browse.ids.len() + 3 == before.len(), "Çoklu silme")?;
    a.command(UNDO);
    check(a.browse.ids == before, "Seçimi sırayla geri alma")?;
    a.message = None;
    a.command(SETTINGS);
    check(
        matches!(a.page(), Some(Page::Settings(p)) if p.value(SHORTCUT)==Some(a.history.settings.shortcut)
        && p.value(LIMIT)==Some(a.history.settings.limit) && p.value(RETAIN)==Some(a.history.settings.retention_days as usize)),
        "Ayar menüleri",
    )?;
    snapshot(a, "settings")?;
    let exclusions = a.history.settings.excluded.clone();
    if let Some(Page::Settings(page)) = a.page() {
        page.excluded
            .setStringValue(ns_string!("Deneme A, Deneme B"));
    }
    a.command(COMPACT);
    check(
        matches!(a.page(), Some(Page::Settings(p)) if p.excluded.stringValue().to_string() == "Deneme A, Deneme B")
            && a.history.settings.excluded == exclusions,
        "Başka ayar değişince hariç tutma listesini kaydetmeden koru",
    )?;
    a.command(SETTINGS);
    check(
        a.history.settings.compact && matches!(a.page(), Some(Page::Shelf(_))),
        "Kompakt görünüm",
    )?;
    snapshot(a, "compact")?;
    a.command(PAUSE);
    let text = |value: &str| Content::Text {
        plain: value.into(),
        rich: None,
    };
    check(a.board.demo_feed(&text("gizli deneme")), "Özel pano yazımı")?;
    a.tick();
    a.command(PAUSE);
    a.tick();
    check(
        a.history
            .search_with_calendar("gizli deneme", Filter::All, "", calendar::day)
            .is_empty(),
        "Duraklatma",
    )?;
    for tag in [PAUSE_FIVE, PAUSE_FIFTEEN, PAUSE_HOUR] {
        a.command(tag);
        check(
            a.history.settings.paused && a.resume_at.is_some(),
            "Zamanlı mola",
        )?;
        check(
            a.board.demo_feed(&text("mola sırasında")),
            "Molada dış kopya",
        )?;
        a.resume_at = Some(Instant::now());
        a.tick();
        check(
            !a.history.settings.paused
                && a.resume_at.is_none()
                && a.history
                    .search_with_calendar("mola sırasında", Filter::All, "", calendar::day)
                    .is_empty(),
            "Molayı güvenli sonlandırma",
        )?;
    }
    check(a.board.demo_feed(&text("canlı deneme")), "Dış kopya")?;
    a.tick();
    check(
        a.history
            .search_with_calendar("canli deneme", Filter::All, "", calendar::day)
            .len()
            == 1,
        "Kayıt",
    )?;
    a.command(STACK_CLEAR);
    a.command(RECORD_QUEUE);
    for sample in ["sıralı 1", "sıralı 2", "sıralı 3"] {
        check(a.board.demo_feed(&text(sample)), "Yeni sıraya yazma")?;
        a.tick();
    }
    check(
        a.browse.stack.len() == 3 && a.recording,
        "Sıraya otomatik kayıt",
    )?;
    a.command(STACK_NEXT);
    check(
        a.browse.stack.len() == 2 && !a.recording,
        "Sırayı kullanırken kaydı kesme",
    )?;
    a.command(STACK);
    a.command(TAB + 6);
    a.command(FIRST);
    a.command(PREVIEW);
    check(
        matches!(a.page(), Some(Page::Preview))
            && a.browse
                .current()
                .and_then(|id| a.history.get(id))
                .is_some_and(|e| e.kind() == Filter::Files),
        "Dosya önizlemesi",
    )?;
    check(
        a.panel.as_ref().is_some_and(Panel::has_file_preview),
        "Yerel Quick Look görünümü",
    )?;
    // Let the system Quick Look service complete its asynchronous hand-off
    // before tearing down this demo window.
    objc2_foundation::NSRunLoop::currentRunLoop()
        .runUntilDate(&objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(0.7));
    snapshot(a, "file")?;
    a.command(ESCAPE);
    a.command(TAB);
    let start = Instant::now();
    for _ in 0..100 {
        a.command(NEXT);
        a.command(PREVIOUS);
    }
    println!(
        "AppKit OK. 200 seçim güncellemesi {:.1} ms (çizim süresi hariç)",
        start.elapsed().as_secs_f64() * 1000.
    );
    a.command(FIRST);
    for tag in [LAST, PREVIOUS, PAGE_UP, NEXT, FIRST] {
        a.command(tag);
        check(
            matches!(a.page(),Some(Page::Shelf(s)) if s.displays(&a.browse)),
            "Kaydırma sonrası görünür kartlar ve seçim",
        )?;
    }
    check(a.board.demo_feed(&text("#3AF")), "Renk kopyalama")?;
    a.tick();
    a.insert_filter("tür:renk");
    check(a.browse.ids.len() == 1, "Renk araması")?;
    a.command(PREVIEW);
    snapshot(a, "color")?;
    a.command(ESCAPE);
    let original_id = a.browse.current();
    let original_len = a.history.items().len();
    a.command(COLOR_RGB);
    check(
        matches!(a.page(),Some(Page::Editor(e)) if e.text.string().to_string()=="rgb(51, 170, 255)"),
        "RGB dönüşümü",
    )?;
    a.command(USE_DRAFT);
    let target = NSTextView::new(a.mtm);
    let board = a.board.private_board().ok_or("Özel pano yok")?;
    check(
        target.readSelectionFromPasteboard(board)
            && target.string().to_string() == "rgb(51, 170, 255)"
            && a.browse.current() == original_id
            && a.history.items().len() == original_len,
        "Aslına dokunmadan taslağı kullan",
    )?;
    a.command(COLOR_HEX);
    check(
        matches!(a.page(),Some(Page::Editor(e)) if e.text.string().to_string()=="#33AAFF"),
        "HEX dönüşümü",
    )?;
    a.command(ESCAPE);
    check_calendar_refresh(a)?;
    check_source_exclusion(a)?;
    check_full_history(a)?;
    check_unlock(a)?;
    image::check_selection(a)?;
    draft::check_resume(a)?;
    preview::check_reuse(a)?;
    check_queue_undo(a)?;
    println!(
        "Klavye, seçim, taslak, ayarlar, takvim, önizleme, kuyruk, geri alma ve görsel işlemleri doğrulandı."
    );
    Ok(())
}

fn check_queue_undo(a: &mut App) -> Result<(), String> {
    a.command(STACK_CLEAR);
    a.command(TAB);
    let ids = a
        .browse
        .ids
        .first_chunk::<4>()
        .copied()
        .ok_or("Dört örnek kart gerekiyor.")?;
    a.browse.marked = ids[..3].to_vec();
    a.command(ENQUEUE);
    a.browse.choose(1, false, false);
    a.command(DELETE);
    check(
        a.browse.stack == [ids[0], ids[2]],
        "Silinen kartı sıradan çıkar",
    )?;
    a.browse.stack.push(ids[3]);
    a.command(UNDO);
    check(
        a.browse.stack == ids,
        "Sonradan eklenen kartı ve geri alınanın sırasını koru",
    )?;
    a.browse.choose(1, false, false);
    a.command(DELETE);
    a.command(STACK_CLEAR);
    a.command(UNDO);
    check(a.browse.stack.is_empty(), "Boşaltılmış sırayı geri getirme")
}

/// The context menu offers only sources that future copies can come from.
fn check_source_exclusion(a: &mut App) -> Result<(), String> {
    let excluded = a.history.settings.excluded.clone();
    let own = a
        .history
        .add(
            Content::Text {
                plain: "kendi kartı".into(),
                rich: None,
            },
            "Clipboard Studio".into(),
        )
        .map_err(|reason| reason.to_string())?;
    a.insert_filter("app:\"Clipboard Studio\"");
    a.command(IGNORE_SOURCE);
    check(
        a.browse.current() == Some(own)
            && a.ignorable_source().is_none()
            && a.history.settings.excluded == excluded,
        "Kendi kartlarını hariç tutmama",
    )?;
    a.insert_filter("app:\"Notlar\"");
    let cards = a.browse.ids.clone();
    check(
        a.ignorable_source() == Some("Notlar"),
        "Kaynağı hariç tutma komutu",
    )?;
    a.command(IGNORE_SOURCE);
    check(
        a.history.settings.excludes("notlar")
            && a.ignorable_source().is_none()
            && a.browse.ids == cards,
        "Kaynağı hariç tutup kartları koruma",
    )?;
    a.history.settings.excluded = excluded;
    a.history.take(own);
    a.command(CLEAR_SEARCH);
    Ok(())
}

/// Pinned cards are never evicted. Once they fill the history, the panel must
/// say that a copy was lost until there is room again.
fn check_full_history(a: &mut App) -> Result<(), String> {
    let copy = |a: &mut App, plain: &str| {
        let content = Content::Text {
            plain: plain.into(),
            rich: None,
        };
        check(a.board.demo_feed(&content), "Sınır kopyası")?;
        a.tick();
        Ok::<_, String>(a.history.items().iter().any(|e| *e.content == content))
    };
    // A notice from an earlier step would hide the lasting status.
    a.message = None;
    let before = a.history.clone();
    let pins = before.items().iter().filter(|e| e.pinned).count();
    check(pins > 0, "Sabit örnek kart")?;
    a.history.settings.limit = pins;
    let normal = a.status(false);
    check(
        !copy(a, "sığmayan kopya")?
            && a.status(false) != normal
            && a.settings_status() == a.status(false),
        "Kaydedilmeyen kopyayı bildirme",
    )?;
    a.history.settings.limit = pins + 1;
    check(
        copy(a, "sığan kopya")? && a.status(false) == normal,
        "Yer açılınca uyarıyı kaldırma",
    )?;
    a.history = before;
    a.refresh(true);
    Ok(())
}

const LOCKED: &str = "Kilitli";

/// Keep a card on a locked board for the duration of one test.
fn with_locked_card(
    a: &mut App,
    id: u64,
    test: impl FnOnce(&mut App) -> Result<(), String>,
) -> Result<(), String> {
    let pinned = a.history.get(id).is_some_and(|entry| entry.pinned);
    check(
        a.history.assign_board(id, LOCKED) && a.history.set_locked(LOCKED, true),
        "Panoyu kilitle",
    )?;
    let result = test(a);
    a.history.set_locked(LOCKED, false);
    a.history.assign_board(id, "");
    if !pinned {
        a.history.toggle_pin(id);
    }
    result
}

/// Replace the system's authentication with a decision that is already made.
fn check_unlock(a: &mut App) -> Result<(), String> {
    // The own process is never reported as the application in front.
    let own = i32::try_from(std::process::id()).map_err(|error| error.to_string())?;
    let id = a.browse.current().ok_or("Kilitlenecek kart yok.")?;
    with_locked_card(a, id, |a| {
        for (granted, pid, opens) in [
            (false, None, false),
            (true, Some(own), false),
            (true, None, true),
        ] {
            a.command(CLOSE);
            let (sender, result) = std::sync::mpsc::channel();
            sender.send(granted).map_err(|error| error.to_string())?;
            a.auth = Some(Authentication {
                result,
                board: LOCKED.into(),
                since: Instant::now(),
                pid,
            });
            a.poll_auth();
            check(
                a.visible() == opens
                    && a.auth.is_none()
                    && a.browse.unlocked.is_some() == opens
                    && a.browse.ids.contains(&id) == opens,
                "Kilitli panoyu yalnızca onaydan sonra aç",
            )?;
        }
        a.command(CLOSE);
        Ok(())
    })?;
    a.command(OPEN);
    Ok(())
}

/// Simulate a calendar change without keeping the test open until midnight.
fn check_calendar_refresh(a: &mut App) -> Result<(), String> {
    a.command(CLEAR_SEARCH);
    a.browse.query = "tarih:dün".into();
    a.browse.refresh(&a.history, true, |_, _| Some(0..u64::MAX));
    let expected = a
        .history
        .search_with_calendar(&a.browse.query, Filter::All, "", calendar::day);
    check(a.browse.ids != expected, "Takvim değişimi için örnek liste")?;
    a.last_housekeeping = Instant::now()
        .checked_sub(Duration::from_secs(61))
        .ok_or("Bakım saati oluşturulamadı.")?;
    a.tick();
    check(
        a.browse.ids == expected,
        "Açık panelde tarih filtresini güncelle",
    )?;
    a.command(CLEAR_SEARCH);
    Ok(())
}

/// Run a real main loop with a private board. In contrast to controller unit
/// tests this must succeed without ever invoking tick() directly.
pub fn check_capture() -> Result<(), String> {
    use objc2_foundation::{NSDate, NSRunLoop};

    check(
        with(|a| a.storage.is_none() && a.board.private_board().is_some()),
        "Özel pano",
    )?;
    with(|a| {
        a.hide();
        a.history = History::new();
        a.message = None;
        a.undo = None;
        a.set_pause(true, None);
    });
    let run = |seconds| {
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(seconds))
    };
    let feed = |value: String| {
        check(
            with(|a| {
                a.board.demo_feed(&Content::Text {
                    plain: value,
                    rich: None,
                })
            }),
            "Özel panoya yazma",
        )
    };
    feed("atlanan bir".into())?;
    run(0.32);
    check(
        with(|a| a.history.items().is_empty() && a.history.settings.paused),
        "Süresiz mola",
    )?;
    with(|a| a.set_pause(true, Some(Duration::from_millis(300))));
    feed("atlanan iki".into())?;
    run(0.16);
    check(with(|a| a.history.settings.paused), "Erken devam etme")?;
    run(0.55);
    check(
        with(|a| !a.history.settings.paused && a.history.items().is_empty()),
        "Otomatik devam ve özel kopyayı atlama",
    )?;
    let mut times = Vec::new();
    for i in 1..=12 {
        let value = format!("test kartı {i}");
        let start = Instant::now();
        feed(value.clone())?;
        let mut matched = false;
        while start.elapsed() < Duration::from_millis(700) {
            run(0.005);
            if with(|a| {
                a.history.items().len() == i
                    && a.history.items().first().is_some_and(
                        |e| matches!(&*e.content,Content::Text {plain,..} if *plain == value),
                    )
            }) {
                matched = true;
                break;
            }
        }
        check(matched, "Yeni kopyayı tam bir kez yakala")?;
        times.push(start.elapsed().as_millis());
        run(0.03 * f64::from((i % 7) as u8));
    }
    // A locked duplicate is rejected after allocating the lookup table.
    // Observe the timer's plan without rescheduling it via with().
    check(
        with(|a| {
            a.history.settings.retention_days = 0;
            a.history.items().first().map(|e| e.id).is_some_and(|id| {
                a.history.assign_board(id, "Kilitli")
                    && a.history.set_locked("Kilitli", true)
                    && !a.history.needs_maintenance()
            })
        }),
        "Kilitlemeden sonra bakım gerekmemeli",
    )?;
    feed("test kartı 12".into())?;
    check(
        access(|a| matches!(a.work, capture::Work::Poll)),
        "Bakım öncesi bekleme",
    )?;
    run(0.55);
    check(
        access(|a| {
            a.history.items().len() == 12
                && a.history.needs_maintenance()
                && matches!(a.work, capture::Work::PollAndAge)
        }),
        "Reddedilen kopyadan sonra geçici tablo bakımı",
    )?;
    let shelf = |len| {
        with(|a| {
            a.browse.ids.len() == len
                && matches!(a.page(), Some(Page::Shelf(s)) if s.displays(&a.browse))
        })
    };
    with(|a| {
        a.history = History::new();
        a.show_shelf();
    });
    check(shelf(0), "Boş panel")?;
    feed("ilk görünür kart".into())?;
    run(0.55);
    check(shelf(1), "Açık panele ilk kartın gelmesi")?;
    with(|a| a.insert_filter("içerik:bulunmayan"));
    check(shelf(0), "Boş sonuçta kartı gizleme")?;
    with(|a| a.command(CLEAR_SEARCH));
    check(shelf(1), "Temizlenen aramada kartı geri getirme")?;
    with(App::hide);
    println!(
        "Molalar, devam, kilitli kopya bakımı ve boş panelden ilk karta geçiş başarılı. Özel panoda 12/12 kart. Yakalama süreleri (ms) {times:?}"
    );
    Ok(())
}
