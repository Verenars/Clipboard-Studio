//! Replace only contiguous PNG IDAT chunks. Keep the original IHDR, color
//! profile, metadata and chunk CRCs. ICNS lengths include their own headers.

use super::run;
use std::{fs, io, ops::Range, path::Path, process::Command};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Geçersiz ICNS veya PNG bloğu.")
}

fn length(data: &[u8]) -> io::Result<usize> {
    let bytes = data.first_chunk::<4>().ok_or_else(invalid)?;
    Ok(u32::from_be_bytes(*bytes) as usize)
}

/// PNG lengths exclude the length field, type and CRC (12 bytes altogether).
fn image_data(png: &[u8]) -> io::Result<Range<usize>> {
    let mut rest = png.strip_prefix(PNG).ok_or_else(invalid)?;
    let mut data: Option<Range<usize>> = None;
    while !rest.is_empty() {
        let offset = png.len() - rest.len();
        let size = length(rest)?.checked_add(12).ok_or_else(invalid)?;
        let chunk = rest.split_off(..size).ok_or_else(invalid)?;
        match &chunk[4..8] {
            b"IDAT" => {
                let span = data.get_or_insert(offset..offset);
                if span.end != offset {
                    return Err(invalid());
                }
                span.end += size;
            }
            b"IEND" if size == 12 && rest.is_empty() => return data.ok_or_else(invalid),
            b"IEND" => return Err(invalid()),
            _ => {}
        }
    }
    Err(invalid())
}

fn decode(png: &Path) -> io::Result<Vec<u8>> {
    let tga = png.with_extension("tga");
    run(Command::new("/usr/bin/sips")
        .args(["-s", "format", "tga"])
        .arg(png)
        .arg("--out")
        .arg(&tga))?;
    let bytes = fs::read(tga)?;
    // The Targa header records bits per pixel and alpha depth.
    if bytes.len() <= 18 || bytes[16] != 32 || bytes[17] & 0x0f != 8 {
        return Err(invalid());
    }
    Ok(bytes)
}

fn compress(dir: &Path, offset: usize, original: &[u8]) -> io::Result<Option<Vec<u8>>> {
    let source = dir.join(format!("source-{offset}.png"));
    let output = dir.join(format!("compressed-{offset}.png"));
    fs::write(&source, original)?;
    run(Command::new("/usr/bin/xcrun")
        .args(["pngcrush", "-q", "-brute"])
        .arg(&source)
        .arg(&output))?;
    let encoded = fs::read(&output)?;
    // PNG signature plus the complete 25-byte IHDR must match before
    // borrowing compressed scanlines. This includes dimensions and alpha.
    if original.get(..33).is_none() || original.get(..33) != encoded.get(..33) {
        return Ok(None);
    }
    let old = image_data(original)?;
    let new = image_data(&encoded)?;
    if new.len() >= old.len() {
        return Ok(None);
    }
    let candidate = [&original[..old.start], &encoded[new], &original[old.end..]].concat();
    fs::write(&output, &candidate)?;
    Ok((decode(&source)? == decode(&output)?).then_some(candidate))
}

pub(super) fn icon(input: &[u8], dir: &Path) -> io::Result<Vec<u8>> {
    rewrite(input, |offset, original| compress(dir, offset, original))
}

fn rewrite(
    input: &[u8],
    mut optimize: impl FnMut(usize, &[u8]) -> io::Result<Option<Vec<u8>>>,
) -> io::Result<Vec<u8>> {
    if !input.starts_with(b"icns") || length(&input[4..])? != input.len() || input.len() <= 8 {
        return Err(invalid());
    }
    let mut result = Vec::with_capacity(input.len());
    result.extend_from_slice(&input[..8]);
    let mut rest = &input[8..];
    while !rest.is_empty() {
        let offset = input.len() - rest.len();
        let header = rest.first_chunk::<8>().ok_or_else(invalid)?;
        let size = length(&header[4..])?;
        let block = rest.split_off(..size).ok_or_else(invalid)?;
        let payload = block.get(8..).ok_or_else(invalid)?;
        if payload.starts_with(PNG)
            && let Some(smaller) = optimize(offset, payload)?
            && smaller.len() < payload.len()
        {
            // The new size is strictly smaller than an existing u32 length.
            result.extend_from_slice(&header[..4]);
            result.extend_from_slice(&((smaller.len() + 8) as u32).to_be_bytes());
            result.extend_from_slice(&smaller);
        } else {
            result.extend_from_slice(block);
        }
    }
    let total = (result.len() as u32).to_be_bytes();
    result[4..8].copy_from_slice(&total);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let size = ((data.len() + 8) as u32).to_be_bytes();
        [tag.as_slice(), &size, data].concat()
    }

    #[test]
    fn rewrites_sizes_preserving_other_chunks_and_their_order() -> io::Result<()> {
        let raw = block(b"ic04", b"ARGB data");
        let info = block(b"info", b"bplist00");
        let large = block(b"ic10", &[PNG, b"longer"].concat());
        let small = [PNG, b"short"].concat();
        let input = block(b"icns", &[&raw[..], &large, &info].concat());
        let expected = block(
            b"icns",
            &[&raw[..], &block(b"ic10", &small), &info].concat(),
        );
        let output = rewrite(&input, |offset, _| {
            assert_eq!(offset, 8 + raw.len());
            Ok(Some(small.clone()))
        })?;
        assert_eq!(output, expected);
        assert_eq!(rewrite(&input, |_, _| Ok(None))?, input);
        assert_eq!(rewrite(&input, |_, _| Ok(Some(vec![0; 100])))?, input);
        Ok(())
    }

    #[test]
    fn rejects_truncated_or_nonadvancing_lengths() {
        let valid = block(b"icns", &block(b"ic04", b"ARGB"));
        for end in 0..valid.len() {
            assert!(rewrite(&valid[..end], |_, _| Ok(None)).is_err());
        }
        for size in [0_u32, 7, 13, u32::MAX] {
            let mut broken = valid.clone();
            broken[12..16].copy_from_slice(&size.to_be_bytes());
            assert!(rewrite(&broken, |_, _| Ok(None)).is_err());
        }
    }

    #[test]
    fn finds_only_contiguous_image_data() -> io::Result<()> {
        // Mock CRC bytes are sufficient for testing structural boundaries.
        let data = b"\0\0\0\x01IDATx1234";
        let meta = b"\0\0\0\x01sRGBx1234";
        let end = b"\0\0\0\0IEND1234";
        let valid = [PNG, meta, data, data, end].concat();
        assert_eq!(
            &valid[image_data(&valid)?],
            [data.as_slice(), data].concat()
        );
        assert!(image_data(&[PNG, data, meta, data, end].concat()).is_err());
        assert!(image_data(&[PNG, data].concat()).is_err());
        assert!(image_data(&[PNG, end].concat()).is_err());
        Ok(())
    }
}
