//! Local file path validation and URL representations shared with drag sessions.

use objc2::rc::Retained;
use objc2_foundation::{NSString, NSURL, ns_string};

pub(super) fn file_path(value: &str) -> Option<Retained<NSString>> {
    // Never silently drop a remote authority, query or fragment when pasting
    // a local path. Parsing a file URL does not touch the file system.
    let path = value
        .strip_prefix("file:///")
        .or_else(|| value.strip_prefix("file://localhost/"))?;
    if path.starts_with('/') || path.contains(['?', '#', '\0']) || path.contains("%00") {
        return None;
    }
    let url = NSURL::URLWithString(&NSString::from_str(value))?;
    if !url.isFileURL() {
        return None;
    }
    url.path()
        .filter(|path| path.hasPrefix(ns_string!("/")) && !path.hasPrefix(ns_string!("//")))
}

/// Promote only safe link schemes, never arbitrary text or file paths.
/// Keep the original plain text untouched, including surrounding whitespace.
pub(super) fn link(plain: &str) -> Option<Retained<NSString>> {
    if plain.len() > 8192 {
        return None;
    }
    let text = plain.trim();
    let (scheme, rest) = text.split_once(':')?;
    let web = scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http");
    if !(web && rest.starts_with("//") || scheme.eq_ignore_ascii_case("mailto") && !rest.is_empty())
        || text.contains(char::is_whitespace)
        || text.contains(char::is_control)
        || text
            .as_bytes()
            .windows(3)
            .any(|p| matches!(p, b"%00" | b"%0a" | b"%0A" | b"%0D" | b"%0d"))
    {
        return None;
    }
    let url = NSURL::URLWithString(&NSString::from_str(text))?;
    if url.user().is_some() || url.password().is_some() || (web && url.host()?.is_empty()) {
        return None;
    }
    url.absoluteString()
}
