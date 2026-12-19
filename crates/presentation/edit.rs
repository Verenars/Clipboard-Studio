//! Plain text transformations. The caller owns the selection and undo history.

/// Transform a selection without mutating the original card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextEdit {
    Trim,
    SingleLine,
    Lowercase,
    Uppercase,
    CleanUrl,
    UniqueLines,
}

impl TextEdit {
    /// Turkish casing is deliberate. Returns None only when more than 50,000
    /// distinct lines would be retained for deduplication.
    pub fn apply(self, value: &str) -> Option<String> {
        Some(match self {
            Self::Trim => value.trim().to_owned(),
            Self::SingleLine => {
                let mut output = String::with_capacity(value.len());
                for word in value.split_whitespace() {
                    if !output.is_empty() {
                        output.push(' ');
                    }
                    output.push_str(word);
                }
                output
            }
            Self::Lowercase => value.replace('I', "ı").replace('İ', "i").to_lowercase(),
            Self::Uppercase => value.replace('i', "İ").to_uppercase(),
            Self::CleanUrl => clean_url(value),
            Self::UniqueLines => return unique_lines(value),
        })
    }
}

/// Compare line contents, preserve the exact order, endings and whitespace of
/// the first occurrence. Bound the set even for a pasted multi-megabyte list.
fn unique_lines(value: &str) -> Option<String> {
    let mut seen = std::collections::HashSet::new();
    let mut output = String::with_capacity(value.len());
    for line in value.split_inclusive('\n') {
        if seen.insert(line.trim_end_matches(['\r', '\n'])) {
            if seen.len() > 50_000 {
                return None;
            }
            output.push_str(line);
        }
    }
    if !value.ends_with('\n') && output.ends_with('\n') {
        output.pop();
        if output.ends_with('\r') {
            output.pop();
        }
    }
    Some(output)
}

fn clean_url(input: &str) -> String {
    let value = input.trim();
    if !value.split_once("://").is_some_and(|(scheme, rest)| {
        (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
            && !rest.is_empty()
            && !rest.starts_with(['?', '#', '/'])
    }) || value.contains(char::is_whitespace)
    {
        return input.to_owned();
    }
    let (url, fragment) = value.split_at(value.find('#').unwrap_or(value.len()));
    let Some((base, query)) = url.split_once('?') else {
        return input.to_owned();
    };
    if query.split('&').any(|part| {
        part.split_once('=').is_some_and(|(name, _)| {
            matches!(
                name.to_ascii_lowercase().as_str(),
                "x-amz-signature" | "x-goog-signature" | "signature" | "sig"
            )
        })
    }) {
        return input.to_owned();
    }
    let cleaned = query
        .split('&')
        .filter(|part| {
            let name = part
                .split('=')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            !name.starts_with("utm_")
                && !matches!(
                    name.as_str(),
                    "fbclid"
                        | "gclid"
                        | "msclkid"
                        | "mc_eid"
                        | "mc_cid"
                        | "igshid"
                        | "dclid"
                        | "gbraid"
                        | "wbraid"
                        | "ttclid"
                        | "twclid"
                )
        })
        .collect::<Vec<_>>()
        .join("&");
    if cleaned == query {
        return input.to_owned();
    }
    let start = input.len() - input.trim_start().len();
    let mut output = String::with_capacity(input.len());
    output.push_str(&input[..start]);
    output.push_str(base);
    if !cleaned.is_empty() {
        output.push('?');
        output.push_str(&cleaned);
    }
    output.push_str(fragment);
    output.push_str(&input[start + value.len()..]);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_case_keeps_dotted_and_dotless_pairs() {
        assert_eq!(
            TextEdit::Uppercase.apply("izmir ışık").as_deref(),
            Some("İZMİR IŞIK")
        );
        assert_eq!(
            TextEdit::Lowercase.apply("İZMİR IŞIK").as_deref(),
            Some("izmir ışık")
        );
    }

    #[test]
    fn trim_and_single_line_respect_unicode_word_boundaries() {
        let text = "\tÇay\u{a0}\r\n🍵  ";
        assert_eq!(
            TextEdit::Trim.apply(text).as_deref(),
            Some("Çay\u{a0}\r\n🍵")
        );
        assert_eq!(TextEdit::SingleLine.apply(text).as_deref(), Some("Çay 🍵"));
    }

    #[test]
    fn line_limit_counts_distinct_lines_only() {
        use std::fmt::Write;
        let mut lines = String::new();
        for number in 0..50_000 {
            let _ = writeln!(lines, "{number}");
        }
        let length = lines.len();
        lines.push_str("42\n");
        assert_eq!(
            TextEdit::UniqueLines.apply(&lines).as_deref(),
            Some(&lines[..length])
        );
        lines.push_str("50000\n");
        assert!(TextEdit::UniqueLines.apply(&lines).is_none());
    }

    #[test]
    fn unique_lines_keep_unicode_whitespace_and_endings() {
        assert_eq!(
            unique_lines("İzmir\r\nAnkara\r\nİzmir").as_deref(),
            Some("İzmir\r\nAnkara")
        );
        assert_eq!(
            unique_lines("🍀\n🍀\n  a\na\n").as_deref(),
            Some("🍀\n  a\na\n")
        );
        assert_eq!(unique_lines("").as_deref(), Some(""));
    }
    #[test]
    fn url_cleanup_preserves_outer_whitespace_and_literal_text() {
        assert_eq!(
            clean_url(" https://a.test/?gclid=1\n"),
            " https://a.test/\n"
        );
        assert_eq!(
            clean_url("\u{a0}https://a.test/?utm_source=x&x=y#ş\r\n"),
            "\u{a0}https://a.test/?x=y#ş\r\n"
        );
        for input in [
            "  https://a.test/?sig=9&gclid=1 ",
            " https://a.test/ a?utm_source=q ",
            " \r\n",
        ] {
            assert_eq!(clean_url(input), input);
        }
    }

    #[test]
    fn signed_urls_are_preserved() {
        let url = "https://x.test/?X-Amz-Signature=example&utm_medium=link";
        assert_eq!(clean_url(url), url);
        assert_eq!(
            clean_url("HTTPS://x.test/?ttclid=123&item=4#page"),
            "HTTPS://x.test/?item=4#page"
        );
        assert_eq!(clean_url("https://x.test/?"), "https://x.test/?");
    }
    #[test]
    fn links_keep_meaningful_query_and_anchor() {
        assert_eq!(
            clean_url("https://a.test/x?q=a%20b&utm_source=x#y"),
            "https://a.test/x?q=a%20b#y"
        );
        assert_eq!(clean_url("https://a.test/?gclid=123"), "https://a.test/");
        assert_eq!(clean_url("metin?fbclid=123"), "metin?fbclid=123");
    }
}
