use super::*;

#[test]
fn dedup_updates_search_but_preserves_pin_and_shared_payload() -> TestResult {
    let mut h = History::new();
    let id = insert(&mut h, "İZMİR,  ığdır\nCafé")?;
    assert!(h.toggle_pin(id));
    let other = insert(&mut h, "Diğer")?;
    let before = h.clone();
    assert_eq!(
        h.search("editor igdir CAFE\u{301} izmir", Filter::Pinned),
        [id]
    );
    assert_eq!(
        h.push(plain("İZMİR,  ığdır\nCafé"), "Notlar".into()),
        Ok(id)
    );
    assert_eq!(h.search("", Filter::All), [id, other]);
    assert!(h.search("editor", Filter::Pinned).is_empty());
    assert_eq!(h.search("notlar", Filter::Pinned), [id]);
    assert!(Arc::ptr_eq(
        &before.items()[1].content,
        &h.items()[0].content
    ));
    assert!(*h.items()[0].content == plain("İZMİR,  ığdır\nCafé"));
    assert_eq!(before.search("editor", Filter::Pinned), [id]);
    Ok(())
}

#[test]
fn pinned_capacity_never_discards_pins() -> TestResult {
    let mut h = History::new();
    h.settings.limit = 2;
    let pin = insert(&mut h, "sabit")?;
    assert!(h.toggle_pin(pin));
    let old = insert(&mut h, "eski")?;
    let recent = insert(&mut h, "yeni")?;
    assert!(h.get(old).is_none());
    assert!(h.toggle_pin(recent));
    assert_eq!(h.push(plain("üçüncü"), String::new()), Err(Refusal::Full));
    assert_eq!(h.search("", Filter::All), [recent, pin]);
    assert!(h.toggle_pin(recent));
    assert!(h.clear_unpinned());
    assert!(!h.clear_unpinned());
    assert!(h.take(pin).is_some());
    assert!(h.take(pin).is_none());
    assert!(!h.toggle_pin(pin));
    Ok(())
}

#[test]
fn unpin_confirms_only_expiring_unlocked_cards_and_cancels_atomically() -> TestResult {
    let mut h = History::new();
    let oldest = insert(&mut h, "Eski")?;
    assert!(h.assign_board(oldest, "Proje"));
    h.entries[0].timestamp = 1;
    let protected = insert(&mut h, "Gizli")?;
    assert!(h.assign_board(protected, "Özel"));
    assert!(h.set_locked("Özel", true));
    h.entries[0].timestamp = 1;
    let fresh = insert(&mut h, "Güncel")?;
    // Exercise the bulk lookup with duplicates and one stale identifier.
    let ids = [oldest, fresh, protected, fresh, u64::MAX].repeat(4);

    // A mixed selection only pins. A rejected unpin must not alter any entry.
    assert!(h.toggle_pins(&ids, |_| false));
    assert!(h.items().iter().all(|entry| entry.pinned));
    let mut warning = None;
    assert!(!h.toggle_pins(&ids, |count| {
        warning = Some(count);
        false
    }));
    assert_eq!(warning, Some(1));
    assert!(h.items().iter().all(|entry| entry.pinned));
    assert_eq!(h.get(oldest).ok_or("old")?.board, "Proje");
    assert!(h.toggle_pins(&ids, |count| count == 1));
    assert!(h.get(oldest).is_none());
    assert!(!h.get(fresh).ok_or("fresh")?.pinned);
    assert!(h.is_locked(protected) && h.get(protected).ok_or("locked")?.pinned);
    Ok(())
}

#[test]
fn unpin_keeps_current_or_indefinite_items_but_warns_beyond_the_count_limit() -> TestResult {
    let mut h = History::new();
    let id = insert(&mut h, "Sabit")?;
    assert!(h.toggle_pin(id));
    assert!(h.toggle_pins(&[id], |_| false));
    assert!(!h.get(id).ok_or("fresh")?.pinned);
    h.settings.retention_days = 0;
    h.entries[0].timestamp = 1;
    assert!(h.toggle_pin(id));
    assert!(h.toggle_pins(&[id], |_| false));
    assert!(!h.get(id).ok_or("indefinite")?.pinned);
    assert!(h.toggle_pin(id));
    let recent = insert(&mut h, "Yeni")?;
    assert!(h.toggle_pin(recent));
    h.settings.limit = 1;
    assert!(!h.purge_expired());
    assert!(!h.toggle_pins(&[recent, id], |_| false));
    assert!(h.items().iter().all(|entry| entry.pinned));
    assert!(h.toggle_pins(&[recent, id], |count| count == 1));
    assert_eq!(h.search("", Filter::All), [recent]);
    Ok(())
}

#[test]
fn aging_honors_pins_and_handles_clock_changes() -> TestResult {
    let mut h = History::new();
    let pin = insert(&mut h, "tut")?;
    assert!(h.toggle_pin(pin));
    insert(&mut h, "süreli")?;
    let copied = h.items()[0].timestamp;
    assert!(!h.trim(copied.saturating_sub(100)));
    assert!(!h.trim(copied + 7 * 86_400 - 1));
    assert!(h.trim(copied + 7 * 86_400));
    assert!(h.get(pin).is_some());
    h.settings.retention_days = 0;
    insert(&mut h, "süresiz")?;
    assert!(!h.trim(u64::MAX));
    assert!(h.clear_all());
    assert!(!h.clear_all());
    Ok(())
}

#[test]
fn reject_empty_partial_or_over_budget_content() {
    let mut h = History::new();
    for invalid in [
        plain(" \t\n"),
        Content::Files(vec![]),
        Content::Files(vec!["https://example.org".into()]),
        Content::Files(vec!["file:///a".into(); MAX_FILES + 1]),
        Content::Image {
            data: vec![],
            png: true,
        },
        Content::Text {
            plain: "a".into(),
            rich: Some(Rich::Rtf(vec![0; MAX_CLIP_BYTES])),
        },
    ] {
        assert!(h.push(invalid, String::new()).is_err());
    }
    assert!(h.items().is_empty());
}

#[test]
fn total_byte_ceiling_evicts_oldest_unpinned_first() -> TestResult {
    let mut h = History::new();
    let count = MAX_HISTORY_BYTES / MAX_CLIP_BYTES;
    for n in 0..=count {
        let id = h.push(
            Content::Image {
                data: vec![n as u8; MAX_CLIP_BYTES],
                png: true,
            },
            String::new(),
        )?;
        if n == 0 {
            h.toggle_pin(id);
        }
    }
    assert_eq!(h.items().len(), count);
    assert!(h.items()[count - 1].pinned);
    assert!(matches!(&*h.items()[count - 2].content, Content::Image { data, .. } if data[0] == 2));
    Ok(())
}

/// The caller can tell a lasting lack of room from a copy that the settings
/// leave out, and recording resumes as soon as one card is unpinned.
#[test]
fn pins_that_use_up_the_byte_budget_report_a_full_history() -> TestResult {
    let mut h = History::new();
    for n in 0..MAX_HISTORY_BYTES / MAX_CLIP_BYTES {
        let id = h.push(
            Content::Image {
                data: vec![n as u8; MAX_CLIP_BYTES],
                png: true,
            },
            String::new(),
        )?;
        assert!(h.toggle_pin(id));
    }
    assert_eq!(insert(&mut h, "yeni"), Err(Refusal::Full));
    h.settings.paused = true;
    assert_eq!(insert(&mut h, "yeni"), Err(Refusal::Unwanted));
    h.settings.paused = false;
    let newest = h.items().first().ok_or("image")?.id;
    assert!(h.toggle_pin(newest));
    let id = insert(&mut h, "yeni")?;
    assert_eq!(h.items().first().map(|e| e.id), Some(id));
    assert!(h.get(newest).is_none());
    Ok(())
}

#[test]
fn competing_samples_still_require_exact_equality_through_eviction_and_locks() -> TestResult {
    let mut h = History::new();
    h.settings.limit = 2;
    let mut a = "x".repeat(512);
    let mut b = a.clone();
    // Different bytes outside all three sampled ranges.
    a.replace_range(100..101, "a");
    b.replace_range(100..101, "b");
    let first = insert(&mut h, &a)?;
    let second = insert(&mut h, &b)?;
    assert_ne!(first, second);
    insert(&mut h, "new")?;
    assert!(h.get(first).is_none());
    assert_eq!(insert(&mut h, &b)?, second);
    h.assign_board(second, "Gizli");
    h.set_locked("Gizli", true);
    let public = insert(&mut h, &a)?;
    assert_ne!(first, public);
    assert!(insert(&mut h, &b).is_err());
    assert_eq!(h.search("-app:Safari", Filter::All), [public]);
    assert_eq!(
        h.search_board("-app:Safari", Filter::All, "Gizli"),
        [second]
    );
    Ok(())
}

#[test]
fn capture_handles_a_full_shelf_limit_changes_bulk_load_and_restore() -> TestResult {
    let mut h = History::new();
    h.settings.limit = 1000;
    let mut ids = Vec::new();
    for n in 0..1000 {
        ids.push(insert(&mut h, &format!("Kart {n:04}"))?);
    }
    assert_eq!(h.search("kart 0999", Filter::Text), [ids[999]]);
    assert_eq!(insert(&mut h, "Kart 0512")?, ids[512]);
    assert_eq!(h.items()[0].id, ids[512]);
    assert_eq!(h.items()[1].id, ids[999]);
    assert!(h.toggle_pin(ids[0]));
    let new = insert(&mut h, "Yeni")?;
    assert!(h.get(ids[1]).is_none());
    assert_eq!(h.items().len(), 1000);
    h.settings.limit = 3;
    let last = insert(&mut h, "Son")?;
    assert_eq!(h.search("", Filter::All), [last, new, ids[0]]);
    let deleted = h.take(new).ok_or("deleted")?;
    assert!(h.restore(deleted));
    assert_eq!(insert(&mut h, "Yeni")?, new);
    h.settings.limit = 4;
    let mut src = History::new();
    insert(&mut src, "Dışarıdan")?;
    assert_eq!(h.merge_import(&src), 1);
    let imported = h.search("disaridan", Filter::All)[0];
    assert_eq!(insert(&mut h, "Dışarıdan")?, imported);
    assert_eq!(h.items().len(), 4);
    let edited = h.replace(imported, plain("değişti"))?;
    assert_eq!(insert(&mut h, "değişti")?, edited);
    assert_eq!(h.items().len(), 4);
    Ok(())
}

#[test]
fn maintenance_reuses_live_capture_state_and_checks_newly_unpinned_items() -> TestResult {
    let mut h = History::new();
    let pinned = insert(&mut h, "sabit")?;
    h.toggle_pin(pinned);
    h.entries[0].timestamp = 1;
    let current = insert(&mut h, "güncel")?;
    assert!(!h.purge_expired());
    assert!(h.capture.is_some());
    assert!(h.toggle_pin(pinned));
    assert!(h.get(pinned).is_none());
    assert_eq!(insert(&mut h, "güncel")?, current);
    insert(&mut h, "yeni")?;
    h.settings.limit = 1;
    assert!(h.purge_expired());
    assert!(h.get(current).is_none());
    Ok(())
}

#[test]
fn clearing_a_large_history_releases_excess_capacity_and_keeps_pins() -> TestResult {
    let mut h = History::new();
    let pin = insert(&mut h, "sakla")?;
    h.toggle_pin(pin);
    for n in 0..300 {
        insert(&mut h, &format!("geçici {n}"))?;
    }
    let full_capacity = h.entries.capacity();
    assert!(h.clear_unpinned());
    assert!(h.entries.capacity() < full_capacity);
    assert_eq!(h.search("", Filter::All), [pin]);
    assert!(h.clear_all());
    assert_eq!(h.entries.capacity(), 0);
    assert!(h.capture.is_none());
    Ok(())
}

#[test]
fn scheduled_aging_stops_only_after_the_last_reclaimable_cache_is_released() -> TestResult {
    let mut h = History::new();
    assert!(!h.needs_maintenance());
    h.settings.retention_days = 0;
    let id = insert(&mut h, "süresiz")?;
    assert!(h.needs_maintenance());
    h.entries[0].timestamp = epoch_seconds().saturating_sub(62);
    assert!(!h.purge_expired());
    assert!(!h.needs_maintenance());
    assert_eq!(h.get(id).map(|e| e.id), Some(id));
    h.settings.retention_days = 7;
    assert!(h.needs_maintenance());
    assert!(h.clear_all());
    assert!(!h.needs_maintenance());
    Ok(())
}

#[test]
fn resuming_capture_rebuilds_the_lookup_table_without_duplicating_a_clip() -> TestResult {
    let mut h = History::new();
    h.settings.retention_days = 0;
    let id = insert(&mut h, "yeniden")?;
    h.settings.paused = true;
    h.entries[0].timestamp = epoch_seconds().saturating_sub(100);
    assert!(!h.purge_expired());
    assert!(!h.needs_maintenance());
    h.settings.paused = false;
    assert_eq!(insert(&mut h, "yeniden")?, id);
    assert_eq!(h.items().len(), 1);
    assert!(h.needs_maintenance());
    Ok(())
}
