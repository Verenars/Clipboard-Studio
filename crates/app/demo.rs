//! Interactive smoke test with an isolated pasteboard and bundled resources.

use clipboard_core::{Content, History, Rich};
use clipboard_macos::Pasteboard;
use std::{env, fs, path::PathBuf};

fn assets() -> Option<PathBuf> {
    // Do not embed the developer's checkout path in the app. A bundle
    // always uses its own resources, even if a resource is missing.
    let exe = env::current_exe().ok()?;
    let parent = exe.parent()?;
    if parent.ends_with("Contents/MacOS") {
        return Some(parent.parent()?.join("Resources"));
    }
    // Cargo supplies the manifest directory at run time for custom target
    // paths. A bare binary in the standard target tree also works directly.
    if let Some(manifest) = env::var_os("CARGO_MANIFEST_DIR") {
        return Some(PathBuf::from(manifest).join("../../assets"));
    }
    let target = parent.ancestors().find(|path| path.ends_with("target"))?;
    Some(target.parent()?.join("assets"))
}

/// Read the PNG already stored in our bundled icon (ICNS 'ic08' is 256 px).
/// Reuse the original bytes so the executable needs no additional image asset.
fn icon_png(resources: &std::path::Path) -> Option<Vec<u8>> {
    let file = fs::read(resources.join("ClipboardStudio.icns")).ok()?;
    let mut chunks = file.strip_prefix(b"icns")?.get(4..)?;
    while let Some(header) = chunks.first_chunk::<8>() {
        let size = u32::from_be_bytes(header[4..].try_into().ok()?) as usize;
        let (chunk, rest) = chunks.split_at_checked(size)?;
        let data = chunk.get(8..)?;
        if header.starts_with(b"ic08") && data.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Some(data.to_vec());
        }
        chunks = rest;
    }
    None
}

fn text(value: &str) -> Content {
    Content::Text {
        plain: value.to_owned(),
        rich: None,
    }
}

pub(crate) fn populate(board: &mut Pasteboard, history: &mut History) -> Result<(), String> {
    if board.private_board().is_none() {
        return Err("Örnekler için özel bir pano gerekiyor.".into());
    }
    let resources = assets().ok_or("Örnek kaynak dizini bulunamadı.")?;
    let icon = icon_png(&resources).ok_or("Örnek görsel uygulama simgesinden alınamadı.")?;
    let guide = fs::canonicalize(resources.join("Kısayollar.txt"))
        .ok()
        .filter(|p| p.is_file())
        .and_then(|path| objc2_foundation::NSURL::from_file_path(&path))
        .and_then(|url| url.absoluteString())
        .ok_or("Örnek dosya bulunamadı.")?;
    let entries = [
        ("Terminal", text("cargo test --release"), false),
        (
            "Notlar",
            Content::Text {
                plain: "Bahar koleksiyonu\nİlk taslakları cuma günü paylaşalım.".into(),
                rich: Some(Rich::Html(
                    "<strong>Bahar koleksiyonu</strong><br>İlk taslakları cuma günü paylaşalım."
                        .as_bytes()
                        .to_vec(),
                )),
            },
            false,
        ),
        ("Finder", Content::Files(vec![guide.to_string()]), false),
        (
            "Önizleme",
            Content::Image {
                data: icon,
                png: true,
            },
            false,
        ),
        ("Mesajlar", text("Karaköy’de buluşalım mı?"), false),
        ("Safari", text("https://doc.rust-lang.org/book/"), true),
        (
            "Xcode",
            text(
                r#"fn ozet(metin: &str) -> String {
    metin
        .split_whitespace()
        .take(12)
        .collect::<Vec<_>>()
        .join(" ")
}"#,
            ),
            false,
        ),
    ];
    for (source, original, pin) in entries {
        // The guide is already available to this process. Asking AppKit to
        // grant access again by reading back our own public.file-url triggers
        // a sandbox extension error. Use the real write path, which records
        // this generation. A separate reader process tests file capture.
        let captured = if matches!(original, Content::Files(_)) {
            if !board.write(&original, false) {
                return Err("Örnek dosya özel panoya yazılamadı.".into());
            }
            original
        } else {
            if !board.demo_feed(&original) {
                return Err(format!("{source} örneği deneme panosuna yazılamadı."));
            }
            board
                .poll(true, &[])
                .filter(|(content, _)| *content == original)
                .ok_or_else(|| format!("{source} örneği eksiksiz okunamadı."))?
                .0
        };
        let id = history
            .push(captured, source.to_owned())
            .map_err(|error| format!("{source} örneği geçmişe eklenemedi. {error}"))?;
        if pin && !history.toggle_pin(id) {
            return Err(format!("{source} örneği sabitlenemedi."));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clipboard_core::Filter;

    #[test]
    fn isolated_demo_exercises_each_filter() -> Result<(), String> {
        objc2::rc::autoreleasepool(|_| {
            let mut board = Pasteboard::isolated();
            let mut history = History::new();
            populate(&mut board, &mut history)?;
            assert!(board.poll(true, &[]).is_none());
            assert_eq!(history.items().len(), 7);
            assert_eq!(
                history.items().first().map(|item| item.kind()),
                Some(Filter::Code)
            );
            for filter in [
                Filter::Code,
                Filter::Links,
                Filter::Pinned,
                Filter::Images,
                Filter::Files,
            ] {
                assert_eq!(
                    history
                        .search_with_calendar("", filter, "", clipboard_macos::calendar::day)
                        .len(),
                    1
                );
            }
            assert_eq!(
                history
                    .search_with_calendar(
                        "karakoy",
                        Filter::Text,
                        "",
                        clipboard_macos::calendar::day
                    )
                    .len(),
                1
            );
            Ok(())
        })
    }
}
