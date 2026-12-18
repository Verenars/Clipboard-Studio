//! EXIF-aware lossless rotation and bounded re-encoding.
use super::{INVALID, Input, MAX_CLIP_BYTES, MAX_RASTER, TOO_LARGE, UNSUPPORTED, inspect};
use objc2::rc::autoreleasepool;
use objc2_core_foundation::{CFMutableData, CFRetained, CFString};
use objc2_core_graphics::{CGColorSpace, CGColorSpaceModel, CGDataProvider, CGImage};
use objc2_image_io::CGImageDestination;

/// Apply the EXIF display transform followed by a clockwise quarter turn.
/// Pixel positions are permuted exactly, without interpolation or resampling.
pub fn rotate(bytes: &[u8]) -> Result<Vec<u8>, String> {
    autoreleasepool(|_| {
        let input = inspect(bytes)?;
        // SAFETY: inspect confirmed one complete frame and retained its source.
        let image = unsafe { input.source.image_at_index(0, None) }.ok_or(INVALID)?;
        if (CGImage::width(Some(&image)), CGImage::height(Some(&image)))
            != (input.width, input.height)
        {
            return Err(INVALID.into());
        }
        let turned = rotate_pixels(&image, &input)?;
        drop(image);
        drop(input);
        encode_png(&turned)
    })
}

/// Rotate four-byte pixels without assuming channel order or pointer alignment.
/// The caller has validated the row stride and both buffer lengths.
pub(super) fn rotate_32(src: &[u8], dst: &mut [u8], w: usize, h: usize, row: usize) {
    // Each input tile spans at most 64 KiB of pixels. Read 16 rows bottom
    // first so a column becomes 64 consecutive bytes in a destination row.
    // Only row references live on the stack, never another image buffer.
    const ROWS: usize = 16;
    const COLS: usize = 1024;
    let dst = dst.as_chunks_mut::<4>().0;
    for left in (0..w).step_by(COLS) {
        let right = (left + COLS).min(w);
        let tile = &mut dst[left * h..right * h];
        let mut blocks = src[..h * row].rchunks_exact(ROWS * row);
        for (group, block) in blocks.by_ref().enumerate() {
            let rows: [&[[u8; 4]]; ROWS] = std::array::from_fn(|i| {
                let offset = (ROWS - 1 - i) * row;
                block[offset + left * 4..offset + right * 4]
                    .as_chunks::<4>()
                    .0
            });
            for (x, line) in tile.chunks_exact_mut(h).enumerate() {
                let out = &mut line[group * ROWS..][..ROWS];
                for (pixel, input) in out.iter_mut().zip(&rows) {
                    *pixel = input[x];
                }
            }
        }
        // The remaining top rows fill the right edge, including the entire
        // output when the image is shorter than one tile.
        for (y, raw) in blocks.remainder().chunks_exact(row).enumerate() {
            let pixels = raw[left * 4..right * 4].as_chunks::<4>().0;
            for (line, pixel) in tile.chunks_exact_mut(h).zip(pixels) {
                line[h - 1 - y] = *pixel;
            }
        }
    }
}

fn rotate_pixels(image: &CGImage, input: &Input) -> Result<CFRetained<CGImage>, String> {
    let image = Some(image);
    let (w, h) = (input.width, input.height);
    let (out_w, out_h) = if input.orientation <= 4 {
        (h, w)
    } else {
        (w, h)
    };
    let bits = CGImage::bits_per_pixel(image);
    let color = CGImage::color_space(image).ok_or(UNSUPPORTED)?;
    if !matches!(
        CGColorSpace::model(Some(&color)),
        CGColorSpaceModel::RGB | CGColorSpaceModel::Monochrome | CGColorSpaceModel::Indexed
    ) || !matches!(bits, 1 | 2 | 4 | 8 | 16 | 24 | 32 | 48 | 64)
        || CGImage::bits_per_component(image) > 16
    {
        return Err(UNSUPPORTED.into());
    }
    let row = CGImage::bytes_per_row(image);
    let out_row = (out_w * bits).div_ceil(8);
    if row < (w * bits).div_ceil(8) || row > MAX_RASTER / h || out_row > MAX_RASTER / out_h {
        return Err(TOO_LARGE.into());
    }
    let provider = CGImage::data_provider(image).ok_or(INVALID)?;
    let source = CGDataProvider::data(Some(&provider)).ok_or(INVALID)?;
    if source.len() < row * h {
        return Err(INVALID.into());
    }
    let output_size = out_row * out_h;
    let output = CFMutableData::new(None, output_size as isize).ok_or(TOO_LARGE)?;
    CFMutableData::set_length(Some(&output), output_size as isize);
    let ptr = CFMutableData::mutable_byte_ptr(Some(&output));
    if ptr.is_null() {
        return Err(TOO_LARGE.into());
    }
    // SAFETY: The provider copy is immutable. The newly allocated data has
    // output_size initialized bytes, no aliases, and is never resized. Working
    // directly in the final buffer avoids another full-resolution raster.
    let (src, dst) = unsafe {
        (
            source.as_bytes_unchecked(),
            std::slice::from_raw_parts_mut(ptr, output_size),
        )
    };
    if bits == 32 && input.orientation == 1 {
        rotate_32(src, dst, w, h, row);
    } else {
        let pixel_bytes = bits / 8;
        if bits < 8 {
            dst.fill(0);
        }
        for y in 0..h {
            for x in 0..w {
                let (dx, dy) = match input.orientation {
                    1 => (h - 1 - y, x),
                    2 => (h - 1 - y, w - 1 - x),
                    3 => (y, w - 1 - x),
                    4 => (y, x),
                    5 => (w - 1 - x, y),
                    6 => (w - 1 - x, h - 1 - y),
                    7 => (x, h - 1 - y),
                    _ => (x, y),
                };
                if bits < 8 {
                    let shift = |col: usize| 8 - bits - (col * bits % 8);
                    let value = (src[y * row + x * bits / 8] >> shift(x)) & ((1 << bits) - 1);
                    dst[dy * out_row + dx * bits / 8] |= value << shift(dx);
                } else {
                    let i = y * row + x * pixel_bytes;
                    let j = dy * out_row + dx * pixel_bytes;
                    dst[j..j + pixel_bytes].copy_from_slice(&src[i..i + pixel_bytes]);
                }
            }
        }
    }
    let rotated = CGDataProvider::with_cf_data(Some(&output)).ok_or(INVALID)?;
    // SAFETY: Pixel format and decode array come from the same live image.
    // The retained provider contains exactly out_h rows of out_row bytes.
    unsafe {
        CGImage::new(
            out_w,
            out_h,
            CGImage::bits_per_component(image),
            bits,
            out_row,
            Some(&color),
            CGImage::bitmap_info(image),
            Some(&rotated),
            CGImage::decode(image),
            false,
            CGImage::rendering_intent(image),
        )
    }
    .ok_or_else(|| UNSUPPORTED.to_owned())
}

pub(super) fn encode_png(image: &CGImage) -> Result<Vec<u8>, String> {
    let data = CFMutableData::new(None, 0).ok_or(TOO_LARGE)?;
    // SAFETY: This destination exclusively owns its output until finalized.
    // The public.png encoder accepts a single CGImage with default options.
    unsafe {
        let encoder =
            CGImageDestination::with_data(&data, &CFString::from_str("public.png"), 1, None)
                .ok_or(UNSUPPORTED)?;
        encoder.add_image(image, None);
        if !encoder.finalize() {
            return Err("PNG oluşturulamadı.".into());
        }
    }
    if data.len() > MAX_CLIP_BYTES {
        return Err("Döndürülen PNG, 8 MB sınırını aşıyor.".into());
    }
    Ok(data.to_vec())
}
