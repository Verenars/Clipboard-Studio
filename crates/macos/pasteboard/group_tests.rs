use super::{Pasteboard, tests::with_private_board};
use clipboard_core::{Content, Rich};
use objc2_app_kit::NSPasteboard;
use objc2_foundation::{NSString, NSURL, ns_string};

/// AppKit transfers file access between processes. Reading our own live file
/// URL back in the writer can trigger a sandbox extension warning on macOS.
#[test]
fn existing_file_crosses_processes() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::process::{Command, Stdio};

    const READER: &str = "CLIPBOARD_STUDIO_TEST_READER";
    const READY: &str = "private reader ready";
    let valid = |name: &str| {
        name.strip_prefix("CFPasteboardUnique-").is_some_and(|hex| {
            (1..=16).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit())
        })
    };
    // Both processes resolve only this bundled fixture, never a caller's path.
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/Kısayollar.txt")
        .canonicalize()?;
    assert!(file.is_file());
    let clip = Content::Files(vec![
        NSURL::from_file_path(&file)
            .and_then(|url| url.absoluteString())
            .ok_or("missing fixture URL")?
            .to_string(),
    ]);

    // The child always returns from this branch, even on an invalid name.
    if let Some(raw) = std::env::var_os(READER) {
        let name = raw.to_str().ok_or("invalid pasteboard name")?;
        assert!(valid(name));
        return objc2::rc::autoreleasepool(|_| {
            let board = NSPasteboard::pasteboardWithName(&NSString::from_str(name));
            assert_eq!(board.name().to_string(), name);
            let mut reader = Pasteboard::with_board(board);
            println!("{READY}");
            std::io::stdout().flush()?;
            // The parent closes stdin only after completing the native write.
            assert_eq!(std::io::stdin().read(&mut [0])?, 0);
            assert!(
                reader
                    .poll(false, &[])
                    .is_some_and(|(copy, _)| copy == clip)
            );
            assert!(reader.poll(false, &[]).is_none());
            Ok(())
        });
    }

    with_private_board(|writer| {
        let name = writer.board.name().to_string();
        assert!(valid(&name));
        let mut child = Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "pasteboard::group_tests::existing_file_crosses_processes",
                "--nocapture",
            ])
            .env(READER, name)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut wrote = false;
        for line in BufReader::new(child.stdout.take().ok_or("missing reader output")?).lines() {
            let line = line?;
            println!("{line}");
            if line.ends_with(READY) {
                wrote = writer.write(&clip, false);
                drop(child.stdin.take());
            }
        }
        let output = child.wait_with_output()?;
        std::io::stderr().write_all(&output.stderr)?;
        assert!(output.status.success() && wrote);
        assert!(
            output.stderr.is_empty(),
            "unexpected diagnostic from file reader"
        );
        Ok(())
    })
}

#[test]
fn successful_native_writes_keep_the_clear_generation() {
    with_private_board(|writer| {
        let observer = NSPasteboard::pasteboardWithName(&writer.board.name());
        let text = Content::Text {
            plain: "Seçili kart".into(),
            rich: Some(Rich::Html(b"<b>example</b>".to_vec())),
        };
        let files = Content::Files(vec!["file:///tmp/A".into(), "file:///tmp/B".into()]);
        let image = Content::Image {
            data: vec![137, 80, 78, 71],
            png: true,
        };
        for (clips, plain, count) in [
            (vec![&text], false, 1),
            (vec![&files], false, 2),
            (vec![&image], false, 1),
            (vec![&text, &files], true, 1),
            (vec![&files, &image, &text], false, 4),
        ] {
            let prior = observer.changeCount();
            assert!(writer.write_many(&clips, plain));
            let generation = writer.last_write();
            assert_ne!(generation, prior);
            assert_eq!(generation, observer.changeCount());
            assert!(observer.pasteboardItems().is_some_and(|a| a.len() == count));
            assert!(writer.poll(true, &[]).is_none());
            assert!(writer.unchanged_since(generation));
        }
    });
}

#[test]
fn external_write_blocks_delayed_paste_and_restore_even_before_polling() {
    with_private_board(|writer| {
        let other = NSPasteboard::pasteboardWithName(&writer.board.name());
        let clip = Content::Text {
            plain: "test".into(),
            rich: None,
        };
        assert!(writer.write(&clip, false));
        let generation = writer.last_write();
        assert!(!writer.write_many(&[], false));
        assert!(writer.unchanged_since(generation));
        other.clearContents();
        assert!(!writer.unchanged_since(generation));
        // Even identical content copied by another writer is a new generation.
        assert!(other.setString_forType(ns_string!("test"), ns_string!("public.utf8-plain-text")));
        assert!(!writer.unchanged_since(generation));
        assert!(writer.poll(true, &[]).is_some_and(|(copy, _)| copy == clip));
        assert!(!writer.unchanged_since(generation));
    });
}

#[test]
fn grouped_copy_and_generation_guard() -> Result<(), &'static str> {
    with_private_board(|pb| {
        let clip = |s: &str| Content::Text {
            plain: s.into(),
            rich: None,
        };
        assert!(pb.write_many(&[&clip("İlk"), &clip("Son")], false));
        let generation = pb.last_write();
        assert!(pb.unchanged_since(generation));
        let text = pb
            .board
            .stringForType(ns_string!("public.utf8-plain-text"))
            .ok_or("empty")?;
        assert_eq!(text.to_string(), "İlk\nSon");
        assert!(pb.demo_feed(&clip("other")));
        assert!(
            pb.poll(true, &[])
                .is_some_and(|(content, _)| content == clip("other"))
        );
        assert!(!pb.unchanged_since(generation));
        Ok(())
    })
}
