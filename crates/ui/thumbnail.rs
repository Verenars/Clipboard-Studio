//! Limit decoded preview size rather than expanding full-resolution images.
use objc2::{AnyThread, rc::Retained};
use objc2_app_kit::NSImage;
use objc2_core_foundation::{CFBoolean, CFData, CFDictionary, CFNumber, CFType};
use objc2_foundation::NSSize;
use objc2_image_io::{
    CGImageSource, kCGImageSourceCreateThumbnailFromImageAlways,
    kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceShouldCache,
    kCGImageSourceThumbnailMaxPixelSize,
};

pub fn thumbnail(bytes: &[u8], max_pixel_size: i32) -> Option<Retained<NSImage>> {
    let data = CFData::from_bytes(bytes);
    let size = CFNumber::new_i32(max_pixel_size);
    let yes = CFBoolean::new(true);
    let no = CFBoolean::new(false);
    // SAFETY: ImageIO constants are immutable. The options match their declared
    // CFBoolean/CFNumber types. ImageIO only reads the retained data and we
    // request index zero only after checking for at least one image.
    let image = unsafe {
        let options = CFDictionary::<CFType, CFType>::from_slices(
            &[
                kCGImageSourceCreateThumbnailFromImageAlways,
                kCGImageSourceCreateThumbnailWithTransform,
                kCGImageSourceThumbnailMaxPixelSize,
                kCGImageSourceShouldCache,
            ],
            &[yes, yes, &size, no],
        );
        let source = CGImageSource::with_data(&data, None)?;
        if source.count() == 0 {
            return None;
        }
        source.thumbnail_at_index(0, Some(options.as_opaque()))?
    };
    Some(NSImage::initWithCGImage_size(
        NSImage::alloc(),
        &image,
        NSSize::ZERO,
    ))
}
