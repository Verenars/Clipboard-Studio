//! Stable ranking for suggestions from the foreground application.
use clipboard_core::{Filter, History};

/// Words in application names, by the content usually pasted into them.
/// Browsers precede image tools for "Safari Technology Preview".
const APPS: [(Filter, &[&str]); 4] = [
    (
        Filter::Code,
        &[
            "alacritty",
            "bbedit",
            "clion",
            "code",
            "cursor",
            "emacs",
            "ghostty",
            "goland",
            "intellij",
            "iterm",
            "iterm2",
            "kitty",
            "macvim",
            "nova",
            "phpstorm",
            "pycharm",
            "rustrover",
            "sublime",
            "terminal",
            "vscodium",
            "warp",
            "webstorm",
            "wezterm",
            "windsurf",
            "xcode",
            "zed",
        ],
    ),
    (Filter::Files, &["finder", "dosyalar"]),
    (
        Filter::Links,
        &[
            "arc", "brave", "browser", "chrome", "chromium", "edge", "firefox", "mail", "opera",
            "orion", "outlook", "safari", "vivaldi",
        ],
    ),
    (
        Filter::Images,
        &[
            "canva",
            "designer",
            "figma",
            "fotoğraflar",
            "illustrator",
            "keynote",
            "lightroom",
            "photo",
            "photos",
            "photoshop",
            "pixelmator",
            "preview",
            "sketch",
            "önizleme",
        ],
    ),
];

/// Match whole words, so that "Research" is not taken for Arc.
fn preferred(app: &str) -> Filter {
    APPS.iter()
        .find(|(_, names)| {
            app.split(|c: char| !c.is_alphanumeric())
                .any(|word| names.contains(&word))
        })
        .map_or(Filter::Text, |(filter, _)| *filter)
}

/// Stable, local suggestions. Only the previous application name and the
/// already available clip metadata are used. No screen capture or AX reads.
pub(super) fn rank(ids: &mut [u64], history: &History, app: &str) {
    let app = app.to_lowercase();
    let preferred = preferred(&app);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_names_match_by_whole_words() {
        for (app, filter) in [
            ("Visual Studio Code", Filter::Code),
            ("iTerm2", Filter::Code),
            ("Finder", Filter::Files),
            ("Safari Technology Preview", Filter::Links),
            ("Microsoft Edge", Filter::Links),
            ("Adobe Photoshop 2026", Filter::Images),
            ("Önizleme", Filter::Images),
            ("Fotoğraflar", Filter::Images),
            ("ResearchGate", Filter::Text),
            ("Knowledge Base", Filter::Text),
            ("Notlar", Filter::Text),
        ] {
            assert_eq!(preferred(&app.to_lowercase()), filter, "{app}");
        }
    }
}
