//! Repeatable peak-memory checks. Run each test in its own release process
//! under /usr/bin/time -l. No AppKit, on-disk history or system clipboard.
use super::*;
use std::{hint::black_box, time::Instant};

fn measure(history: &History, expected: usize) {
    let start = Instant::now();
    let results = history.search("içerik:studio app:notlar", Filter::All);
    let nanos = start.elapsed().as_nanos();
    assert_eq!(results.len(), expected);
    assert!(
        history
            .items()
            .iter()
            .all(|row| matches!(row.index.body.get(), Some(None)))
    );
    assert_eq!(history.search("içerik:clipboard", Filter::All), results);
    println!("indexed {} entries in {nanos} ns", black_box(results).len());
}

#[test]
#[ignore = "Tek büyük kart için tepe bellek ve ilk arama"]
fn large_clip() -> TestResult {
    let mut history = History::new();
    let text = "rust • clipboard studio ".repeat(320_000);
    assert_eq!(text.len(), 8_320_000);
    history
        .push(
            Content::Text {
                plain: text,
                rich: None,
            },
            "Notlar".into(),
        )
        .ok_or("large clip")?;
    measure(&history, 1);
    Ok(())
}

#[test]
#[ignore = "500 uzun kart için tepe bellek ve ilk arama"]
fn full_history() -> TestResult {
    let mut history = History::new();
    let body = "rust • clipboard studio ".repeat(1310);
    for i in 0..500 {
        history
            .push(
                Content::Text {
                    plain: format!("{i} {body}"),
                    rich: None,
                },
                "Notlar".into(),
            )
            .ok_or("full history")?;
    }
    measure(&history, 500);
    Ok(())
}
