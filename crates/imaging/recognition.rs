//! Vision requests and UTF-8 result budgeting.
use super::{INVALID, Input, MAX_CLIP_BYTES, MAX_RASTER, TOO_LARGE, inspect};
use objc2::{AnyThread, rc::autoreleasepool};
use objc2_foundation::{NSArray, NSDictionary, NSString};
use objc2_vision::{
    VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
};
use std::fmt::Write;

pub(super) fn check_ocr_raster(input: &Input) -> Result<(), String> {
    // Vision can expand a high-depth image to four 16-bit channels. Reject it
    // before decoding. Rotation checks the actual source stride separately.
    if input.depth > 16 || (input.depth > 8 && input.width * input.height > MAX_RASTER / 8) {
        return Err(TOO_LARGE.into());
    }
    Ok(())
}

pub(super) fn append_line(text: &mut String, line: &NSString) -> Result<(), &'static str> {
    if line.is_empty() {
        return Ok(());
    }
    let separator = usize::from(!text.is_empty());
    if text.len() + separator + line.len() > MAX_CLIP_BYTES {
        return Err("Tanınan metin 8 MB sınırını aşıyor.");
    }
    if separator != 0 {
        text.push('\n');
    }
    write!(text, "{line}").map_err(|_| INVALID)
}

/// Recognize text locally using the system's multilingual Vision model.
/// This synchronous operation is intended for a background worker.
pub fn recognize(bytes: &[u8]) -> Result<String, String> {
    autoreleasepool(|_| {
        let image = inspect(bytes)?;
        check_ocr_raster(&image)?;
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            (*image.data).as_ref(),
            &NSDictionary::new(),
        );
        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
        // Leave minimumTextHeight at zero for full resolution, even on 6K
        // screenshots containing small code, terminal output or footnotes.
        request.setAutomaticallyDetectsLanguage(true);
        request.setUsesLanguageCorrection(true);
        handler
            .performRequests_error(&NSArray::<VNRequest>::from_slice(&[&request]))
            .map_err(|error| error.localizedDescription().to_string())?;
        let mut text = String::new();
        if let Some(lines) = request.results() {
            for line in lines {
                if let Some(candidate) = line.topCandidates(1).firstObject() {
                    append_line(&mut text, &candidate.string())?;
                }
            }
        }
        if text.trim().is_empty() {
            Err("Görselde metin bulunamadı.".into())
        } else {
            Ok(text)
        }
    })
}
