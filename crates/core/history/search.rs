//! Search normalization and conservative, local classification heuristics.

use super::{
    Content, Entry, Filter, History, epoch_seconds,
    query::{self, Term},
};
use crate::Calendar;
use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};
use unicode_normalization::char::{decompose_canonical, is_combining_mark};

/// Treat 'İ', 'I', 'i' and 'ı' alike and strip accents in the search index
/// only. The original text, including spacing, always remains byte-exact.
pub(super) fn fold(input: &str) -> String {
    if input.is_ascii() {
        return input.to_ascii_lowercase();
    }
    let mut output = String::with_capacity(input.len());
    fold_into(&mut output, input);
    output
}

fn fold_into(output: &mut String, input: &str) {
    for ch in input.chars() {
        if ch.is_ascii() {
            output.push(ch.to_ascii_lowercase());
        } else {
            fold_non_ascii(ch, |out| output.push(out));
        }
    }
}

fn fold_non_ascii(ch: char, mut emit: impl FnMut(char)) {
    // Canonical ordering of accent marks is immaterial because all are
    // removed. Avoid a full NFD iterator for mixed Turkish and ASCII text.
    match ch {
        'İ' | 'ı' => emit('i'),
        'Ş' | 'ş' => emit('s'),
        'Ç' | 'ç' => emit('c'),
        'Ö' | 'ö' => emit('o'),
        'Ü' | 'ü' => emit('u'),
        'Ğ' | 'ğ' => emit('g'),
        // The scalar fallback also handles the tail and any changed body.
        // These ranges are invariant under canonical folding and lowercasing.
        '\u{80}'..='\u{bf}'
        | '\u{2002}'..='\u{20bf}'
        | '\u{4000}'..='\u{9fff}'
        | '\u{1f000}'..='\u{1ffff}' => emit(ch),
        _ => decompose_canonical(ch, |component| {
            if !is_combining_mark(component) {
                component.to_lowercase().for_each(&mut emit);
            }
        }),
    }
}

pub(super) fn hex_rgb(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if !matches!(hex.len(), 3 | 6) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let rgb = u32::from_str_radix(hex, 16).ok()?;
    let channel = |component: u32| {
        if hex.len() == 3 {
            (((rgb >> (4 * component)) & 15) * 17) as u8
        } else {
            (rgb >> (8 * component)) as u8
        }
    };
    Some([channel(2), channel(1), channel(0)])
}

fn is_web_link(text: &str) -> bool {
    ["https://", "http://", "www.", "mailto:"]
        .iter()
        .any(|prefix| {
            text.len() > prefix.len()
                && text
                    .get(..prefix.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
                && !text.contains(char::is_whitespace)
        })
}

fn is_code(text: &str) -> bool {
    // These never start an ordinary sentence.
    const PREFIXES: [&str; 17] = [
        "fn ",
        "pub fn ",
        "pub(crate) ",
        "impl ",
        "struct ",
        "func ",
        "enum ",
        "#include ",
        "#![",
        "#!/",
        "use std::",
        "<?php",
        "<!DOCTYPE ",
        "<html",
        "SELECT ",
        "INSERT INTO ",
        "CREATE TABLE ",
    ];
    // Bound classification work even for very large pastes.
    let sample = &text[..text.floor_char_boundary(4_096)];
    sample.lines().take(64).any(|line| {
        let line = line.trim();
        PREFIXES.iter().any(|prefix| line.starts_with(prefix))
            || line.contains(" => ")
            || line.ends_with(");")
            || line.ends_with(") {")
            || is_declaration(line)
    }) || (sample.starts_with(['{', '[']) && sample.contains("\":"))
}

/// One name, a parameter list and then no further prose.
fn is_signature(rest: &str) -> bool {
    let Some((name, parameters)) = rest.split_once('(') else {
        return false;
    };
    !name.trim_end().contains(' ')
        && parameters.rsplit_once(')').map_or_else(
            || parameters.is_empty() || parameters.ends_with(','),
            |(_, tail)| {
                let tail = tail.trim_start();
                tail.is_empty() || tail.starts_with(['{', ':', ';', '-'])
            },
        )
}

/// Keywords such as `var`, `let` or `class` also begin Turkish and English
/// sentences. Require the punctuation that a declaration cannot do without.
fn is_declaration(line: &str) -> bool {
    let Some((keyword, rest)) = line.split_once(' ') else {
        return false;
    };
    let one_word = !rest.contains(' ');
    let starts = |words: &[&str]| words.iter().any(|word| rest.starts_with(word));
    match keyword {
        "let" | "const" | "var" => rest.contains('=') || rest.ends_with(';') || starts(&["fn "]),
        "function" | "def" => is_signature(rest),
        "async" => starts(&["(", "fn ", "def ", "func ", "function", "move "]),
        "class" => rest.ends_with(['{', '}', ':', ';']),
        "import" => one_word || rest.contains(['"', '\'', ';', '{']) || rest.contains(" as "),
        "export" => rest.contains(['=', '{', '(', ';']) || starts(&["default "]),
        "package" => one_word,
        _ => false,
    }
}

pub(super) fn classify(content: &Content) -> (Filter, Option<[u8; 3]>) {
    match content {
        Content::Files(_) => (Filter::Files, None),
        Content::Image { .. } => (Filter::Images, None),
        Content::Text { plain, .. } => {
            let text = plain.trim();
            if let Some(rgb) = hex_rgb(text) {
                (Filter::Text, Some(rgb))
            } else if is_web_link(text) {
                (Filter::Links, None)
            } else if is_code(text) {
                (Filter::Code, None)
            } else {
                (Filter::Text, None)
            }
        }
    }
}

/// Decode percent escapes in file URLs for search. '+' is a literal file-name
/// character in a URL path. Keep the original URL for the next paste.
fn decoded_url(url: &str) -> Cow<'_, str> {
    if !url.contains('%') {
        return Cow::Borrowed(url);
    }
    let mut out = Vec::with_capacity(url.len());
    let mut bytes = url.as_bytes();
    while let Some((&byte, tail)) = bytes.split_first() {
        if byte == b'%'
            && let Some(hex) = tail.get(..2)
            && hex.iter().all(u8::is_ascii_hexdigit)
            && let Ok(digits) = std::str::from_utf8(hex)
            && let Ok(value) = u8::from_str_radix(digits, 16)
        {
            out.push(value);
            bytes = &tail[2..];
        } else {
            out.push(byte);
            bytes = tail;
        }
    }
    Cow::Owned(
        String::from_utf8(out)
            .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned()),
    )
}

/// Keep body normalization independent from the smaller, editable fields.
/// A metadata-only query never allocates an index for a multi-megabyte paste.
#[derive(Default)]
pub(super) struct Index {
    pub(super) body: OnceLock<Option<Box<str>>>,
    fields: OnceLock<Fields>,
}

/// Fold the three short fields into one allocation. Store their UTF-8 boundaries
/// explicitly so phrases cannot match across a source, label or board boundary.
struct Fields {
    folded: Box<str>,
    source_end: u32,
    label_end: u32,
}

impl Fields {
    fn new(entry: &Entry) -> Self {
        let mut folded =
            String::with_capacity(entry.source.len() + entry.label.len() + entry.board.len());
        fold_into(&mut folded, &entry.source);
        // These are byte offsets in bounded metadata, at most 1 KiB of source
        // and 120 label characters before Unicode decomposition.
        let source_end = folded.len() as u32;
        fold_into(&mut folded, &entry.label);
        let label_end = folded.len() as u32;
        fold_into(&mut folded, &entry.board);
        Self {
            folded: folded.into_boxed_str(),
            source_end,
            label_end,
        }
    }

    fn source(&self) -> &str {
        &self.folded[..self.source_end as usize]
    }

    fn label(&self) -> &str {
        &self.folded[self.source_end as usize..self.label_end as usize]
    }

    fn board_matches(&self, name: &str) -> bool {
        // Exact match of two already normalized UTF-8 strings.
        &self.folded.as_bytes()[self.label_end as usize..] == name.as_bytes()
    }
}

/// Check one position of a valid UTF-8 string. Continuation bytes need no
/// work: their lead byte decides the whole scalar. A false result proves
/// that normalization keeps the scalar, a true result requests a full check.
///
/// Skip Latin-1 symbols (C2), common punctuation and currency, ideographs
/// and pictographs. Exclude U+2000/2001 (canonical decompositions) and
/// combining marks. The conservative third-byte check skips fewer symbols
/// than strictly necessary to keep the operations uniform across a block.
#[inline]
fn may_change(byte: u8, second: u8, third: u8) -> bool {
    let punctuation = (byte == 0xe2) & (second <= 0x82) & (third >= 0x82);
    let ideograph = (0xe4..=0xe9).contains(&byte);
    let pictograph = (byte == 0xf0) & (second == 0x9f);
    byte.is_ascii_uppercase() | ((byte > 0xc2) & !(punctuation | ideograph | pictograph))
}

/// Skip an unchanged prefix of a mixed UTF-8 body without decoding every
/// scalar. Two bytes of lookahead let us check all 32 lead positions at
/// once. No slice is advanced beyond a possibly changed scalar.
fn unchanged_prefix(text: &str) -> usize {
    let mut bytes = text.as_bytes();
    if bytes.len() < 128 {
        return 0;
    }
    while let Some(block) = bytes.first_chunk::<34>() {
        let mut check = false;
        for i in 0..32 {
            check |= may_change(block[i], block[i + 1], block[i + 2]);
        }
        if check {
            break;
        }
        bytes = &bytes[32..];
    }
    // A block can end inside a scalar whose lead byte was already checked.
    text.ceil_char_boundary(text.len() - bytes.len())
}

/// An unchanged body already has a permanent backing allocation in Content.
/// Avoid retaining another copy for scripts without case or accent changes.
fn folded_body(plain: &str) -> Option<Box<str>> {
    if plain.is_ascii() {
        // Fixed-width reductions let the compiler compare a whole block at once.
        let (blocks, tail) = plain.as_bytes().as_chunks::<32>();
        let uppercase = blocks.iter().any(|bytes| {
            bytes
                .iter()
                .fold(false, |found, b| found | b.is_ascii_uppercase())
        }) || tail.iter().any(u8::is_ascii_uppercase);
        return uppercase.then(|| plain.to_ascii_lowercase().into_boxed_str());
    }
    // Find the first scalar changed, removed or expanded by folding. This
    // avoids building and comparing a full temporary copy of unchanged text.
    let prefix = unchanged_prefix(plain);
    let start = prefix
        + plain[prefix..].find(|ch: char| {
            if ch.is_ascii() {
                return ch.is_ascii_uppercase();
            }
            let mut expected = Some(ch);
            let mut different = false;
            fold_non_ascii(ch, |out| different |= expected.take() != Some(out));
            different || expected.is_some()
        })?;
    let mut folded = String::with_capacity(plain.len());
    folded.push_str(&plain[..start]);
    fold_into(&mut folded, &plain[start..]);
    Some(folded.into_boxed_str())
}

impl Entry {
    pub(super) fn metadata_changed(&mut self) {
        if let Some(index) = Arc::get_mut(&mut self.index) {
            index.fields.take();
        } else {
            // A save snapshot may still need the previous entry's fields.
            self.index = Arc::default();
        }
    }

    fn fields(&self) -> &Fields {
        self.index.fields.get_or_init(|| Fields::new(self))
    }

    fn body(&self) -> &str {
        let body = self.index.body.get_or_init(|| match &*self.content {
            Content::Text { plain, .. } => folded_body(plain),
            Content::Image { .. } => None,
            Content::Files(urls) => {
                let mut result = String::with_capacity(self.bytes + urls.len());
                for url in urls {
                    fold_into(&mut result, &decoded_url(url));
                    // A file name may contain newlines. NUL cannot be in a path.
                    result.push('\0');
                }
                Some(result.into_boxed_str())
            }
        });
        match (body, &*self.content) {
            (Some(folded), _) => folded,
            (None, Content::Text { plain, .. }) => plain,
            _ => "",
        }
    }

    fn matches_filter(&self, filter: Filter) -> bool {
        match filter {
            Filter::All => true,
            Filter::Pinned => self.pinned,
            Filter::Text => matches!(self.kind, Filter::Text | Filter::Links | Filter::Code),
            other => self.kind == other,
        }
    }

    fn matches_term(&self, term: &Term<'_>) -> bool {
        match *term {
            Term::Word(word) => {
                self.body().contains(word) || {
                    let fields = self.fields();
                    fields.source().contains(word) || fields.label().contains(word)
                }
            }
            Term::Body(word) => self.body().contains(word),
            Term::App(name) => self.fields().source().contains(name),
            Term::Label(name) => !self.label.is_empty() && self.fields().label().contains(name),
            Term::Board(name) => !self.board.is_empty() && self.fields().board_matches(name),
            Term::Kind(kind) => self.matches_filter(kind),
            Term::Rich => matches!(&*self.content, Content::Text { rich: Some(_), .. }),
            Term::Color(rgb) => self
                .rgb()
                .is_some_and(|color| rgb.is_none_or(|target| color == target)),
            Term::Extension(extension) => {
                self.kind == Filter::Files
                    && self.body().split_terminator('\0').any(|path| {
                        path.rsplit('/').next().is_some_and(|name| {
                            name.strip_suffix(extension)
                                .is_some_and(|prefix| prefix.len() > 1 && prefix.ends_with('.'))
                        })
                    })
            }
            Term::Since(start) => self.timestamp >= start,
            Term::Day(ref day) | Term::RelativeDay(ref day) => day.contains(&self.timestamp),
            Term::Invalid => false,
        }
    }
}

impl History {
    /// Whether the same history could yield different results as time passes.
    /// Use the search parser so exclusions, quoted phrases and aliases agree.
    pub fn query_tracks_time(query: &str, calendar: Calendar) -> bool {
        if !query.contains(':') {
            return false;
        }
        let folded = fold(query.trim());
        let clauses = query::parse(&folded, epoch_seconds(), calendar);
        // Invalid qualifiers sort first and make the entire query fail.
        !clauses
            .first()
            .is_some_and(|c| matches!(c.term, Term::Invalid))
            && clauses
                .iter()
                .any(|c| matches!(c.term, Term::Since(_) | Term::RelativeDay(_)))
    }

    /// Match all terms against the clip, label or source. Quotes keep phrases
    /// together and a leading minus excludes a phrase, word or qualifier.
    ///
    /// Examples: `app:Safari pano:"İş planı" tür:bağlantı son:7g -ad:taslak`,
    /// `tür:renk`, `renk:#abc`, `tür:biçimli`, `uzantı:pdf`, `içerik:"gün sonu"`.
    /// `son:` accepts minutes (dk/m), hours (sa/h), days (g/d) and weeks
    /// (hf/w). `tarih:2026-12-18`, `tarih:bugün` and `tarih:dün` use local days.
    /// English aliases include `app:`, `board:`, `type:`, `age:`, `label:`, `date:`,
    /// `content:`, `color:`, `ext:`, `type:rich` and `type:color`.
    ///
    /// An empty board hides every locked entry. For a specific board the
    /// caller must first ensure that it is unlocked or authenticated.
    /// The calendar is invoked only for date clauses, once per clause.
    pub fn search_with_calendar(
        &self,
        query: &str,
        filter: Filter,
        board: &str,
        calendar: Calendar,
    ) -> Vec<u64> {
        let query = query.trim();
        let locked = &self.settings.locked;
        if query.is_empty() && board.is_empty() && locked.is_empty() {
            if filter == Filter::All {
                return self.entries.iter().map(|entry| entry.id).collect();
            }
            let mut ids = Vec::with_capacity(self.entries.len());
            for entry in &self.entries {
                if entry.matches_filter(filter) {
                    ids.push(entry.id);
                }
            }
            return ids;
        }

        // Browsing a selected board needs no query parser or clock access.
        // The caller already checked membership and authorization above this layer.
        if query.is_empty() && !board.is_empty() {
            let mut ids = Vec::with_capacity(self.entries.len());
            for entry in &self.entries {
                if entry.board == board && entry.matches_filter(filter) {
                    ids.push(entry.id);
                }
            }
            return ids;
        }
        let folded = fold(query);
        let clauses = query::parse(&folded, epoch_seconds(), calendar);
        if clauses
            .first()
            .is_some_and(|c| matches!(c.term, Term::Invalid))
        {
            return Vec::new();
        }
        // Resolve the scope once per search on the common unrestricted path.
        // Never enter it for a selected board or when any board is protected.
        if filter == Filter::All && board.is_empty() && locked.is_empty() {
            let mut ids = Vec::with_capacity(self.entries.len());
            for entry in &self.entries {
                if clauses
                    .iter()
                    .all(|c| entry.matches_term(&c.term) != c.exclude)
                {
                    ids.push(entry.id);
                }
            }
            return ids;
        }
        // Small lock lists are cheaper to check directly. Build a set once
        // for larger lists, so a board per card cannot turn search quadratic.
        let hidden = (board.is_empty() && locked.len() > 8)
            .then(|| locked.iter().map(String::as_str).collect::<HashSet<_>>());
        let mut ids = Vec::with_capacity(self.entries.len());
        for entry in &self.entries {
            if !entry.matches_filter(filter) {
                continue;
            }
            if !board.is_empty() {
                if entry.board != board {
                    continue;
                }
            } else if !entry.board.is_empty()
                && !locked.is_empty()
                && hidden.as_ref().map_or_else(
                    || self.settings.protects(entry),
                    |set| set.contains(entry.board.as_str()),
                )
            {
                continue;
            }
            if clauses
                .iter()
                .all(|c| entry.matches_term(&c.term) != c.exclude)
            {
                ids.push(entry.id);
            }
        }
        ids
    }
}

#[cfg(test)]
mod body_tests {
    use super::{History, fold, folded_body};

    #[test]
    fn time_filters_follow_the_same_syntax_as_search() {
        let day = |value: &str, _: u64| {
            matches!(
                value,
                "bugun" | "dun" | "today" | "yesterday" | "2026-12-18"
            )
            .then_some(1..86_401)
        };
        for query in [
            "son:30dk",
            "-YAŞ:2sa",
            "app:Notlar -age:1w",
            "tarih:BUGÜN",
            "-tarih:dün",
            "date:“today”",
            "date:2026-12-18 -date:yesterday",
        ] {
            assert!(History::query_tracks_time(query, day), "{query}");
        }
        for query in [
            "",
            "notlar",
            "https://example.org",
            "son:",
            "yaş:1x",
            "tarih:2026-12-18",
            "date:invalid son:1dk",
            "“son:1dk notlar”",
            "içerik:\"notlar tarih:bugün\"",
        ] {
            assert!(!History::query_tracks_time(query, day), "{query}");
        }
    }

    #[test]
    fn skipped_utf8_never_changes_when_folded() {
        use unicode_normalization::char::{decompose_canonical, is_combining_mark};
        let mut expected = String::new();
        let mut folded = String::new();
        for ch in (128..=char::MAX as u32).filter_map(char::from_u32) {
            let mut utf8 = [0_u8; 4];
            ch.encode_utf8(&mut utf8);
            let fast = !super::may_change(utf8[0], utf8[1], utf8[2]);
            if !fast && !matches!(ch, '\u{2002}'..='\u{20bf}') {
                continue;
            }
            expected.clear();
            folded.clear();
            decompose_canonical(ch, |component| {
                if !is_combining_mark(component) {
                    expected.extend(component.to_lowercase());
                }
            });
            super::fold_non_ascii(ch, |out| folded.push(out));
            assert_eq!(folded, expected, "U+{:04X}", ch as u32);
            if fast {
                assert!(expected.chars().eq([ch]), "U+{:04X}", ch as u32);
            }
        }
    }

    #[test]
    fn block_edges_preserve_folded_text_and_borrowing() {
        for pad in 0..32 {
            for middle in [
                "©",
                "東京",
                "…",
                "📷",
                "…Ş",
                "京\u{301}",
                "📷A",
                "…A",
                "ı",
                "한",
                "Α",
                "\u{2000}",
                "\u{2001}",
                "\u{2002}",
                "\u{20d0}",
                "≠",
                "K",
                "Ї",
                "🎨İ",
            ] {
                let prefix = "a".repeat(128 + pad);
                for tail in ["", "abcdefghijklmnopqrst", "a–b—c東京 🌿ı"] {
                    let input = format!("{prefix}{middle}{tail}");
                    let expected = fold(&input);
                    assert_eq!(
                        folded_body(&input).as_deref(),
                        (expected != input).then_some(expected.as_str()),
                        "{input:?}"
                    );
                }
            }
        }
    }
}
