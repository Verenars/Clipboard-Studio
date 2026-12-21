//! Bounded descriptions for native cards.

/// Binary multiples with a Turkish decimal comma.
pub fn size_label(len: usize) -> String {
    let (unit, name) = match len {
        0..1024 => return format!("{len} B"),
        1024..1_048_576 => (1024., "KB"),
        _ => (1_048_576., "MB"),
    };
    format!("{:.1} {name}", len as f64 / unit).replace('.', ",")
}

pub fn age(seconds: u64) -> String {
    match seconds {
        0..60 => "Şimdi".to_owned(),
        60..3600 => format!("{} dk önce", seconds / 60),
        3600..86400 => format!("{} sa önce", seconds / 3600),
        _ => format!("{} gün önce", seconds / 86400),
    }
}

/// Encoding and size of a stored picture, in place of a missing thumbnail.
pub fn image_label(png: bool, bytes: usize) -> String {
    format!(
        "{} görseli  ·  {}",
        if png { "PNG" } else { "TIFF" },
        size_label(bytes)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_use_a_decimal_comma_and_change_unit_at_binary_limits() {
        for (bytes, expected) in [
            (0, "0 B"),
            (1023, "1023 B"),
            (1024, "1,0 KB"),
            (1536, "1,5 KB"),
            (1_048_576, "1,0 MB"),
            (8 * 1_048_576, "8,0 MB"),
        ] {
            assert_eq!(size_label(bytes), expected);
        }
        assert_eq!(image_label(false, 2560), "TIFF görseli  ·  2,5 KB");
    }
}
