use super::*;
use crate::test_support::{Temporary, TestResult};
use clipboard_core::Content;
use std::os::unix::fs::symlink;

fn local_volume(_: &Path) -> bool {
    true
}

fn add(history: &mut History, text: &str, source: &str) -> Result<u64, &'static str> {
    history
        .push(
            Content::Text {
                plain: text.into(),
                rich: None,
            },
            source.into(),
        )
        .ok_or("push")
}

#[test]
fn native_volume_check_receives_canonical_paths_and_can_veto_both_operations() -> TestResult {
    let temp = Temporary::new()?;
    let path = temp.0.join("Yedek");
    let mut source = History::new();
    assert!(matches!(check_export(&source), Err(Error::Empty)));
    add(&mut source, "private", "Test")?;
    let parent = temp.0.canonicalize()?;
    let blocked = save_new(&path, &source, |candidate| {
        assert_eq!(candidate, parent);
        false
    });
    assert!(matches!(blocked, Err(Error::NonLocal)));
    assert!(!path.exists());

    save_new(&path, &source, local_volume)?;
    let selected = path.canonicalize()?;
    let mut destination = History::new();
    let blocked = restore(&path, &mut destination, |candidate| {
        assert_eq!(candidate, selected);
        false
    });
    assert!(matches!(blocked, Err(Error::NonLocal)));
    assert!(destination.items().is_empty());
    Ok(())
}

#[test]
fn replacing_the_parent_during_the_platform_check_aborts_export() -> TestResult {
    let temp = Temporary::new()?;
    let parent = temp.0.join("parent");
    fs::create_dir(&parent)?;
    let mut h = History::new();
    add(&mut h, "private", "Test")?;
    let moved = temp.0.join("moved");
    let result = save_new(&parent.join("Yedek"), &h, |_| {
        fs::rename(&parent, &moved).is_ok() && fs::create_dir(&parent).is_ok()
    });
    assert!(matches!(result, Err(Error::NonLocal)));
    assert_eq!(moved.read_dir()?.count(), 0);
    assert_eq!(parent.read_dir()?.count(), 0);
    Ok(())
}

#[test]
fn backup_is_private_and_import_preserves_settings() -> TestResult {
    let temp = Temporary::new()?;
    let path = temp.0.join("Yedek");
    let mut h = History::new();
    h.settings.excluded.push("Tercih".into());
    let id = add(&mut h, "Karşıyaka", "Notlar")?;
    assert!(h.assign_board(id, "Gezi"));
    assert!(h.rename(id, "İzmir"));
    add(&mut h, "Gizli", "Atla")?;
    save_new(&path, &h, local_volume)?;
    assert!(!h.settings.persistent);
    assert_eq!(path.metadata()?.mode() & 0o777, 0o700);
    assert_eq!(path.join(INDEX).metadata()?.mode() & 0o777, 0o600);
    assert!(
        History::load(&path.join(INDEX))?
            .settings
            .excluded
            .is_empty()
    );
    assert!(matches!(
        save_new(&path, &h, local_volume),
        Err(Error::AlreadyExists)
    ));

    let mut dst = History::new();
    dst.settings.excluded.push("Atla".into());
    let original = add(&mut dst, "Mevcut", "Deneme")?;
    let before = dst.settings.clone();
    assert_eq!(restore(&path, &mut dst, local_volume)?, (1, 1));
    assert!(dst.settings == before);
    assert!(dst.get(original).is_some());
    let added = dst
        .items()
        .iter()
        .find(|item| item.board == "Gezi")
        .ok_or("board")?;
    assert_eq!(added.label, "İzmir");
    assert!(added.pinned);
    assert_eq!(restore(&path, &mut dst, local_volume)?, (0, 2));
    Ok(())
}

#[test]
fn rejects_locked_or_corrupt_archives_and_links_before_merging() -> TestResult {
    let temp = Temporary::new()?;
    let path = temp.0.join("Yedek");
    let mut h = History::new();
    let id = add(&mut h, "Deneme", "Notlar")?;
    assert!(h.assign_board(id, "Özel"));
    assert!(h.set_locked("Özel", true));
    assert!(matches!(
        save_new(&path, &h, local_volume),
        Err(Error::Locked)
    ));
    assert!(!path.exists());
    assert!(h.set_locked("Özel", false));
    save_new(&path, &h, local_volume)?;
    let mut dst = History::new();
    let link = temp.0.join("link");
    symlink(&path, &link)?;
    assert!(restore(&link, &mut dst, local_volume).is_err());
    let record = path.join(RECORDS).join(format!("{id:016x}.clip"));
    let other = temp.0.join("other");
    fs::rename(&record, &other)?;
    symlink(&other, &record)?;
    assert!(restore(&path, &mut dst, local_volume).is_err());
    fs::remove_file(&record)?;
    fs::write(&record, b"broken")?;
    assert!(restore(&path, &mut dst, local_volume).is_err());
    assert!(dst.items().is_empty());
    Ok(())
}

#[test]
fn failed_export_cleanup_never_removes_other_files_or_replacement_folders() -> TestResult {
    let temp = Temporary::new()?;
    let path = temp.0.join("Yedek");
    let mut h = History::new();
    add(&mut h, "Test", "Test")?;
    save_new(&path, &h, local_volume)?;
    let created = path.symlink_metadata()?;
    let note = path.join(RECORDS).join("notlar.txt");
    fs::write(&note, "keep")?;
    assert!(save_new(&path, &h, local_volume).is_err());
    assert!(path.join(INDEX).exists());
    discard_failed_export(&path, &created, &h);
    assert_eq!(fs::read(&note)?, b"keep");
    assert!(!path.join(INDEX).exists());
    assert_eq!(path.join(RECORDS).read_dir()?.count(), 1);

    fs::rename(&path, temp.0.join("previous"))?;
    fs::create_dir(&path)?;
    fs::write(path.join(INDEX), "replacement")?;
    discard_failed_export(&path, &created, &h);
    assert_eq!(fs::read(path.join(INDEX))?, b"replacement");
    Ok(())
}

#[test]
fn incomplete_or_shared_backups_never_partially_modify_destination() -> TestResult {
    let temp = Temporary::new()?;
    let path = temp.0.join("Yedek");
    let mut source = History::new();
    let id = add(&mut source, "oldest", "Test")?;
    add(&mut source, "newest", "Test")?;
    save_new(&path, &source, local_volume)?;
    let mut local = History::new();
    let original = add(&mut local, "local", "Test")?;
    let record = path.join(RECORDS).join(format!("{id:016x}.clip"));
    let shared = temp.0.join("shared");
    fs::hard_link(&record, &shared)?;
    assert!(restore(&path, &mut local, local_volume).is_err());
    fs::remove_file(shared)?;
    let extra = path.join(RECORDS).join("0000000000000001.clip");
    fs::write(&extra, "orphan")?;
    assert!(restore(&path, &mut local, local_volume).is_err());
    fs::remove_file(extra)?;
    fs::remove_file(record)?;
    assert!(restore(&path, &mut local, local_volume).is_err());
    assert_eq!(local.items().len(), 1);
    assert!(local.get(original).is_some());
    Ok(())
}

#[test]
fn cloud_directory_aliases_are_rejected_before_writing() -> TestResult {
    let temp = Temporary::new()?;
    let mut source = History::new();
    add(&mut source, "Test", "Test")?;
    for name in ["library/CloudStorage", "Library/mobile documents"] {
        let parent = temp.0.join(name);
        fs::create_dir_all(&parent)?;
        let target = parent.join("Yedek");
        assert!(save_new(&target, &source, local_volume).is_err());
        assert!(!target.exists());
    }
    Ok(())
}

#[test]
fn large_payload_backups_round_trip_on_both_sides_of_inline_threshold() -> TestResult {
    use clipboard_core::Rich;

    let temp = Temporary::new()?;
    let path = temp.0.join("Yedek");
    let mut source = History::new();
    for content in [
        Content::Image {
            data: vec![17; 4096],
            png: false,
        },
        Content::Image {
            data: vec![18; 4097],
            png: true,
        },
        Content::Text {
            plain: "İzmir".repeat(2048),
            rich: None,
        },
        Content::Text {
            plain: "styled".into(),
            rich: Some(Rich::Html(vec![1; 8192])),
        },
        Content::Text {
            plain: "long".repeat(4096),
            rich: Some(Rich::Rtf(vec![2; 32])),
        },
    ] {
        source.push(content, "Test".into()).ok_or("push")?;
    }
    save_new(&path, &source, local_volume)?;
    let mut restored = History::new();
    assert_eq!(restore(&path, &mut restored, local_volume)?, (5, 0));
    for (original, copy) in source.items().iter().zip(restored.items()) {
        assert!(original.content == copy.content);
    }
    Ok(())
}
