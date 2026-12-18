//! Bounded descriptions for native cards.
use clipboard_core::{Content, Entry};
pub fn size_label(len: usize) -> String {
    match len {
        0..1024 => format!("{len} B"),
        1024..1048576 => format!("{:.1} KB", len as f64 / 1024.0),
        _ => format!("{:.1} MB", len as f64 / 1_048_576.0),
    }
}

pub fn age(seconds: u64) -> String {
    match seconds {
        0..60 => "Şimdi".to_owned(),
        60..3600 => format!("{} dk önce", seconds / 60),
        3600..86400 => format!("{} sa önce", seconds / 3600),
        _ => format!("{} gün önce", seconds / 86400),
    }
}

pub fn caption(entry: &Entry) -> String {
    match &*entry.content {
        Content::Text { plain, .. } => {
            let text: String = plain.trim_start().chars().take(130).collect();
            text.split_whitespace().collect::<Vec<_>>().join(" ")
        }
        Content::Image { data, png } => format!(
            "{} görseli  ·  {}",
            if *png { "PNG" } else { "TIFF" },
            size_label(data.len())
        ),
        Content::Files(urls) => {
            if let [url] = urls.as_slice() {
                url.rsplit('/')
                    .find(|part| !part.is_empty())
                    .unwrap_or("Dosya")
                    .replace("%20", " ")
            } else {
                format!("{} dosya", urls.len())
            }
        }
    }
}
