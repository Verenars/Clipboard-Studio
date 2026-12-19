use super::*;

#[test]
fn bulk_undo_matches_sequential_positions_for_arbitrary_selection_order() -> TestResult {
    let mut initial = History::new();
    let mut ids = Vec::new();
    for index in 0..37 {
        ids.push(insert(&mut initial, &format!("Kart {index}"))?);
    }
    assert!(initial.assign_board(ids[10], "Özel"));
    assert!(initial.set_locked("Özel", true));
    assert!(initial.assign_board(ids[15], "Proje"));
    for stride in [1, 2, 7, 13, 36] {
        for len in [5, 17, 36, 37] {
            let mut selection: Vec<_> = (0..len).map(|n| ids[n * stride % 37]).collect();
            selection.extend([ids[0], ids[10], u64::MAX]);
            let mut reference = initial.clone();
            let mut batch = initial.clone();
            let one: Vec<_> = selection
                .iter()
                .filter_map(|&id| reference.take(id))
                .collect();
            let many = batch.take_many(&selection);
            assert_eq!(one.len(), many.len());
            assert_eq!(
                batch.search("", Filter::All),
                reference.search("", Filter::All)
            );
            let latest = insert(&mut batch, "Arada gelen")?;
            let restored = batch.restore_many(many);
            let mut expected = Vec::new();
            for token in one.into_iter().rev() {
                assert!(reference.restore(token));
            }
            expected.push(latest);
            expected.extend(reference.search("", Filter::All));
            assert_eq!(batch.search("", Filter::All), expected);
            let mut order = selection[..len].to_vec();
            order.retain(|&id| id != ids[10]);
            assert_eq!(
                restored,
                order
                    .into_iter()
                    .rev()
                    .map(|id| (id, id))
                    .collect::<Vec<_>>()
            );
            assert_eq!(batch.search("pano:proje", Filter::Pinned), [ids[15]]);
            assert!(batch.is_locked(ids[10]));
        }
    }
    Ok(())
}

#[test]
fn bulk_undo_maps_recopies_and_respects_capacity_and_expiry() -> TestResult {
    let mut h = History::new();
    let mut ids = Vec::new();
    for n in 0..7 {
        ids.push(insert(&mut h, &format!("Kart {n}"))?);
    }
    assert!(h.assign_board(ids[2], "İş"));
    h.entries[0].timestamp = 1;
    let removed = h.take_many(&ids);
    let recopy = insert(&mut h, "Kart 2")?;
    let locked = insert(&mut h, "Kart 5")?;
    assert!(h.assign_board(locked, "Gizli"));
    assert!(h.set_locked("Gizli", true));
    h.settings.limit = 4;
    assert_eq!(
        h.restore_many(removed),
        [(ids[4], ids[4]), (ids[3], ids[3]), (ids[2], recopy)]
    );
    assert_eq!(h.search("", Filter::All), [recopy, ids[4], ids[3]]);
    assert_eq!(h.search("pano:is", Filter::Pinned), [recopy]);
    assert!(h.is_locked(locked));
    assert_eq!(h.items().len(), 4);
    Ok(())
}

#[test]
fn bulk_undo_reuses_current_board_spelling_without_losing_labels_or_rich_text() -> TestResult {
    let mut h = History::new();
    let original = insert(&mut h, "Düz")?;
    assert!(h.assign_board(original, "İş"));
    assert!(h.rename(original, "Geçmiş"));
    h.entries[0].board = "  İş  ".into();
    let mut ids = vec![original];
    for n in 0..5 {
        ids.push(insert(&mut h, &format!("Kart {n}"))?);
    }
    let removed = h.take_many(&ids);
    let current = insert(&mut h, "Güncel")?;
    assert!(h.assign_board(current, "IS"));
    assert_eq!(h.restore_many(removed).len(), ids.len());
    assert_eq!(h.get(original).ok_or("old board")?.board, "IS");
    assert_eq!(h.search("ad:geçmiş pano:iş", Filter::Pinned), [original]);

    let removed = h.take_many(&ids);
    let rich = h
        .push(
            Content::Text {
                plain: "Düz".into(),
                rich: Some(Rich::Html(b"<b>text</b>".to_vec())),
            },
            "Safari".into(),
        )
        .ok_or("rich")?;
    assert_eq!(h.restore_many(removed).len(), ids.len());
    assert_eq!(h.search("Düz", Filter::All), [rich, original]);
    assert_eq!(h.search("tür:biçimli", Filter::All), [rich]);
    assert_eq!(h.search("ad:geçmiş pano:iş", Filter::Pinned), [original]);
    Ok(())
}

#[test]
fn bulk_undo_compares_full_text_on_matching_payload_samples() -> TestResult {
    let mut h = History::new();
    let mut ids = Vec::new();
    for n in 0..7 {
        // The byte that differs falls between the head and middle samples.
        ids.push(insert(
            &mut h,
            &format!("{}{n}{}", "a".repeat(80), "b".repeat(320)),
        )?);
    }
    let removed = h.take_many(&ids);
    assert_eq!(h.restore_many(removed).len(), ids.len());
    ids.reverse();
    assert_eq!(h.search("", Filter::All), ids);
    Ok(())
}

#[test]
fn board_names_pin_reuse_and_unassign() -> TestResult {
    let archive = TempArchive::create()?;
    let mut h = History::new();
    h.settings.persistent = true;
    h.settings.direct = true;
    h.settings.compact = true;
    let a = insert(&mut h, "A")?;
    let b = insert(&mut h, "B")?;
    let c = insert(&mut h, "C")?;
    assert!(h.assign_board(a, "  İş  "));
    assert!(h.assign_board(b, "is"));
    assert!(h.assign_board(c, "Aile"));
    assert!(!h.assign_board(c, "aile"));
    assert!(!h.assign_board(0, "başka"));
    assert_eq!(h.boards(), ["Aile", "İş"]);
    assert_eq!(h.search("", Filter::Pinned), [c, b, a]);
    h.save(&archive.index())?;
    let mut loaded = History::load(&archive.index())?;
    assert!(loaded.settings.direct && loaded.settings.compact);
    assert_eq!(loaded.boards(), ["Aile", "İş"]);
    assert!(loaded.assign_board(b, ""));
    assert!(
        loaded
            .get(b)
            .is_some_and(|entry| entry.pinned && entry.board.is_empty())
    );
    assert!(loaded.toggle_pin(a));
    assert!(
        loaded
            .get(a)
            .is_some_and(|entry| !entry.pinned && entry.board.is_empty())
    );
    assert_eq!(loaded.boards(), ["Aile"]);
    assert!(loaded.assign_board(c, &"🚀".repeat(80)));
    assert_eq!(loaded.boards(), ["🚀".repeat(32)]);
    Ok(())
}

#[test]
fn undo_restores_position_metadata_and_archived_payload() -> TestResult {
    let archive = TempArchive::create()?;
    let mut h = History::new();
    h.settings.persistent = true;
    let older = insert(&mut h, "alt")?;
    let id = insert(&mut h, "geri dön")?;
    let newer = insert(&mut h, "üst")?;
    assert!(h.assign_board(id, "Notlar"));
    assert_eq!(h.search("geri editor", Filter::Pinned), [id]);
    h.save(&archive.index())?;
    let removed = h.take(id).ok_or("missing item")?;
    assert!(h.take(id).is_none());
    assert!(h.boards().is_empty());
    h.save(&archive.index())?;
    assert!(History::load(&archive.index())?.get(id).is_none());
    let newest = insert(&mut h, "daha yeni")?;
    assert!(h.restore(removed));
    assert_eq!(h.search("", Filter::All), [newest, newer, id, older]);
    assert_eq!(h.search("geri editor", Filter::Pinned), [id]);
    h.save(&archive.index())?;
    let loaded = History::load(&archive.index())?;
    assert_eq!(loaded.boards(), ["Notlar"]);
    assert!(loaded.get(id).is_some_and(|e| e.pinned));
    Ok(())
}

#[test]
fn undo_merges_recopies_and_never_evicts_another_clip() -> TestResult {
    let mut h = History::new();
    h.settings.limit = 1;
    let id = insert(&mut h, "ışık")?;
    h.assign_board(id, "İş");
    let removed = h.take(id).ok_or("missing item")?;
    let fresh = h.push(plain("ışık"), "Notlar".into()).ok_or("recopy")?;
    assert!(h.restore(removed));
    assert_eq!(h.search("isik notlar", Filter::Pinned), [fresh]);
    assert!(h.search("editor", Filter::All).is_empty());
    assert_eq!(h.boards(), ["İş"]);
    let removed = h.take(fresh).ok_or("missing item")?;
    let other = insert(&mut h, "kalan")?;
    assert!(!h.restore(removed));
    assert_eq!(h.search("", Filter::All), [other]);
    Ok(())
}

#[test]
fn undo_respects_expiration_for_unpinned_entries() -> TestResult {
    let mut h = History::new();
    let id = insert(&mut h, "geçmiş")?;
    h.entries[0].timestamp = 1;
    let removed = h.take(id).ok_or("missing item")?;
    assert!(!h.restore(removed));
    assert!(h.items().is_empty());
    Ok(())
}

#[test]
fn edit_preserves_metadata_while_refreshing_view_and_archive_identity() -> TestResult {
    let archive = TempArchive::create()?;
    let mut h = History::new();
    h.settings.persistent = true;
    let old = insert(&mut h, "eski içerik")?;
    let newest = insert(&mut h, "diğer")?;
    h.assign_board(old, "İş");
    assert!(h.rename(old, "  İlk ad  "));
    assert_eq!(h.search("ilk eski", Filter::Text), [old]);
    h.save(&archive.index())?;
    let before = h.clone();
    assert!(h.rename(old, "Yeni\n başlık"));
    assert!(!h.rename(old, "Yeni başlık"));
    assert!(h.search("ilk", Filter::All).is_empty());
    assert_eq!(h.search("yeni baslik", Filter::Pinned), [old]);
    let fresh = h
        .replace(old, plain("fn topla() {}"))
        .ok_or("edit failed")?;
    assert_ne!(fresh, old);
    assert!(h.get(old).is_none());
    assert_eq!(h.search("", Filter::All), [newest, fresh]);
    assert!(h.search("eski", Filter::All).is_empty());
    assert_eq!(h.search("topla başlık editor", Filter::Code), [fresh]);
    assert_eq!(before.search("ilk eski", Filter::Text), [old]);
    h.save(&archive.index())?;
    let saved = History::load(&archive.index())?;
    assert!(!archive.records().join(format!("{old:016x}.clip")).exists());
    let entry = saved.get(fresh).ok_or("missing saved edit")?;
    assert_eq!(entry.label, "Yeni başlık");
    assert_eq!(entry.board, "İş");
    assert!(entry.pinned);
    assert!(*entry.content == plain("fn topla() {}"));
    Ok(())
}

#[test]
fn invalid_edits_do_not_drop_data_and_label_limits_are_unicode_safe() -> TestResult {
    let mut h = History::new();
    let id = insert(&mut h, "ilk")?;
    let other = insert(&mut h, "diğer")?;
    assert!(h.rename(id, &"🎨".repeat(128)));
    assert_eq!(h.get(id).ok_or("entry")?.label, "🎨".repeat(120));
    assert_eq!(h.replace(0, plain("bilinmeyen")), None);
    assert_eq!(h.replace(id, plain("diğer")), None);
    assert_eq!(h.replace(id, plain(" ")), None);
    assert_eq!(h.replace(id, plain("-----BEGIN PRIVATE KEY-----")), None);
    assert_eq!(
        h.replace(
            id,
            Content::Image {
                data: vec![1; MAX_CLIP_BYTES + 1],
                png: true
            }
        ),
        None
    );
    assert_eq!(h.search("", Filter::All), [other, id]);
    assert!(h.rename(id, ""));
    assert!(h.search("🎨", Filter::All).is_empty());
    Ok(())
}
