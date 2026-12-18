use super::*;
use std::os::unix::fs::{MetadataExt, PermissionsExt};

#[test]
fn windows_shortcut_defaults_and_previous_choices_survive_relaunch() -> TestResult {
    let archive = TempArchive::create()?;
    let path = archive.index();
    let mut history = History::load(&path)?;
    assert_eq!(history.settings.shortcut, crate::WIN_V);
    for index in [crate::WIN_V, 0, 1, 2] {
        history.settings.shortcut = index;
        history.save(&path)?;
        assert_eq!(History::load(&path)?.settings.shortcut, index);
    }
    Ok(())
}

#[test]
fn default_is_ram_only_and_settings_survive_reload() -> TestResult {
    let archive = TempArchive::create()?;
    let path = archive.index();
    let mut h = History::load(&path)?;
    assert!(!h.settings.persistent);
    insert(&mut h, "NoDiskPayload")?;
    h.settings.paused = true;
    h.settings.shortcut = 2;
    h.settings.excluded = vec!["Özel".into()];
    h.save(&path)?;
    let loaded = History::load(&path)?;
    assert!(loaded.items().is_empty());
    assert!(h.settings == loaded.settings);
    assert!(!archive.records().exists());
    assert!(
        !fs::read(&path)?
            .windows(b"NoDiskPayload".len())
            .any(|w| w == b"NoDiskPayload")
    );
    Ok(())
}

#[test]
fn archive_roundtrip_is_incremental_and_opt_out_removes_records() -> TestResult {
    let archive = TempArchive::create()?;
    let path = archive.index();
    let mut h = History::new();
    h.settings.persistent = true;
    let first = insert(&mut h, "Kayıt")?;
    h.save(&path)?;
    let record = archive.records().join(format!("{first:016x}.clip"));
    let inode = record.metadata()?.ino();
    for content in [
        Content::Text {
            plain: "Kayıt".into(),
            rich: Some(Rich::Rtf(vec![1, 0, 255])),
        },
        Content::Text {
            plain: "Kayıt".into(),
            rich: Some(Rich::Html(vec![1, 0, 255])),
        },
        Content::Image {
            data: vec![0, 1],
            png: false,
        },
        Content::Image {
            data: vec![0, 1],
            png: true,
        },
        Content::Files(vec!["file:///a".into(), "file:///b".into()]),
    ] {
        h.push(content, "Finder".into()).ok_or("unsupported")?;
    }
    h.toggle_pin(first);
    h.save(&path)?;
    assert_eq!(record.metadata()?.ino(), inode);
    assert_eq!(
        archive.records().metadata()?.permissions().mode() & 0o777,
        0o700
    );
    for file in [&record, &path] {
        assert_eq!(file.metadata()?.permissions().mode() & 0o777, 0o600);
    }
    let mut loaded = History::load(&path)?;
    assert_eq!(loaded.items().len(), 6);
    assert_eq!(loaded.search("", Filter::Pinned), [first]);
    for (a, b) in h.items().iter().zip(loaded.items()) {
        assert_eq!(
            (a.id, a.timestamp, &a.source),
            (b.id, b.timestamp, &b.source)
        );
        assert!(a.content == b.content);
    }
    loaded.clear_unpinned();
    loaded.save(&path)?;
    assert_eq!(archive.records().read_dir()?.count(), 1);
    loaded.settings.persistent = false;
    loaded.save(&path)?;
    assert!(!archive.records().exists());
    assert!(History::load(&path)?.items().is_empty());
    Ok(())
}

#[test]
fn unreadable_records_and_indexes_are_never_silently_overwritten() -> TestResult {
    let archive = TempArchive::create()?;
    let path = archive.index();
    let mut h = History::new();
    h.settings.persistent = true;
    let id = insert(&mut h, "kayıt")?;
    h.save(&path)?;
    let record = archive.records().join(format!("{id:016x}.clip"));
    let mut bytes = fs::read(&record)?;
    let last = bytes.last_mut().ok_or("missing checksum")?;
    *last ^= 1;
    fs::write(&record, &bytes)?;
    assert!(History::load(&path).is_err());
    assert_eq!(fs::read(record)?, bytes);
    fs::write(&path, b"CLPS")?;
    assert!(History::load(&path).is_err());
    assert_eq!(fs::read(path)?, b"CLPS");
    Ok(())
}

#[test]
fn opt_out_cleans_up_incomplete_app_records_only() -> TestResult {
    let archive = TempArchive::create()?;
    let stale = archive.records().join("0123456789abcdef.clip.part");
    let unrelated = archive.records().join("notes.txt");
    fs::create_dir(archive.records())?;
    fs::write(&stale, b"unfinished")?;
    fs::write(&unrelated, b"untouched")?;
    History::new().save(&archive.index())?;
    assert!(!stale.exists());
    assert_eq!(fs::read(unrelated)?, b"untouched");
    Ok(())
}

#[test]
fn loading_a_v2_archive_keeps_metadata_and_upgrades_on_save() -> TestResult {
    let archive = TempArchive::create()?;
    let path = archive.index();
    let mut h = History::new();
    h.settings.persistent = true;
    let id = insert(&mut h, "önceki kayıt")?;
    h.assign_board(id, "Klips");
    h.save(&path)?;
    // Version 2: no label field or trailing locked-board count.
    let mut old = fs::read(&path)?;
    old[7] = 2;
    old.truncate(old.len() - 8 - 4 - 4);
    old.extend(storage::checksum(&old).to_le_bytes());
    fs::write(&path, &old)?;
    let mut loaded = History::load(&path)?;
    assert_eq!(loaded.boards(), ["Klips"]);
    assert!(loaded.get(id).is_some_and(|entry| entry.label.is_empty()));
    assert!(loaded.rename(id, "Final"));
    loaded.save(&path)?;
    assert_eq!(
        History::load(&path)?.search("ad:Final", Filter::Pinned),
        [id]
    );
    Ok(())
}

#[test]
fn loading_a_v3_archive_preserves_names_without_creating_locks() -> TestResult {
    let archive = TempArchive::create()?;
    let path = archive.index();
    let mut h = History::new();
    h.settings.persistent = true;
    let id = insert(&mut h, "kart")?;
    h.assign_board(id, "Örnek");
    h.rename(id, "Başlık");
    h.save(&path)?;
    let mut old = fs::read(&path)?;
    old[7] = 3;
    old.truncate(old.len() - 8 - 4);
    old.extend(storage::checksum(&old).to_le_bytes());
    fs::write(&path, &old)?;
    let loaded = History::load(&path)?;
    assert_eq!(loaded.search("ad:Başlık", Filter::Pinned), [id]);
    assert!(loaded.settings.locked.is_empty());
    Ok(())
}

#[test]
fn reserved_archive_id_is_never_assigned_or_allowed_to_evict() -> TestResult {
    let mut h = History::new();
    h.settings.limit = 1;
    let id = insert(&mut h, "mevcut")?;
    h.last_id = u64::MAX - 1;
    assert!(h.push(plain("yeni"), String::new()).is_none());
    assert!(h.replace(id, plain("değiştir")).is_none());
    assert_eq!(h.last_id, u64::MAX - 1);
    assert_eq!(h.search("mevcut", Filter::All), [id]);
    Ok(())
}

/// Frozen, synthetic archive emitted by 1.1.1 with expiry disabled. The input
/// contains plain, RTF, HTML, PNG, TIFF and file cards, a lock and a label.
/// Read from copies so an accidental future migration cannot modify the fixture.
#[test]
fn reads_111_and_preserves_the_index_and_all_six_payloads() -> TestResult {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("history/tests/v111");
    let input = TempArchive::create()?;
    let output = TempArchive::create()?;
    let records = fixture.join("original.bin.d");
    fs::create_dir(input.records())?;
    fs::copy(fixture.join("original.bin"), input.index())?;
    for entry in fs::read_dir(&records)? {
        let entry = entry?;
        let name = entry.file_name();
        if entry.path().extension().is_some_and(|ext| ext == "clip") {
            fs::copy(entry.path(), input.records().join(name))?;
        }
    }

    let loaded = History::load(&input.index())?;
    assert_eq!(loaded.items().len(), 6);
    assert_eq!(loaded.settings.excluded, ["Hariç"]);
    assert_eq!(loaded.settings.shortcut, crate::WIN_V);
    let private = loaded
        .items()
        .iter()
        .find(|entry| entry.board == "Özel")
        .ok_or("missing board")?;
    assert!(!loaded.visible(private.id, None));
    assert!(
        loaded
            .items()
            .iter()
            .any(|entry| entry.label == "Örnek" && entry.pinned)
    );

    loaded.save(&output.index())?;
    assert_eq!(
        fs::read(output.index())?,
        fs::read(fixture.join("original.bin"))?
    );
    for entry in loaded.items() {
        let name = format!("{:016x}.clip", entry.id);
        assert_eq!(
            fs::read(output.records().join(&name))?,
            fs::read(records.join(&name))?
        );
    }
    Ok(())
}
