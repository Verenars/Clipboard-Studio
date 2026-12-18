use super::*;

#[test]
fn import_preserves_local_cards_settings_and_honors_unused_capacity() -> TestResult {
    let mut dst = History::new();
    dst.settings.limit = 2;
    dst.settings.retention_days = 1;
    let original = insert(&mut dst, "ortak")?;
    dst.rename(original, "bu Mac");
    let settings = dst.settings.clone();
    let mut src = History::new();
    insert(&mut src, "sınır dışı")?;
    let id = insert(&mut src, "yedek")?;
    src.rename(id, "başlık");
    src.assign_board(id, "Ev");
    src.entries[0].timestamp = 10;
    let duplicate = insert(&mut src, "ortak")?;
    src.rename(duplicate, "yedekteki ad");
    assert_eq!(dst.merge_import(&src), 1);
    assert!(dst.settings == settings);
    assert_eq!(dst.items().len(), 2);
    assert_eq!(dst.get(original).ok_or("original")?.label, "bu Mac");
    let imported = &dst.items()[1];
    assert_ne!(imported.id, id);
    assert_eq!(imported.timestamp, 10);
    assert_eq!(imported.board, "Ev");
    assert_eq!(imported.label, "başlık");
    assert!(imported.pinned);
    assert_eq!(dst.merge_import(&src), 0);
    Ok(())
}

#[test]
fn import_skips_locks_expiry_and_filtered_payloads() -> TestResult {
    let mut dst = History::new();
    dst.settings.excluded = vec!["Tarayıcı".into()];
    dst.settings.capture_images = false;
    let hidden = insert(&mut dst, "kapalı")?;
    dst.assign_board(hidden, "Kişisel");
    dst.set_locked("Kişisel", true);
    let mut src = History::new();
    src.settings.skip_secrets = false;
    insert(&mut src, "eski")?;
    src.entries[0].timestamp = 1;
    src.push(plain("atlanmalı"), "Tarayıcı".into())
        .ok_or("excluded")?;
    src.push(
        Content::Image {
            data: vec![1],
            png: true,
        },
        "Resim".into(),
    )
    .ok_or("image")?;
    src.push(
        Content::Text {
            plain: "kapalı".into(),
            rich: Some(Rich::Rtf(vec![1])),
        },
        "Editör".into(),
    )
    .ok_or("hidden")?;
    let private = insert(&mut src, "gizli pano")?;
    src.assign_board(private, "kisisel");
    insert(&mut src, "-----BEGIN PRIVATE KEY-----")?;
    insert(&mut src, "geçerli")?;
    src.set_locked("kisisel", true);
    assert_eq!(dst.merge_import(&src), 0);
    src.set_locked("kisisel", false);
    dst.settings.paused = true;
    assert_eq!(dst.merge_import(&src), 0);
    dst.settings.paused = false;
    assert_eq!(dst.merge_import(&src), 1);
    assert_eq!(dst.items().len(), 2);
    assert_eq!(dst.search("geçerli", Filter::All).len(), 1);
    assert_eq!(dst.merge_import(&src), 0);
    Ok(())
}
