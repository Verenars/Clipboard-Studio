//! Workloads for --check-idle. Uses an isolated AppKit pasteboard without
//! opening storage or competing with registered shortcuts.
use clipboard_core::{Content, Filter, History};
use clipboard_macos::Pasteboard;

pub(crate) fn populate(board: &mut Pasteboard, history: &mut History) -> Result<(), String> {
    if board.private_board().is_none() {
        return Err("Kıyaslama için ayrı pano gerekiyor.".into());
    }
    match std::env::var("CS_SCENARIO").as_deref() {
        Ok("empty") => {}
        Ok("paused") => history.settings.paused = true,
        Ok("indexed") => {
            // Sixteen MiB of searchable text whose NFC spelling is stable
            // under case and accent folding. U+2022 makes this non-ASCII.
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
                    .map_err(|error| format!("Kart eklenemedi. {error}"))?;
            }
            if history
                .search_with_calendar(
                    "içerik:studio app:notlar",
                    Filter::All,
                    "",
                    clipboard_macos::calendar::day,
                )
                .len()
                != 500
            {
                return Err("Arama sonucu eksik".into());
            }
        }
        _ => return Err("CS_SCENARIO = empty, paused, indexed".into()),
    }
    Ok(())
}
