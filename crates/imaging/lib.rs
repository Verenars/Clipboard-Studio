//! On-demand image operations. All Apple objects stay on the calling worker.
//! ImageIO reads only the header until the size and format have been checked.

use clipboard_core::MAX_CLIP_BYTES;
use objc2_core_foundation::{CFData, CFNumber, CFRetained, CFString, CFType};
use objc2_image_io::{
    CGImageSource, CGImageSourceStatus, kCGImagePropertyDepth, kCGImagePropertyOrientation,
    kCGImagePropertyPixelHeight, kCGImagePropertyPixelWidth,
};

// Includes full 6K desktop screenshots. Bound each uncompressed buffer separately.
const MAX_PIXELS: usize = 24_000_000;
const MAX_RASTER: usize = 96 * 1024 * 1024;
const INVALID: &str = "Görsel okunamadı.";
const TOO_LARGE: &str = "Görsel işlem sınırını aşıyor.";
const UNSUPPORTED: &str = "Bu görsel biçimi desteklenmiyor.";

struct Input {
    data: CFRetained<CFData>,
    source: CFRetained<CGImageSource>,
    width: usize,
    height: usize,
    depth: usize,
    orientation: usize,
}

fn inspect(bytes: &[u8]) -> Result<Input, String> {
    if bytes.len() > MAX_CLIP_BYTES {
        return Err(TOO_LARGE.into());
    }
    if !(bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(b"II*\0")
        || bytes.starts_with(b"MM\0*"))
    {
        return Err(UNSUPPORTED.into());
    }
    let data = CFData::from_bytes(bytes);
    // SAFETY: ImageIO retains immutable data. Index 0 is checked, and the
    // image-properties API returns a dictionary of CFString keys and CF values.
    unsafe {
        let source = CGImageSource::with_data(&data, None).ok_or(INVALID)?;
        if source.count() != 1 || source.status() != CGImageSourceStatus::StatusComplete {
            return Err("Tek kareli bir PNG veya TIFF görseli seçin.".into());
        }
        let properties = source.properties_at_index(0, None).ok_or(INVALID)?;
        let properties = properties.cast_unchecked::<CFString, CFType>();
        let number = |key: &CFString| {
            usize::try_from(
                properties
                    .get(key)?
                    .downcast_ref::<CFNumber>()?
                    .as_isize()?,
            )
            .ok()
        };
        let width = number(kCGImagePropertyPixelWidth).ok_or(INVALID)?;
        let height = number(kCGImagePropertyPixelHeight).ok_or(INVALID)?;
        if !(1..=16384).contains(&width)
            || !(1..=16384).contains(&height)
            || width * height > MAX_PIXELS
        {
            return Err(TOO_LARGE.into());
        }
        let orientation = number(kCGImagePropertyOrientation).unwrap_or(1);
        if !(1..=8).contains(&orientation) {
            return Err(INVALID.into());
        }
        Ok(Input {
            data,
            source,
            width,
            height,
            depth: number(kCGImagePropertyDepth).unwrap_or(8),
            orientation,
        })
    }
}

mod recognition;
mod rotation;
#[cfg(test)]
mod tests;

pub use recognition::recognize;
pub use rotation::rotate;
