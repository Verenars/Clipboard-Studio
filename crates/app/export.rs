//! Save the text or picture of a single card to a file the user chooses.

use clipboard_core::Content;
use objc2::MainThreadMarker;
use objc2_app_kit::NSSavePanel;
use objc2_foundation::{NSData, NSDataWritingOptions, NSString, ns_string};

/// A default name and the bytes to write. Text keeps its plain form, and a
/// picture its original encoding. File cards already refer to files on disk.
fn file<'a>(content: &'a Content, label: &str) -> Option<(String, &'a [u8])> {
    let (name, extension, bytes) = match content {
        Content::Text { plain, .. } => ("Metin", "txt", plain.as_bytes()),
        Content::Image { data, png } => {
            ("Görsel", if *png { "png" } else { "tiff" }, data.as_slice())
        }
        Content::Files(_) => return None,
    };
    // The Finder and the file system each reserve one of these separators.
    // A leading dot would hide the file.
    let label: String = label
        .trim()
        .trim_start_matches('.')
        .chars()
        .map(|c| match c {
            '/' | ':' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let name = if label.is_empty() { name } else { &label };
    Some((format!("{name}.{extension}"), bytes))
}

/// Returns `false` if the user cancels. The system dialog itself asks before
/// replacing a file, and the new contents replace it atomically.
pub(crate) fn save(mtm: MainThreadMarker, content: &Content, label: &str) -> Result<bool, String> {
    let (name, bytes) = file(content, label).ok_or("Bu kart zaten bir dosyayı gösteriyor.")?;
    let panel = NSSavePanel::savePanel(mtm);
    panel.setNameFieldStringValue(&NSString::from_str(&name));
    panel.setCanCreateDirectories(true);
    panel.setExtensionHidden(false);
    panel.setMessage(Some(ns_string!(
        "Kart geçmişte kalır. Dosya şifrelenmeden kaydedilir."
    )));
    if !clipboard_macos::choose_file(mtm, &panel) {
        return Ok(false);
    }
    let url = panel
        .URL()
        .filter(|url| url.isFileURL())
        .ok_or("Yerel bir konum seçin.")?;
    NSData::with_bytes(bytes)
        .writeToURL_options_error(&url, NSDataWritingOptions::Atomic)
        .map(|()| true)
        .map_err(|error| error.localizedDescription().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggested_names_are_visible_and_stay_in_one_folder() {
        let text = Content::Text {
            plain: "içerik".into(),
            rich: None,
        };
        let image = |png| Content::Image {
            data: vec![1, 2],
            png,
        };
        for (content, label, name) in [
            (&text, "", "Metin.txt"),
            (&text, "  Toplantı 3/4: özet ", "Toplantı 3-4- özet.txt"),
            (&text, "..gizli\nad", "gizli ad.txt"),
            (&text, " . ", "Metin.txt"),
            (&image(true), "", "Görsel.png"),
            (&image(false), "Logo", "Logo.tiff"),
        ] {
            assert_eq!(file(content, label).map(|f| f.0).as_deref(), Some(name));
        }
        assert_eq!(file(&text, "").map(|f| f.1), Some("içerik".as_bytes()));
        assert!(file(&Content::Files(vec!["file:///a".into()]), "").is_none());
    }
}
