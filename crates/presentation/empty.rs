//! Explain a shelf without cards by its most specific cause.
use crate::Browse;
use clipboard_core::Filter;

/// Whether new copies can reach the history, and why not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recording {
    Active,
    Paused,
    /// macOS would ask before every read, or denies them all.
    NoPermission,
    /// The existing archive cannot be read. It stays untouched and recording
    /// is paused until the user decides to continue in memory.
    ArchiveUnreadable,
}

/// Heading and detail. A search or category that the user just chose explains
/// an empty result better than a paused recording does.
pub fn empty_message(
    b: &Browse,
    recording: Recording,
    direct: bool,
) -> (&'static str, &'static str) {
    if b.queuing {
        return (
            "Yapıştırma sırası boş",
            "Geçmiş’te kartları seçip ⇧⌘C ile sıraya ekleyin.",
        );
    }
    if !b.query.is_empty() {
        return (
            "Eşleşme bulunamadı",
            "Aramayı kısaltın veya başka bir içerik türü seçin.",
        );
    }
    match (b.filter, recording) {
        (Filter::Pinned, _) => (
            "Sabitlenenler burada",
            "Bir kartın iğnesine tıklayın veya ⌘P tuşlarına basın.",
        ),
        (Filter::All, Recording::ArchiveUnreadable) => (
            "Arşiv okunamadı",
            "Dosyalarınız korunuyor. Ayarlar’dan yeni arşiv başlatın veya ⌘T ile yalnızca bellekte devam edin.",
        ),
        (Filter::All, Recording::Paused) => (
            "Kayıt duraklatıldı",
            "Sağ üstteki oynat düğmesiyle kayda devam edin.",
        ),
        (Filter::All, Recording::NoPermission) => (
            "Pano izni gerekiyor",
            "Sistem Ayarları’nda Clipboard Studio için diğer uygulamalardan yapıştırmaya izin verin.",
        ),
        (Filter::All, Recording::Active) => (
            "Clipboard Studio",
            if direct {
                "⌘C ile kopyalayın. Yapıştırmak için karta tıklayın, önizlemek için Boşluk’a basın."
            } else {
                "⌘C ile kopyalayın. Kartı seçip ↩ ile kullanın, Boşluk ile önizleyin."
            },
        ),
        _ => (
            "Bu türde kayıt yok",
            "Tüm kartları görmek için Geçmiş’i seçin.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATES: [Recording; 4] = [
        Recording::Active,
        Recording::Paused,
        Recording::NoPermission,
        Recording::ArchiveUnreadable,
    ];

    #[test]
    fn a_chosen_view_explains_itself_even_while_recording_is_stopped() {
        for recording in STATES {
            let mut b = Browse::default();
            let heading = |b: &Browse| empty_message(b, recording, false).0;
            b.filter = Filter::Pinned;
            assert_eq!(heading(&b), "Sabitlenenler burada");
            b.filter = Filter::Code;
            assert_eq!(heading(&b), "Bu türde kayıt yok");
            b.query = "rapor".into();
            assert_eq!(heading(&b), "Eşleşme bulunamadı");
            b.queuing = true;
            assert_eq!(heading(&b), "Yapıştırma sırası boş");
        }
    }

    #[test]
    fn an_empty_history_names_what_stops_recording() {
        let b = Browse::default();
        let headings = STATES.map(|state| empty_message(&b, state, true).0);
        assert_eq!(
            headings,
            [
                "Clipboard Studio",
                "Kayıt duraklatıldı",
                "Pano izni gerekiyor",
                "Arşiv okunamadı"
            ]
        );
    }
}
