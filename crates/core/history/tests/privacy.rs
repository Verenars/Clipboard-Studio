use super::*;

#[test]
fn sensitive_and_excluded_copies_leave_no_history() -> TestResult {
    let mut h = History::new();
    h.settings.paused = true;
    assert!(insert(&mut h, "durdu").is_err());
    h.settings.paused = false;
    h.settings.excluded.push(" EDİTÖR ".into());
    assert!(h.push(plain("gizli"), "editor".into()).is_none());
    h.settings.excluded.clear();
    h.settings.capture_images = false;
    assert!(
        h.push(
            Content::Image {
                data: vec![1],
                png: false
            },
            "Foto".into()
        )
        .is_none()
    );
    let marker = "-----BEGIN PRIVATE KEY-----";
    assert!(insert(&mut h, marker).is_err());
    assert!(insert(&mut h, "API_KEY=\"sk-placeholder-for-unit-tests\"").is_err());
    assert!(h.items().is_empty());
    h.settings.skip_secrets = false;
    insert(&mut h, marker)?;
    Ok(())
}

#[test]
fn locked_cards_are_scoped_hidden_and_protected_from_recopy_or_clearing() -> TestResult {
    let mut h = History::new();
    let id = h
        .push(
            Content::Text {
                plain: "Özel metin".into(),
                rich: Some(Rich::Html(b"<i>html</i>".to_vec())),
            },
            "Notlar".into(),
        )
        .ok_or("entry")?;
    let other = insert(&mut h, "herkese açık")?;
    h.assign_board(id, "Özel");
    h.rename(id, "Başlık");
    assert!(!h.set_locked("", true));
    assert!(!h.set_locked("olmayan", true));
    assert!(h.set_locked("ozel", true));
    assert!(!h.set_locked("Özel", true));
    assert!(h.is_locked(id));
    assert!(!h.visible(id, None));
    assert!(!h.visible(id, Some("Başka")));
    assert!(h.visible(id, Some("Özel")));
    assert!(h.visible(other, None));
    assert!(!h.visible(0, None));
    assert_eq!(h.search("", Filter::All), [other]);
    for query in ["pano:Özel", "Başlık", "app:Notlar", "özel metin"] {
        assert!(h.search(query, Filter::All).is_empty());
    }
    assert!(h.search("", Filter::Pinned).is_empty());
    assert!(insert(&mut h, "Özel metin").is_err());
    assert!(h.replace(other, plain("Özel metin")).is_none());
    assert!(!h.toggle_pin(id));
    assert!(!h.assign_board(id, ""));
    assert!(h.take(id).is_none());
    assert!(h.clear_unpinned());
    assert!(h.get(id).is_some());
    insert(&mut h, "yeni")?;
    assert!(h.clear_all());
    assert!(!h.clear_all());
    assert!(h.get(id).is_some_and(|e| e.source == "Notlar"));
    assert!(h.set_locked("Özel", false));
    assert_eq!(h.search("Başlık", Filter::All), [id]);
    assert!(h.clear_all());
    assert!(h.settings.locked.is_empty());
    Ok(())
}

#[test]
fn board_locks_survive_disk_storage_but_ram_only_does_not_write_names() -> TestResult {
    let archive = TempArchive::create()?;
    let path = archive.index();
    let mut h = History::new();
    h.settings.persistent = true;
    let id = insert(&mut h, "private")?;
    h.assign_board(id, "PrivateBoard");
    h.set_locked("PrivateBoard", true);
    h.save(&path)?;
    let mut loaded = History::load(&path)?;
    assert!(loaded.is_locked(id));
    assert!(loaded.search("", Filter::All).is_empty());
    loaded.settings.persistent = false;
    loaded.save(&path)?;
    assert!(History::load(&path)?.settings.locked.is_empty());
    assert!(
        !fs::read(&path)?
            .windows(b"PrivateBoard".len())
            .any(|w| w == b"PrivateBoard")
    );
    Ok(())
}

#[test]
fn many_boards_and_negative_filters_never_expose_locked_payloads() -> TestResult {
    let mut h = History::new();
    for n in 0..12 {
        let label = format!("Gizli {n}");
        let id = insert(&mut h, &format!("gizli metin {n}"))?;
        assert!(h.assign_board(id, &label));
        assert!(h.set_locked(&label, true));
    }
    let public = insert(&mut h, "görünür")?;
    assert_eq!(h.search("-gizli", Filter::All), [public]);
    assert_eq!(h.search("-gizli", Filter::Pinned), []);
    assert_eq!(h.search("tür:metin", Filter::All), [public]);
    assert!(
        h.items()
            .iter()
            .skip(1)
            .all(|e| e.index.body.get().is_none())
    );
    assert_eq!(h.search_board("metin", Filter::All, "Gizli 9").len(), 1);
    assert!(h.search_board("metin", Filter::All, "Gizli").is_empty());
    Ok(())
}
