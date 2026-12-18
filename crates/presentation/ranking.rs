//! Stable ranking for suggestions from the foreground application.
use clipboard_core::{Filter, History};
/// Stable, local suggestions. Only the previous application name and the
/// already available clip metadata are used. No screen capture or AX reads.
pub(super) fn rank(ids: &mut [u64], history: &History, app: &str) {
    let app = app.to_lowercase();
    let wants = |names: &[&str]| names.iter().any(|needle| app.contains(needle));
    let preferred = if wants(&[
        "terminal",
        "code",
        "xcode",
        "zed",
        "iterm",
        "warp",
        "cursor",
        "rustrover",
    ]) {
        Filter::Code
    } else if wants(&["finder", "dosyalar"]) {
        Filter::Files
    } else if wants(&[
        "photos",
        "photo",
        "önizleme",
        "preview",
        "figma",
        "designer",
        "keynote",
        "pixelmator",
        "sketch",
    ]) {
        Filter::Images
    } else if wants(&[
        "safari", "arc", "firefox", "chrome", "edge", "browser", "mail",
    ]) {
        Filter::Links
    } else {
        Filter::Text
    };
    // Search emits IDs in history order. Partition into eight stable buckets
    // instead of allocating a score map and sorting all clips for every keystroke.
    let mut groups: [Vec<u64>; 8] = std::array::from_fn(|_| Vec::new());
    let mut next = 0;
    // Several clips commonly share a source. Borrow its name for this
    // pass only, retaining Unicode lowercase semantics without per-row copies.
    let mut last_unicode = None;
    for entry in history.items() {
        let Some(id) = ids.get(next) else { break };
        if *id != entry.id {
            continue;
        }
        let same_source = if entry.source.is_ascii() {
            entry.source.eq_ignore_ascii_case(&app)
        } else if let Some((name, matched)) = last_unicode
            && name == entry.source.as_str()
        {
            matched
        } else {
            let matched = entry.source.to_lowercase() == app;
            last_unicode = Some((entry.source.as_str(), matched));
            matched
        };
        let score = 4 * usize::from(entry.kind() == preferred)
            + 2 * usize::from(same_source)
            + usize::from(entry.pinned);
        groups[score].push(entry.id);
        next += 1;
    }
    if next == ids.len() {
        let mut start = 0;
        for group in groups.iter().rev() {
            ids[start..start + group.len()].copy_from_slice(group);
            start += group.len();
        }
    }
}
