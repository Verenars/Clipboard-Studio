use super::*;

#[test]
fn metadata_limits_keep_whole_graphemes_within_archive_budgets() -> TestResult {
    let mut h = History::new();
    let id = insert(&mut h, "pano")?;
    for cluster in ["🇹🇷", "s\u{327}", "👩🏽‍💻", "❤️", "👨‍👩‍👧‍👦"]
    {
        for remaining in 1..=cluster.chars().count() {
            let name = |limit: usize| {
                let prefix = "a".repeat(limit - remaining);
                let expected = if remaining == cluster.chars().count() {
                    format!("{prefix}{cluster}")
                } else {
                    prefix.clone()
                };
                (format!("  {prefix}\t{cluster}x "), expected)
            };
            let (board, expected_board) = name(MAX_BOARD_CHARS);
            let (label, expected_label) = name(MAX_LABEL_CHARS);
            h.assign_board(id, &board);
            h.rename(id, &label);
            let entry = h.get(id).ok_or("entry")?;
            assert_eq!(entry.board, expected_board);
            assert_eq!(entry.label, expected_label);
        }
    }
    let archive = TempArchive::create()?;
    h.settings.persistent = true;
    h.save(&archive.index())?;
    let loaded = History::load(&archive.index())?;
    assert_eq!(loaded.items()[0].board, h.items()[0].board);
    assert_eq!(loaded.items()[0].label, h.items()[0].label);

    let oversized = format!("A q{}", "\u{301}".repeat(100_000));
    assert!(h.assign_board(id, &oversized));
    assert!(h.rename(id, &oversized));
    assert_eq!(h.search("pano:a ad:a", Filter::All), [id]);
    let entry = h.get(id).ok_or("entry")?;
    assert_eq!(entry.board, "A");
    assert_eq!(entry.label, "A");
    Ok(())
}

#[test]
fn filters_preserve_order_and_decode_file_names() -> TestResult {
    let mut h = History::new();
    let link = insert(&mut h, "HTTPS://example.org/kitap")?;
    let note = insert(&mut h, "Web adresi https://example.org")?;
    let code = insert(&mut h, "pub fn test() {}")?;
    let image = h.push(
        Content::Image {
            data: vec![7, 8],
            png: true,
        },
        "Kamera".into(),
    )?;
    let file = h.push(
        Content::Files(vec!["file:///tmp/%C3%96zet%20A+B.pdf".into()]),
        "Finder".into(),
    )?;
    assert_eq!(h.search("", Filter::Links), [link]);
    assert_eq!(h.search("", Filter::Text), [code, note, link]);
    assert_eq!(h.search("", Filter::Code), [code]);
    assert!(
        h.items()
            .iter()
            .all(|entry| entry.index.body.get().is_none())
    );
    assert_eq!(h.search("KAMERA", Filter::Images), [image]);
    assert_eq!(h.search("ozet a+b", Filter::Files), [file]);
    assert_eq!(h.search("example.org", Filter::All), [note, link]);
    Ok(())
}

#[test]
fn declarations_need_punctuation_but_sentences_stay_text() -> TestResult {
    let mut h = History::new();
    for text in [
        "let x = 5",
        "let mut kartlar: Vec<u8>;",
        "const LIMIT: usize = 3;",
        "const fn boyut() -> usize { 3 }",
        "var i = 0",
        "class Kart {",
        "class Kart(Taban):",
        "import os",
        "import numpy as np",
        "import React from 'react'",
        "package main",
        "export default App",
        "export PATH=/usr/bin",
        "def topla(a, b):",
        "def oku(yol) -> str:",
        "def uzun(",
        "async fn oku() {}",
        "function topla (a, b)",
        "  SELECT id FROM kart",
    ] {
        let id = insert(&mut h, text)?;
        assert_eq!(h.get(id).map(Entry::kind), Some(Filter::Code), "{text}");
    }
    for text in [
        "var mı böyle bir şey?",
        "var olan kartları koru",
        "let me know when you arrive",
        "const kalması gerekenler",
        "class starts at nine",
        "import duties rise again",
        "export figures fell in May",
        "package delivered yesterday",
        "function keys (F1–F12) do not respond",
        "def going tonight (maybe)",
        "async meetings save time (sometimes)",
    ] {
        let id = insert(&mut h, text)?;
        assert_eq!(h.get(id).map(Entry::kind), Some(Filter::Text), "{text}");
    }
    Ok(())
}

#[test]
fn query_qualifiers_are_composable_and_quote_aware() -> TestResult {
    let mut h = History::new();
    let id = h.push(plain("https://example.org/aylık"), "Safari Preview".into())?;
    insert(&mut h, "Safari Preview aylık örnek")?;
    h.assign_board(id, "İş planı");
    h.rename(id, "Örnek rapor");
    let turkish = r#"uygulama:"safari preview" pano:"iş planı" tür:bağlantı ad:ornek son:7g aylik"#;
    assert_eq!(h.search(turkish, Filter::Pinned), [id]);
    let english = r#"app:safari board:"is plani" type:link label:rapor age:2h "örnek rapor""#;
    assert_eq!(h.search(english, Filter::All), [id]);
    assert_eq!(h.search("https://example.org", Filter::All), [id]);
    assert!(h.search(english, Filter::Images).is_empty());
    assert!(h.search("app:safari", Filter::Code).is_empty());
    assert!(h.search("app:safari tür:dosya", Filter::All).is_empty());
    assert!(h.search("type:unknown", Filter::All).is_empty());
    assert!(h.search("son:99y", Filter::All).is_empty());
    assert!(h.search("pano:is", Filter::All).is_empty());
    Ok(())
}

#[test]
fn query_age_and_day_are_independent() -> TestResult {
    // A deterministic injected calendar keeps this test independent of both
    // the host's current time zone and its available calendar frameworks.
    fn calendar(value: &str, _: u64) -> Option<std::ops::Range<u64>> {
        let start = match value {
            "2023-12-31" => 1_703_980_800,
            "2024-01-01" => 1_704_067_200,
            "2024-01-02" => 1_704_153_600,
            _ => return None,
        };
        Some(start..start + 86_400)
    }
    let search =
        |history: &History, q: &str| history.search_with_calendar(q, Filter::All, "", calendar);
    let mut h = History::new();
    let id = insert(&mut h, "geçmiş")?;
    let terms = query::parse("date:2024-01-01", 0, calendar);
    let [
        query::Clause {
            term: query::Term::Day(day),
            ..
        },
    ] = terms.as_slice()
    else {
        return Err("local date".into());
    };
    h.entries[0].timestamp = day.start;
    assert_eq!(search(&h, "date:2024-01-01"), [id]);
    assert_eq!(search(&h, "tarih:2024-01-01 gecmis"), [id]);
    assert!(search(&h, "date:2023-12-31").is_empty());
    h.entries[0].timestamp = day.end;
    assert!(search(&h, "date:2024-01-01").is_empty());
    assert_eq!(search(&h, "date:2024-01-02"), [id]);
    h.entries[0].timestamp = epoch_seconds().saturating_sub(5_400);
    assert!(search(&h, "son:1sa").is_empty());
    assert_eq!(search(&h, "age:2h"), [id]);
    for filter in ["son:120dk", "son:120dakika", "son:2saat", "son:1hafta"] {
        assert_eq!(search(&h, filter), [id], "{filter}");
    }
    Ok(())
}

#[test]
fn excludes_words_phrases_and_qualifiers_without_negating_literal_flags() -> TestResult {
    let mut h = History::new();
    let caption = insert(&mut h, "İstanbul son sürüm --help -42")?;
    let draft = insert(&mut h, "İstanbul eski sürüm")?;
    let other = h.push(plain("İstanbul ışıkları"), "Safari".into())?;
    h.assign_board(draft, "Arşiv");
    assert_eq!(h.search("istanbul -eski", Filter::All), [other, caption]);
    assert_eq!(
        h.search(r#"istanbul -"eski sürüm" -app:Safari"#, Filter::All),
        [caption]
    );
    assert_eq!(
        h.search("İSTANBUL -“Eski Sürüm” -ışık", Filter::All),
        [caption]
    );
    assert_eq!(
        h.search("-pano:arsiv -tür:sabit", Filter::All),
        [other, caption]
    );
    assert_eq!(h.search("--help -42", Filter::All), [caption]);
    assert_eq!(h.search(r#""-42""#, Filter::All), [caption]);
    assert!(h.search("-tür:bilinmeyen", Filter::All).is_empty());
    Ok(())
}

#[test]
fn color_and_rich_text_qualifiers_follow_content_after_edit() -> TestResult {
    let mut h = History::new();
    let a = insert(&mut h, " #aBc\n")?;
    let b = h.push(
        Content::Text {
            plain: "#AABBCC".into(),
            rich: Some(Rich::Rtf(vec![1])),
        },
        "Notlar".into(),
    )?;
    let c = insert(&mut h, "#0f1020")?;
    for value in ["#1234", "abc", "iki #ABC", "#12345678", "#xx0", "#+12"] {
        let id = insert(&mut h, value)?;
        assert!(h.get(id).is_some_and(|e| e.rgb().is_none()));
    }
    assert_eq!(h.get(a).and_then(Entry::rgb), Some([170, 187, 204]));
    assert_eq!(h.get(c).and_then(Entry::rgb), Some([15, 16, 32]));
    assert_eq!(h.search("tür:renk", Filter::All), [c, b, a]);
    assert_eq!(h.search("renk:#aabbcc", Filter::Text), [b, a]);
    assert_eq!(h.search("type:rich color:#ABC", Filter::All), [b]);
    assert_eq!(h.search("tür:renk -tür:biçimli", Filter::All), [c, a]);
    assert!(h.search("renk:#zzzzzz", Filter::All).is_empty());
    assert!(h.items().iter().all(|e| e.index.body.get().is_none()));
    let edited = h.replace(c, plain("normal"))?;
    assert_eq!(h.get(edited).and_then(Entry::rgb), None);
    assert_eq!(h.search("type:color", Filter::All), [b, a]);
    Ok(())
}

#[test]
fn extension_checks_each_decoded_filename_and_body_ignores_metadata() -> TestResult {
    let mut h = History::new();
    let a = h.push(
        Content::Files(vec![
            "file:///tmp/Dosya.pdf/Taslak%2ETXT".into(),
            "file:///tmp/%C3%96zet%20A%2BB.Tar.Gz".into(),
        ]),
        "Finder".into(),
    )?;
    let b = insert(&mut h, "Rapor.txt")?;
    h.rename(b, "Özet A+B");
    assert_eq!(h.search("uzantı:txt", Filter::All), [a]);
    assert_eq!(h.search("ext:.tar.gz", Filter::All), [a]);
    assert!(h.search("uzantı:pdf", Filter::All).is_empty());
    assert_eq!(h.search("Özet A+B", Filter::All), [b, a]);
    assert_eq!(h.search("içerik:“özet a+b”", Filter::All), [a]);
    assert!(h.search("content:finder", Filter::Files).is_empty());
    assert_eq!(h.search("içerik:rapor -uzantı:txt", Filter::All), [b]);
    Ok(())
}

#[test]
fn metadata_filters_skip_body_and_follow_board_or_source_changes() -> TestResult {
    let mut h = History::new();
    let id = insert(&mut h, "içerik")?;
    h.assign_board(id, "Çalışma");
    h.rename(id, "Şubat");
    assert_eq!(
        h.search("app:editor ad:subat pano:calisma", Filter::All),
        [id]
    );
    assert!(h.search("içerik app:Safari", Filter::All).is_empty());
    assert!(h.search("içerik tür:dosya", Filter::All).is_empty());
    assert!(h.items()[0].index.body.get().is_none());
    let saved = h.clone();
    assert!(h.assign_board(id, "Arşiv"));
    assert_eq!(h.search("pano:arsiv", Filter::All), [id]);
    assert!(h.search("pano:calisma", Filter::All).is_empty());
    assert_eq!(saved.search("pano:calisma", Filter::All), [id]);
    assert_eq!(h.push(plain("içerik"), "Yeni".into()), Ok(id));
    assert_eq!(h.search("app:yeni -app:editor", Filter::All), [id]);
    assert!(h.toggle_pin(id));
    assert!(h.search("pano:arsiv", Filter::All).is_empty());
    Ok(())
}

#[test]
fn folded_fields_respect_utf8_boundaries_and_unchanged_bodies_borrow_content() -> TestResult {
    let mut h = History::new();
    let id = h.push(plain("東京 🚀"), "Çizim中".into())?;
    h.rename(id, "🎨 Şubat");
    h.assign_board(id, "İş会");
    assert_eq!(
        h.search(r#"app:cizim中 ad:"🎨 subat" pano:is会"#, Filter::All),
        [id]
    );
    assert!(h.search("中🎨", Filter::All).is_empty());
    assert!(h.search("ad:subatis", Filter::All).is_empty());
    assert_eq!(h.search("içerik:東京", Filter::All), [id]);
    assert!(matches!(h.items()[0].index.body.get(), Some(None)));
    let other = insert(&mut h, "Çalışma")?;
    assert_eq!(h.search("içerik:calisma", Filter::All), [other]);
    assert!(matches!(h.items()[0].index.body.get(), Some(Some(_))));
    Ok(())
}

#[test]
fn calendar_receives_folded_dates_once_per_term_and_accepts_short_local_days() -> TestResult {
    static CALLS: AtomicU64 = AtomicU64::new(0);
    fn calendar(value: &str, now: u64) -> Option<std::ops::Range<u64>> {
        CALLS.fetch_add(1, Ordering::Relaxed);
        assert!(now > 0);
        match value {
            "dun" => Some(10_000..92_800),
            "bugun" => Some(92_800..179_200),
            "empty" => Some(1..1),
            _ => None,
        }
    }

    let mut h = History::new();
    let yesterday = insert(&mut h, "geçmiş")?;
    let today = insert(&mut h, "güncel")?;
    h.entries[0].timestamp = 92_800;
    h.entries[1].timestamp = 92_799;
    let search = |q| h.search_with_calendar(q, Filter::All, "", calendar);
    assert_eq!(search("tür:metin"), [today, yesterday]);
    assert_eq!(CALLS.load(Ordering::Relaxed), 0);
    assert_eq!(search("tarih:DÜN"), [yesterday]);
    assert_eq!(CALLS.load(Ordering::Relaxed), 1);
    assert_eq!(search("tarih:BUGÜN -tarih:dün"), [today]);
    assert_eq!(CALLS.load(Ordering::Relaxed), 3);
    assert!(search("-date:empty").is_empty());
    assert!(search("-date:invalid").is_empty());
    Ok(())
}

#[test]
fn body_index_matches_the_whole_fold_across_unicode_and_ascii_boundaries() -> TestResult {
    let mut samples = vec![
        "東京 • 🦀".repeat(100),
        "東京 • 🦀 ıİç".into(),
        "🦀 cafe\u{301}".into(),
        "🦀 \u{301}한글".into(),
        "東京 ＡＢＣ Тест".into(),
    ];
    for length in [1, 31, 32, 33, 63, 64, 65] {
        let prefix = "a".repeat(length);
        samples.push(format!("{prefix}B"));
        samples.push(prefix);
    }
    for text in samples {
        let mut h = History::new();
        let id = insert(&mut h, &text)?;
        let folded = crate::history::search::fold(&text);
        let _ = h.search("içerik:abc", Filter::All);
        let item = h.get(id).ok_or("missing entry")?;
        let index = item.index.body.get().ok_or("body was not indexed")?;
        assert_eq!(
            index.as_deref(),
            (folded != text).then_some(folded.as_str())
        );
        assert!(*item.content == plain(&text));
    }
    Ok(())
}
