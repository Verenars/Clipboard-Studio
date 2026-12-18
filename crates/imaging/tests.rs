use super::recognition::{append_line, check_ocr_raster};
use super::rotation::{encode_png, rotate_32};

use super::*;
use objc2::rc::autoreleasepool;
use objc2_core_graphics::{CGBitmapInfo, CGColorRenderingIntent};
use objc2_core_graphics::{CGColorSpace, CGDataProvider, CGImage};
use objc2_foundation::NSString;

#[test]
fn tiled_rotation_preserves_pixels_across_a_partial_strip_and_padding() {
    let (width, height) = (35, 7);
    let stride = width * 4 + 16;
    let source: Vec<_> = (0..height * stride).map(|i| (i % 251) as u8).collect();
    let mut output = vec![0; width * height * 4];
    rotate_32(&source, &mut output, width, height, stride);
    let expected: Vec<_> = (0..width)
        .flat_map(|x| {
            source
                .chunks_exact(stride)
                .rev()
                .flat_map(move |row| &row[4 * x..4 * x + 4])
        })
        .copied()
        .collect();
    assert_eq!(output, expected);
}

#[test]
fn tiled_rotation_handles_tile_edges_and_unaligned_buffers() {
    for width in [1, 3, 31, 32, 33, 1023, 1024, 1025, 2049] {
        for height in [1, 15, 16, 17, 31, 32, 33] {
            // Neither the base pointer nor the padded stride needs to be
            // aligned. Bytes after the final row must not shift the image.
            let stride = width * 4 + 3;
            let source: Vec<u8> = (0..height * stride + 11).map(|i| (i % 251) as u8).collect();
            let end = 1 + width * height * 4;
            let mut output = vec![0xab; end + 1];
            rotate_32(&source[1..], &mut output[1..end], width, height, stride);
            assert_eq!((output[0], output[end]), (0xab, 0xab));
            for (x, line) in output[1..end].chunks_exact(height * 4).enumerate() {
                for (y, pixel) in line.rchunks_exact(4).enumerate() {
                    let offset = 1 + y * stride + x * 4;
                    assert_eq!(
                        pixel,
                        &source[offset..offset + 4],
                        "{width}×{height} at {x},{y}"
                    );
                }
            }
        }
    }
}

/// Compare only the pixel permutation, excluding allocation and codecs.
/// Run with cargo test --locked --release rotation_6k -- --ignored --nocapture
#[test]
#[ignore = "allocates three synthetic 6K buffers for a manual release-mode benchmark"]
fn rotation_6k() {
    use std::{hint::black_box, time::Instant};

    fn linear(src: &[u8], dst: &mut [u8], w: usize, h: usize, row: usize) {
        for y in 0..h {
            for x in 0..w {
                let i = y * row + x * 4;
                let j = (x * h + h - 1 - y) * 4;
                dst[j..j + 4].copy_from_slice(&src[i..i + 4]);
            }
        }
    }

    let (w, h) = (6016, 3384);
    let size = w * h * 4;
    let input: Vec<_> = (0..size).map(|i| (i % 251) as u8).collect();
    let mut outputs = [vec![0; size], vec![0; size]];
    let mut times = [[0; 9]; 2];
    // Warm up both implementations once. Alternate first runner to
    // reduce order bias, checking every output outside the timed section.
    for round in 0..=9 {
        for index in [round % 2, (round + 1) % 2] {
            let rotate = [linear, rotate_32][index];
            let start = Instant::now();
            rotate(
                black_box(&input),
                black_box(&mut outputs[index]),
                w,
                h,
                w * 4,
            );
            let us = start.elapsed().as_micros();
            if round > 0 {
                times[index][round - 1] = us;
            }
        }
        assert!(outputs[0] == outputs[1]);
    }
    for (label, mut values) in ["linear", "tiled"].into_iter().zip(times) {
        values.sort_unstable();
        println!("{label}: {} μs median, samples {values:?}", values[4]);
    }
}

#[test]
fn ocr_budget_considers_channel_depth_and_utf8() -> Result<(), String> {
    autoreleasepool(|_| {
        let mut image = inspect(&grayscale(1, 1, &[0])?)?;
        image.width = 6000;
        image.height = 3300;
        image.depth = 16;
        assert!(check_ocr_raster(&image).is_err());
        image.depth = 8;
        assert!(check_ocr_raster(&image).is_ok());
        let mut text = "a".repeat(MAX_CLIP_BYTES - 3);
        append_line(&mut text, &NSString::from_str("İ"))?;
        assert!(text.ends_with("\nİ"));
        assert_eq!(text.len(), MAX_CLIP_BYTES);
        assert!(append_line(&mut text, &NSString::from_str("a")).is_err());
        assert_eq!(text.len(), MAX_CLIP_BYTES);
        Ok(())
    })
}

// Synthetic monochrome images require neither user data nor a window server.
fn grayscale(w: usize, h: usize, pixels: &[u8]) -> Result<Vec<u8>, String> {
    assert_eq!(w * h, pixels.len());
    let color = CGColorSpace::new_device_gray().ok_or(INVALID)?;
    let provider =
        CGDataProvider::with_cf_data(Some(&CFData::from_bytes(pixels))).ok_or(INVALID)?;
    // SAFETY: Exactly w*h eight-bit samples, no custom decode table.
    let image = unsafe {
        CGImage::new(
            w,
            h,
            8,
            8,
            w,
            Some(&color),
            CGBitmapInfo::empty(),
            Some(&provider),
            std::ptr::null(),
            false,
            CGColorRenderingIntent::RenderingIntentDefault,
        )
    }
    .ok_or(INVALID)?;
    encode_png(&image)
}

#[test]
fn rotates_pixels_clockwise_without_interpolation() -> Result<(), String> {
    let png = grayscale(3, 2, &[10, 20, 30, 40, 50, 60])?;
    let result = inspect(&rotate(&png)?)?;
    assert_eq!((result.width, result.height), (2, 3));
    // SAFETY: inspect checked that this source has a complete frame.
    let image = unsafe { result.source.image_at_index(0, None) }.ok_or(INVALID)?;
    let provider = CGImage::data_provider(Some(&image)).ok_or(INVALID)?;
    let data = CGDataProvider::data(Some(&provider)).ok_or(INVALID)?;
    let bytes = data.to_vec();
    let rows: Vec<_> = bytes
        .chunks_exact(CGImage::bytes_per_row(Some(&image)))
        .map(|row| [row[0], row[1]])
        .collect();
    assert_eq!(rows, [[40, 10], [50, 20], [60, 30]]);
    Ok(())
}

#[test]
fn invalid_inputs_never_reach_vision() {
    for bytes in [&[][..], b"broken", b"II*\0", b"\x89PNG\r\n\x1a\n"] {
        assert!(rotate(bytes).is_err());
        assert!(recognize(bytes).is_err());
    }
    assert!(rotate(&vec![0; MAX_CLIP_BYTES + 1]).is_err());
}

#[test]
fn vision_reads_generated_letters() -> Result<(), String> {
    // Rasterize HELLO in a small fixed-width bitmap alphabet.
    let letters = [
        [17, 17, 17, 31, 17, 17, 17],
        [31, 16, 16, 30, 16, 16, 31],
        [16, 16, 16, 16, 16, 16, 31],
        [16, 16, 16, 16, 16, 16, 31],
        [14, 17, 17, 17, 17, 17, 14],
    ];
    let mut pixels = vec![255; 400 * 140];
    for (i, letter) in letters.iter().enumerate() {
        for y in 0..70 {
            for x in 0..50 {
                if letter[y / 10] & (16 >> (x / 10)) != 0 {
                    pixels[(35 + y) * 400 + 55 + 60 * i + x] = 0;
                }
            }
        }
    }
    let actual = recognize(&grayscale(400, 140, &pixels)?)?;
    assert_eq!(actual.to_ascii_uppercase().replace(' ', ""), "HELLO");
    Ok(())
}
