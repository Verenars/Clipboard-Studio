use super::*;
use crate::test_support::{Temporary, TestResult};
use clipboard_core::{Content, Refusal};
use std::os::unix::fs::symlink;

fn add(h: &mut History, text: &str) -> Result<u64, Refusal> {
    h.push(
        Content::Text {
            plain: text.into(),
            rich: None,
        },
        "Test".into(),
    )
}

#[test]
fn clean_ram_relaunch_skips_the_writer_but_first_run_and_changes_persist() -> TestResult {
    let temp = Temporary::new()?;
    let (mut storage, mut h, first) = Storage::open_in(temp.0.clone())?;
    assert!(first);
    h.settings.direct = false;
    storage.save_on_startup(&h, first);
    assert!(storage.pending());
    storage.flush(&h);
    assert!(!storage.pending() && !storage.error);
    let index = storage.path.metadata()?.ino();
    drop(storage);

    let (mut storage, mut h, first) = Storage::open_in(temp.0.clone())?;
    assert!(!first && !h.settings.direct);
    storage.save_on_startup(&h, first);
    assert!(!storage.pending());
    storage.poll(&h);
    storage.flush(&h);
    assert_eq!(storage.path.metadata()?.ino(), index);

    h.settings.direct = true;
    storage.save_on_startup(&h, true);
    assert!(storage.pending());
    storage.flush(&h);
    assert!(!storage.pending());
    assert!(History::load(&storage.path)?.settings.direct);
    Ok(())
}

#[test]
fn startup_still_repairs_permissions_and_clears_interrupted_index_writes() -> TestResult {
    let temp = Temporary::new()?;
    let path = temp.0.join("history.bin");
    History::new().save(&path)?;
    let staged = temp.0.join("history.bin.part");
    fs::write(&staged, "interrupted")?;
    let (mut storage, h, first) = Storage::open_in(temp.0.clone())?;
    storage.save_on_startup(&h, first);
    assert!(storage.pending());
    storage.flush(&h);
    assert!(!staged.exists());
    drop(storage);

    fs::set_permissions(&path, fs::Permissions::from_mode(0o640))?;
    let (mut storage, h, first) = Storage::open_in(temp.0.clone())?;
    storage.save_on_startup(&h, first);
    assert!(storage.pending());
    storage.flush(&h);
    assert_eq!(path.metadata()?.mode() & 0o777, 0o600);
    Ok(())
}

#[test]
fn startup_reclaims_orphans_in_an_active_archive() -> TestResult {
    let temp = Temporary::new()?;
    let mut h = History::new();
    h.settings.persistent = true;
    let id = add(&mut h, "keep")?;
    h.save(&temp.0.join("history.bin"))?;
    let old = temp.0.join("history.bin.d/0000000000000000.clip");
    fs::write(&old, "orphan")?;
    let (mut storage, h, first) = Storage::open_in(temp.0.clone())?;
    assert!(!first);
    storage.save_on_startup(&h, first);
    assert!(storage.pending());
    storage.flush(&h);
    assert!(!storage.pending() && !storage.error && !old.exists());
    assert!(History::load(&storage.path)?.get(id).is_some());
    Ok(())
}

#[test]
fn opt_out_finishes_before_returning_even_with_queued_saves() -> TestResult {
    let temp = Temporary::new()?;
    let (mut storage, mut h, first) = Storage::open_in(temp.0.clone())?;
    assert!(first);
    h.settings.persistent = true;
    let id = add(&mut h, "first")?;
    assert!(h.assign_board(id, "Private"));
    assert!(h.set_locked("Private", true));
    storage.save(&h);
    storage.flush(&h);
    let records = temp.0.join("history.bin.d");
    assert!(records.is_dir());
    add(&mut h, "second")?;
    storage.save(&h);
    let cancellation = storage
        .writer
        .as_ref()
        .ok_or("missing writer")?
        .cancel
        .clone();
    add(&mut h, "queued")?;
    storage.save(&h);
    assert!(storage.pending);
    h.settings.persistent = false;
    storage.save(&h);
    assert!(cancellation.load(Ordering::Relaxed));
    assert!(storage.writer.is_none() && !storage.pending && !storage.error);
    assert!(!records.exists());
    let disk = History::load(&storage.path)?;
    assert!(disk.items().is_empty() && disk.settings.locked.is_empty());
    assert!(!disk.settings.persistent);
    assert_eq!(h.items().len(), 3);
    Ok(())
}

#[test]
fn quick_shutdown_commits_only_the_latest_pending_snapshot() -> TestResult {
    let temp = Temporary::new()?;
    let (mut storage, mut h, _) = Storage::open_in(temp.0.clone())?;
    h.settings.persistent = true;
    let removed = add(&mut h, "removed")?;
    storage.save(&h);
    assert!(h.take(removed).is_some());
    for text in ["a", "b", "c"] {
        add(&mut h, text)?;
        storage.save(&h);
    }
    storage.flush(&h);
    assert!(!storage.pending && !storage.error);
    let saved = History::load(&storage.path)?;
    assert_eq!(saved.items().len(), 3);
    assert!(saved.get(removed).is_none());
    let inode = storage.path.metadata()?.ino();
    storage.flush(&h);
    assert_eq!(storage.path.metadata()?.ino(), inode);
    Ok(())
}

#[test]
fn failed_index_commit_preserves_previous_snapshot_and_can_retry() -> TestResult {
    let temp = Temporary::new()?;
    let (mut storage, mut h, _) = Storage::open_in(temp.0.clone())?;
    h.settings.persistent = true;
    let old = add(&mut h, "old")?;
    h.save(&storage.path)?;
    let obstruction = temp.0.join("history.bin.part");
    fs::create_dir(&obstruction)?;
    assert!(h.take(old).is_some());
    let fresh = add(&mut h, "fresh")?;
    storage.save(&h);
    storage.flush(&h);
    assert!(storage.error);
    assert!(History::load(&storage.path)?.get(old).is_some());
    fs::remove_dir(obstruction)?;
    storage.flush(&h);
    assert!(!storage.error);
    let disk = History::load(&storage.path)?;
    assert!(disk.get(fresh).is_some() && disk.get(old).is_none());
    assert_eq!(temp.0.join("history.bin.d").read_dir()?.count(), 1);
    Ok(())
}

#[test]
fn missing_index_or_shared_files_do_not_reset_the_archive() -> TestResult {
    let temp = Temporary::new()?;
    let mut h = History::new();
    h.settings.persistent = true;
    let id = add(&mut h, "private")?;
    let index = temp.0.join("history.bin");
    h.save(&index)?;
    let record = temp.0.join("history.bin.d").join(format!("{id:016x}.clip"));
    let contents = fs::read(&record)?;
    let extra = temp.0.join("extra");
    fs::hard_link(&record, &extra)?;
    assert!(History::load(&index).is_err());
    fs::remove_file(extra)?;
    fs::rename(&index, temp.0.join("saved"))?;
    let (mut storage, history, first) = Storage::open_in(temp.0.clone())?;
    assert!(storage.blocked && history.settings.paused && !first);
    storage.save(&history);
    storage.flush(&history);
    assert_eq!(fs::read(record)?, contents);
    assert!(!index.exists());
    Ok(())
}

#[test]
fn interrupted_opt_out_removes_only_archive_names_and_never_follows_links() -> TestResult {
    let temp = Temporary::new()?;
    let index = temp.0.join("history.bin");
    History::new().save(&index)?;
    let dir = temp.0.join("history.bin.d");
    fs::create_dir(&dir)?;
    let note = dir.join("notes");
    fs::write(&note, "preserve")?;
    fs::write(dir.join("0000000000000001.clip"), "old")?;
    fs::write(dir.join("0000000000000002.clip.part"), "old")?;
    symlink(&note, dir.join("0000000000000003.clip"))?;
    symlink(&note, temp.0.join("history.bin.part"))?;
    let (mut storage, h, first) = Storage::open_in(temp.0.clone())?;
    storage.save_on_startup(&h, first);
    assert!(!storage.error);
    assert_eq!(dir.read_dir()?.count(), 1);
    assert_eq!(fs::read(&note)?, b"preserve");
    assert!(matches!(
        Storage::open_in(temp.0.clone()),
        Err(OpenError::Locked)
    ));
    drop(storage);
    fs::remove_file(temp.0.join(".lock"))?;
    symlink(&note, temp.0.join(".lock"))?;
    assert!(Storage::open_in(temp.0.clone()).is_err());
    Ok(())
}

#[test]
fn an_unreadable_archive_is_kept_and_replaced_only_on_request() -> TestResult {
    let temp = Temporary::new()?;
    let index = temp.0.join("history.bin");
    let records = temp.0.join("history.bin.d");
    let damage = |text: &str| -> TestResult {
        fs::write(&index, text)?;
        fs::create_dir_all(&records)?;
        fs::write(records.join("0000000000000001.clip"), text)?;
        Ok(())
    };
    damage("birinci")?;
    let (mut storage, mut h, first) = Storage::open_in(temp.0.clone())?;
    assert!(storage.blocked && !first);
    storage.set_aside()?;
    assert!(!storage.blocked && absent(&index) && absent(&records));
    let kept = temp.0.join(SET_ASIDE);
    assert_eq!(kept.metadata()?.mode() & 0o777, 0o700);
    assert_eq!(fs::read(kept.join("history.bin"))?, b"birinci");
    assert_eq!(
        fs::read(kept.join("history.bin.d/0000000000000001.clip"))?,
        b"birinci"
    );

    // Saving works again, and turning the archive off leaves the copy alone.
    h.settings.persistent = true;
    h.settings.paused = false;
    let id = add(&mut h, "yeni")?;
    storage.save(&h);
    storage.flush(&h);
    assert!(!storage.error && History::load(&index)?.get(id).is_some());
    h.settings.persistent = false;
    storage.save(&h);
    assert!(absent(&records) && kept.join("history.bin.d").is_dir());
    storage.set_aside()?;
    assert!(index.exists());
    drop(storage);

    // A second failure never replaces the first copy.
    damage("ikinci")?;
    let (mut storage, _, _) = Storage::open_in(temp.0.clone())?;
    storage.set_aside()?;
    assert_eq!(fs::read(kept.join("history.bin"))?, b"birinci");
    let second = temp.0.join(format!("{SET_ASIDE} 2/history.bin"));
    assert_eq!(fs::read(second)?, b"ikinci");
    Ok(())
}

#[test]
fn a_failed_move_restores_the_unreadable_archive() -> TestResult {
    let temp = Temporary::new()?;
    let index = temp.0.join("history.bin");
    let records = temp.0.join("history.bin.d");
    fs::write(&index, "bozuk")?;
    fs::create_dir(&records)?;
    let (mut storage, _, _) = Storage::open_in(temp.0.clone())?;
    // A folder needs its own write permission to change its parent. The index
    // has already moved when this fails.
    fs::set_permissions(&records, fs::Permissions::from_mode(0o500))?;
    let result = storage.set_aside();
    fs::set_permissions(&records, fs::Permissions::from_mode(0o700))?;
    assert!(result.is_err() && storage.blocked);
    assert_eq!(fs::read(&index)?, b"bozuk");
    assert!(records.is_dir() && absent(&temp.0.join(SET_ASIDE)));
    storage.set_aside()?;
    assert!(!storage.blocked && absent(&index));
    Ok(())
}
