//! Parse a query once before visiting entries. Terms borrow the folded input.
//! The host resolves civil dates once per term. Ages use elapsed seconds.

use super::{Filter, search::hex_rgb};
use crate::Calendar;
use std::ops::Range;

const DAY: u64 = 86_400;

pub(super) enum Term<'a> {
    Word(&'a str),
    Body(&'a str),
    Extension(&'a str),
    App(&'a str),
    Board(&'a str),
    Label(&'a str),
    Kind(Filter),
    Color(Option<[u8; 3]>),
    Rich,
    Since(u64),
    Day(Range<u64>),
    RelativeDay(Range<u64>),
    Invalid,
}

pub(super) struct Clause<'a> {
    pub term: Term<'a>,
    pub exclude: bool,
}

impl Clause<'_> {
    /// Prefer constant-time checks first. A failed metadata filter should
    /// spare the cost of indexing a large paste even when the word came first.
    fn cost(&self) -> u8 {
        match self.term {
            Term::Invalid => 0,
            Term::App(_) | Term::Board(_) | Term::Label(_) => 2,
            Term::Word(_) | Term::Body(_) | Term::Extension(_) => 3,
            _ => 1,
        }
    }
}

fn kind(value: &str) -> Option<Filter> {
    Some(match value {
        "metin" | "text" => Filter::Text,
        "link" | "links" | "url" | "baglanti" => Filter::Links,
        "kod" | "code" => Filter::Code,
        "image" | "images" | "gorsel" | "resim" => Filter::Images,
        "file" | "files" | "dosya" => Filter::Files,
        "pin" | "pinned" | "sabit" => Filter::Pinned,
        _ => return None,
    })
}

fn age_seconds(value: &str) -> Option<u64> {
    let split = value.bytes().take_while(u8::is_ascii_digit).count();
    let (number, unit) = value.split_at(split);
    let seconds = match unit {
        "m" | "dk" | "dakika" => 60,
        "h" | "sa" | "saat" => 3600,
        "" | "d" | "g" | "gun" => DAY,
        "w" | "hf" | "hafta" => 7 * DAY,
        _ => return None,
    };
    number.parse::<u64>().ok()?.checked_mul(seconds)
}

fn term(token: &str, now: u64, calendar: Calendar) -> Term<'_> {
    let Some((key, value)) = token.split_once(':') else {
        return Term::Word(token.trim_matches(crate::SEARCH_QUOTES));
    };
    let value = value.trim_matches(crate::SEARCH_QUOTES);
    if value.is_empty() {
        return Term::Word(token);
    }
    match key {
        "icerik" | "content" => Term::Body(value),
        "uzanti" | "ext" => {
            let extension = value.strip_prefix('.').unwrap_or(value);
            if extension.is_empty() || extension.contains('/') {
                Term::Invalid
            } else {
                Term::Extension(extension)
            }
        }
        "renk" | "color" => hex_rgb(value).map_or(Term::Invalid, |rgb| Term::Color(Some(rgb))),
        "app" | "source" | "uygulama" | "kaynak" => Term::App(value),
        "pano" | "board" => Term::Board(value),
        "ad" | "etiket" | "label" => Term::Label(value),
        "tur" | "tip" | "type" => match value {
            "renk" | "color" => Term::Color(None),
            "bicimli" | "rich" => Term::Rich,
            _ => kind(value).map_or(Term::Invalid, Term::Kind),
        },
        "son" | "yas" | "age" => age_seconds(value).map_or(Term::Invalid, |seconds| {
            Term::Since(now.saturating_sub(seconds))
        }),
        "tarih" | "date" => calendar(value, now)
            .filter(|range| !range.is_empty())
            .map_or(Term::Invalid, |day| {
                // The host accepts ISO dates or relative names. Only the
                // latter change their meaning across local midnight.
                if value.starts_with(|c: char| c.is_ascii_digit()) {
                    Term::Day(day)
                } else {
                    Term::RelativeDay(day)
                }
            }),
        // A URL, code fragment, or quoted literal may contain colons.
        _ => Term::Word(token.trim_matches(crate::SEARCH_QUOTES)),
    }
}

pub(super) fn parse(query: &str, now: u64, calendar: Calendar) -> Vec<Clause<'_>> {
    let mut clauses: Vec<_> = crate::search_tokens(query)
        .filter_map(|s| {
            // Preserve literal negative numbers and long command-line flags.
            let excluded = s.strip_prefix('-').filter(|rest| {
                !rest.is_empty()
                    && !rest.starts_with('-')
                    && !rest.starts_with(|c: char| c.is_ascii_digit())
            });
            let term = term(excluded.unwrap_or(s), now, calendar);
            (!matches!(term, Term::Word(""))).then_some(Clause {
                term,
                exclude: excluded.is_some(),
            })
        })
        .collect();
    clauses.sort_by_key(Clause::cost);
    clauses
}
