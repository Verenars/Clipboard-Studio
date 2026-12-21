//! Reproducible in-memory workload. No access to the system pasteboard or
//! persistent history. Run separately with optimizations and one test thread.
use crate::Browse;
use clipboard_core::{Content, Filter, History};
use std::{hint::black_box, time::Instant};

fn run<T>(key: &str, repeats: usize, mut action: impl FnMut() -> T) {
    let start = Instant::now();
    for _ in 0..repeats {
        black_box(action());
    }
    println!("measure {key} {}", start.elapsed().as_nanos());
}

fn fixture(index: usize) -> Content {
    Content::Text {
        plain: format!(
            "İstanbul • Tasarım listesi {index:04} • {} • {}",
            index % 10,
            "Rust AppKit Pano Örneği ".repeat(9)
        ),
        rich: None,
    }
}

#[test]
#[ignore = "Yerel performans ölçümü"]
fn history_workload() -> Result<(), &'static str> {
    let mut history = History::new();
    history.settings.limit = 1000;
    let mut clips = (0..1000)
        .map(|i| {
            let source = if i % 2 == 0 { "Önizleme" } else { "Safari" };
            (fixture(i), source.to_owned())
        })
        .collect::<Vec<_>>();
    run("insert_1000", 1, || {
        for (clip, source) in clips.drain(..) {
            black_box(history.push(clip, source).is_ok());
        }
    });
    assert_eq!(history.items().len(), 1000);
    let items = history
        .items()
        .iter()
        .map(|item| item.id)
        .collect::<Vec<_>>();
    for (index, id) in items.iter().enumerate() {
        if index % 4 == 0 {
            history.assign_board(*id, "Çalışma");
            history.rename(*id, "Sürüm planı");
        }
    }
    let mut b = Browse::default();
    b.refresh(&history, true, |_, _| None);
    if b.ids.len() != 1000 {
        return Err("Eksik veri");
    }
    assert_eq!(
        history
            .search_with_calendar("tasarim", Filter::All, "", |_, _| None)
            .len(),
        1000
    );
    for (key, query, size) in [
        ("text_200", "tasarim listesi", 1000),
        ("source_200", "app:onizleme", 500),
        ("board_200", "pano:calisma ad:surum", 250),
    ] {
        assert_eq!(
            history
                .search_with_calendar(query, Filter::All, "", |_, _| None)
                .len(),
            size
        );
        run(key, 200, || {
            history.search_with_calendar(black_box(query), Filter::All, "", |_, _| None)
        });
    }
    b.board = "Çalışma".into();
    run("browse_board_200", 200, || {
        b.refresh(&history, false, |_, _| None)
    });
    assert_eq!(b.ids.len(), 250);
    b.board.clear();
    b.suggest_for = Some("Safari".into());
    run("rank_100", 100, || b.refresh(&history, true, |_, _| None));
    assert_eq!(b.ids.len(), 1000);
    b.suggest_for = None;
    b.marked.clone_from(&b.ids);
    run("enqueue_100", 100, || {
        b.stack.clear();
        b.enqueue()
    });
    assert_eq!(b.stack.len(), 1000);
    b.unmark();
    b.queuing = true;
    run("queue_200", 200, || b.refresh(&history, false, |_, _| None));
    assert_eq!(b.ids.len(), 1000);
    let mut repeats = (0..1000)
        .map(|i| (fixture(i), "Safari".to_owned()))
        .collect::<Vec<_>>();
    run("duplicate_1000", 1, || {
        for (clip, source) in repeats.drain(..) {
            black_box(history.push(clip, source).is_ok());
        }
    });
    assert_eq!(history.items().len(), 1000);
    Ok(())
}

/// Audit the small enqueue-only measurement at different sizes, across
/// buffers and with fresh queues. Also time a full queue refresh after adding.
#[test]
#[ignore = "Kuyruk zaman ölçümü"]
fn queue_workload() -> Result<(), &'static str> {
    let mut h = History::new();
    h.settings.limit = 1000;
    for i in 0..1000 {
        h.push(fixture(i), "Notlar".to_owned())
            .map_err(|_| "Eksik kart")?;
    }
    let mut b = Browse::default();
    b.refresh(&h, true, |_, _| None);
    for (key, count) in [("fresh_10", 10), ("fresh_500", 500), ("fresh_1000", 1000)] {
        b.marked = b.ids[..count].to_vec();
        run(key, 10000, || {
            b.stack = Vec::new();
            b.enqueue();
            black_box(&b.stack);
        });
        assert_eq!(b.stack, b.marked);
    }
    b.queuing = true;
    run("enqueue_refresh_100", 100, || {
        b.stack.clear();
        b.marked.clone_from(&b.ids);
        b.enqueue();
        b.unmark();
        b.refresh(&h, false, |_, _| None);
        black_box(&b.ids);
    });
    assert_eq!(b.ids.len(), 1000);
    Ok(())
}
