//! Quick Look is only requested on the expanded preview page. The shelf
//! never opens files or asks the system to generate file previews.

use objc2::{MainThreadOnly, define_class, msg_send, rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::NSView;
use objc2_foundation::{
    NSArray, NSNumber, NSPoint, NSRect, NSString, NSURL, NSURLIsAliasFileKey, NSURLIsReadableKey,
    NSURLIsUbiquitousItemKey, NSURLVolumeIsLocalKey,
};
use objc2_quick_look_ui::{QLPreviewView, QLPreviewViewStyle};
use std::{os::macos::fs::MetadataExt, path::Component};

// macOS <sys/stat.h>. Accessing a dataless File Provider placeholder may
// download the file. Metadata alone is enough to decline such previews.
const SF_DATALESS: u32 = 0x4000_0000;
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
const PREVIEWABLE: &[&str] = &[
    "pdf", "txt", "csv", "json", "png", "jpg", "jpeg", "gif", "tif", "tiff", "heic", "heif",
    "webp", "bmp", "avif", "mp3", "m4a", "wav", "mp4", "mov",
];

struct Preview(Retained<QLPreviewView>);

impl Drop for Preview {
    fn drop(&mut self) {
        // SAFETY: The owning view is main-thread-only. Automatic closing is
        // disabled, making this the only close call for this preview.
        unsafe { self.0.close() }
    }
}

define_class!(
    // SAFETY: NSView retains its subviews. This main-thread container owns
    // the extra reference needed to close Quick Look on each page change.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClipboardStudioQuickLookHost"]
    #[ivars = Preview]
    struct Host;
);

/// Accept a single, bounded local file. Web documents, aliases, file-provider
/// placeholders, network hosts and multi-file lists keep their path view.
fn local_file(raw: &str) -> Option<Retained<NSURL>> {
    if !raw.starts_with("file:///") || raw.starts_with("file:////") || raw.contains("%00") {
        return None;
    }
    let url = NSURL::URLWithString(&NSString::from_str(raw))?;
    if !url.isFileURL() || url.query().is_some() || url.fragment().is_some() {
        return None;
    }
    let path = url.to_file_path()?;
    if !path.is_absolute()
        || path.components().any(|part| part == Component::ParentDir)
        || path
            .ancestors()
            .any(|p| p.ends_with("Library/CloudStorage") || p.ends_with("Library/Mobile Documents"))
        || !PREVIEWABLE.contains(&path.extension()?.to_str()?.to_ascii_lowercase().as_str())
    {
        return None;
    }
    let metadata = path.symlink_metadata().ok()?;
    if !metadata.is_file()
        || metadata.st_flags() & SF_DATALESS != 0
        || !(1..=MAX_FILE_BYTES).contains(&metadata.len())
    {
        return None;
    }
    // SAFETY: Foundation exports each key as a static immutable NSString.
    let (local, cloud, alias, readable) = unsafe {
        (
            NSURLVolumeIsLocalKey,
            NSURLIsUbiquitousItemKey,
            NSURLIsAliasFileKey,
            NSURLIsReadableKey,
        )
    };
    let values = url
        .resourceValuesForKeys_error(&NSArray::from_slice(&[local, cloud, alias, readable]))
        .ok()?;
    let flag = |key| {
        values
            .objectForKey(key)
            .and_then(|value| value.downcast_ref::<NSNumber>().map(NSNumber::boolValue))
    };
    (flag(local) == Some(true)
        && flag(readable) == Some(true)
        && flag(cloud) != Some(true)
        && flag(alias) != Some(true))
    .then_some(url)
}

/// Attach the system viewer or leave the existing text fallback intact.
pub(super) fn show(parent: &NSView, frame: NSRect, urls: &[String]) -> bool {
    let [raw] = urls else {
        return false;
    };
    let Some(url) = local_file(raw) else {
        return false;
    };
    let mtm = parent.mtm();
    let bounds = NSRect::new(NSPoint::ZERO, frame.size);
    // SAFETY: Main-thread AppKit allocation with a finite view frame. NSURL
    // conforms to QLPreviewItem, and the retained viewer owns its item.
    unsafe {
        let Some(preview) = QLPreviewView::initWithFrame_style(
            QLPreviewView::alloc(mtm),
            bounds,
            QLPreviewViewStyle::Normal,
        ) else {
            return false;
        };
        preview.setShouldCloseWithWindow(false);
        preview.setAutostarts(false);
        let host = Host::alloc(mtm).set_ivars(Preview(preview.clone()));
        let host: Retained<Host> = msg_send![super(host), initWithFrame: frame];
        parent.addSubview(&host);
        host.addSubview(&preview);
        preview.setPreviewItem(Some(ProtocolObject::from_ref(&*url)));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    #[test]
    fn declines_nonlocal_and_web_items() {
        for item in [
            "https://example.org/sample.pdf",
            "file://server/handout.pdf",
            "file:////server/sample.pdf",
            "file:///Library/CloudStorage/a.pdf",
            "file:///demo.webloc",
            "file:///index.html",
            "file:///page.svg",
        ] {
            assert!(local_file(item).is_none());
        }
    }

    #[test]
    fn accepts_a_local_document_but_not_a_link_or_folder() -> Result<(), Box<dyn std::error::Error>>
    {
        objc2::rc::autoreleasepool(|_| {
            let folder =
                std::env::temp_dir().join(format!("clipboard-ql-{}.pdf", std::process::id()));
            fs::create_dir(&folder)?;
            let file = folder.join("örnek belge.PDF");
            let link = folder.join("link.pdf");
            fs::write(&file, b"%PDF-1.7\n%%EOF")?;
            symlink(&file, &link)?;
            let accepts = |path: &std::path::Path| {
                NSURL::from_file_path(path)
                    .and_then(|url| url.absoluteString())
                    .is_some_and(|raw| local_file(&raw.to_string()).is_some())
            };
            let result = (accepts(&file), accepts(&link), accepts(&folder));
            fs::remove_dir_all(folder)?;
            assert_eq!(result, (true, false, false));
            Ok(())
        })
    }
}
