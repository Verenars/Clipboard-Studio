//! Recognize published credential formats before a clip reaches the history.
//!
//! Pasteboard confidentiality markers are handled earlier, without reading any
//! data. This secondary check is not a general password detector: it knows a
//! list of prefixes, the shortest token that uses each one and its alphabet.
//! Requiring a complete body keeps names such as `npm_config_user_agent`.

/// Characters allowed after a prefix.
#[derive(Clone, Copy)]
enum Body {
    Hex,
    Alphanumeric,
    /// Letters, digits, `_` and `-`.
    Word,
    /// Uppercase groups separated by hyphens.
    Grouped,
    /// `Word` and the separators of a host name or path.
    Path,
}

impl Body {
    fn accepts(self, byte: u8) -> bool {
        match self {
            Self::Hex => byte.is_ascii_hexdigit(),
            Self::Alphanumeric => byte.is_ascii_alphanumeric(),
            Self::Word => byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'),
            Self::Grouped => byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-',
            Self::Path => Self::Word.accepts(byte) || matches!(byte, b'.' | b'/'),
        }
    }
}

use Body::{Alphanumeric, Grouped, Hex, Path, Word};

/// Shorter runs are never credentials in any of the formats below.
const MIN_TOKEN: usize = 20;

/// Prefix, minimum number of characters after it, and their alphabet.
const FORMATS: [(&str, usize, Body); 58] = [
    // AI services
    ("sk-", 17, Word),
    ("hf_", 34, Alphanumeric),
    ("api_org_", 34, Alphanumeric),
    ("pplx-", 48, Alphanumeric),
    // GitHub and GitLab
    ("ghp_", 16, Word),
    ("gho_", 16, Word),
    ("ghs_", 16, Word),
    ("ghu_", 16, Word),
    ("ghr_", 16, Word),
    ("github_pat_", 9, Word),
    ("glpat-", 20, Word),
    ("gldt-", 20, Word),
    ("glrt-", 20, Word),
    ("glcbt-", 22, Word),
    ("glptt-", 40, Hex),
    // Slack
    ("xoxa-", 15, Word),
    ("xoxb-", 15, Word),
    ("xoxe-", 15, Word),
    ("xoxo-", 15, Word),
    ("xoxp-", 15, Word),
    ("xoxr-", 15, Word),
    ("xoxs-", 15, Word),
    ("xoxe.xox", 20, Word),
    ("xapp-", 15, Word),
    ("hooks.slack.com/services/", 40, Path),
    ("hooks.slack.com/triggers/", 40, Path),
    ("hooks.slack.com/workflows/", 40, Path),
    // Payments and commerce
    ("sk_live_", 12, Alphanumeric),
    ("sk_prod_", 12, Alphanumeric),
    ("sk_test_", 12, Alphanumeric),
    ("rk_live_", 12, Alphanumeric),
    ("rk_prod_", 12, Alphanumeric),
    ("rk_test_", 12, Alphanumeric),
    ("sq0atp-", 22, Word),
    ("shpat_", 32, Hex),
    ("shpca_", 32, Hex),
    ("shppa_", 32, Hex),
    ("shpss_", 32, Hex),
    // Cloud, deployment and package registries
    ("AIza", 16, Word),
    ("doo_v1_", 64, Hex),
    ("dop_v1_", 64, Hex),
    ("dor_v1_", 64, Hex),
    ("dapi", 32, Hex),
    ("dp.pt.", 43, Alphanumeric),
    ("HRKU-AA", 58, Word),
    ("hvb.", 90, Word),
    ("hvs.", 90, Word),
    ("npm_", 36, Alphanumeric),
    ("pul-", 40, Hex),
    ("pypi-AgEIcHlwaS5vcmc", 50, Word),
    ("rubygems_", 48, Hex),
    // Other services and password managers
    ("SG.", 66, Path),
    ("PMAK-", 59, Word),
    ("lin_api_", 40, Alphanumeric),
    ("ntn_", 46, Alphanumeric),
    ("ops_eyJ", 40, Alphanumeric),
    ("AGE-SECRET-KEY-1", 58, Grouped),
    ("A3-", 35, Grouped),
];

/// An AWS access key ID is exactly 20 characters of uppercase Base32.
fn aws_key_id(token: &[u8]) -> bool {
    token.len() == MIN_TOKEN
        && matches!(&token[..4], b"AKIA" | b"ASIA" | b"ABIA" | b"ACCA")
        && token[4..]
            .iter()
            .all(|byte| byte.is_ascii_uppercase() || matches!(byte, b'2'..=b'7'))
}

fn credential(token: &[u8]) -> bool {
    aws_key_id(token)
        || FORMATS.iter().any(|(prefix, length, body)| {
            token
                .strip_prefix(prefix.as_bytes())
                .and_then(|rest| rest.get(..*length))
                .is_some_and(|rest| rest.iter().all(|byte| body.accepts(*byte)))
        })
}

/// Tokens end at quotes, brackets, `=`, `:`, `@` and any other character that
/// is not part of a host name or path. A prefix in the middle of a word or a
/// path component is ordinary text, but a token directly after `//` is not:
/// clone URLs often carry one in place of a user name.
pub(super) fn sensitive(text: &str) -> bool {
    text.contains("PRIVATE KEY-----")
        || text.contains("PGP PRIVATE KEY BLOCK-----")
        || text
            .as_bytes()
            .split(|byte| !Path.accepts(*byte))
            .filter(|run| run.len() >= MIN_TOKEN)
            .any(|run| {
                let start = run
                    .iter()
                    .position(|byte| !matches!(byte, b'/' | b'.'))
                    .unwrap_or(run.len());
                let end = run
                    .iter()
                    .rposition(|byte| !matches!(byte, b'/' | b'.'))
                    .map_or(start, |last| last + 1);
                credential(&run[start..end])
            })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build samples at run time. No literal in this file resembles a token.
    fn samples() -> Vec<String> {
        let mut samples: Vec<_> = FORMATS
            .iter()
            .map(|(prefix, length, body)| {
                let filler = match body {
                    Hex => "0a",
                    Alphanumeric | Word | Path => "a7Z",
                    Grouped => "Q7",
                };
                let tail: String = filler.chars().cycle().take(*length).collect();
                format!("{prefix}{tail}")
            })
            .collect();
        for prefix in ["AKIA", "ASIA", "ABIA", "ACCA"] {
            samples.push(format!("{prefix}{}", "QZ27".repeat(4)));
        }
        samples
    }

    #[test]
    fn complete_tokens_are_found_in_code_links_and_prose() {
        for token in samples() {
            for text in [
                token.clone(),
                format!("export TOKEN='{token}'"),
                format!("anahtar: {token}."),
                format!("(`{token}`)"),
                format!("https://{token}@git.example.org/a/b.git"),
                format!("https://user:{token}@git.example.org/a/b.git"),
                format!("https://example.org/?key={token}&x=1"),
                format!("Ağ şifresi değil,{token};son"),
            ] {
                assert!(sensitive(&text), "{text}");
            }
        }
    }

    #[test]
    fn incomplete_tokens_and_ordinary_names_are_kept() {
        for token in samples() {
            let short = &token[..token.len() - 1];
            assert!(!sensitive(short), "{short}");
            // A longer word that merely contains the prefix is not a token.
            assert!(!sensitive(&format!("ek{token}")), "{token}");
        }
        for text in [
            "npm_config_user_agent=yarn/4 npm_lifecycle_event",
            "hf_hub_download_and_cache_every_file_locally()",
            "docs/sk-localization-guidelines-for-writers",
            "task-management-tools-and-dashboards",
            "shpat_not_a_hexadecimal_access_token_at_all",
            "ASIAPACIFICREGIONALSALESREPORT",
            "SG. ve MG. kısaltmaları tabloda açıklanır",
            "https://hooks.slack.com/services/",
            "TR330006100519786457841326",
        ] {
            assert!(!sensitive(text), "{text}");
        }
    }
}
