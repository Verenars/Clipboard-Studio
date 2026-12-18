//! Assemble all native items before clearing the pasteboard. Drag sessions
//! share this conversion without writing anything to the general pasteboard.

use super::urls::{file_path, link};
use clipboard_core::{Content, MAX_FILES, Rich};
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_app_kit::{NSPasteboardItem, NSPasteboardWriting};
use objc2_foundation::{NSArray, NSData, NSString, ns_string};
use std::fmt::Write;

type Writer = ProtocolObject<dyn NSPasteboardWriting>;

/// Build the final UTF-8 string once, without cloning each selected clip.
pub(super) fn joined_text(clips: &[&Content]) -> Option<String> {
    let mut capacity = clips.len().saturating_sub(1);
    for clip in clips {
        match clip {
            Content::Text { plain, .. } => capacity = capacity.checked_add(plain.len())?,
            Content::Files(files) if (1..=MAX_FILES).contains(&files.len()) => {
                for file in files {
                    capacity = capacity.checked_add(file.len())?;
                }
            }
            _ => return None,
        }
    }
    let mut out = String::with_capacity(capacity);
    for (index, clip) in clips.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        match clip {
            Content::Text { plain, .. } => out.push_str(plain),
            Content::Files(files) => {
                for (i, file) in files.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                    }
                    write!(out, "{}", file_path(file)?).ok()?;
                }
            }
            Content::Image { .. } => return None,
        }
    }
    Some(out)
}

pub(crate) fn prepare_items(
    content: &Content,
    plain_only: bool,
) -> Option<Retained<NSArray<Writer>>> {
    let mut items = Vec::new();
    append_items(&mut items, content, plain_only)?;
    Some(NSArray::from_retained_slice(&items))
}

pub(super) fn append_items(
    items: &mut Vec<Retained<Writer>>,
    content: &Content,
    plain_only: bool,
) -> Option<()> {
    match content {
        Content::Text { plain, rich } => {
            let item = NSPasteboardItem::new();
            if !plain_only && let Some(rich) = rich {
                let (kind, bytes) = match rich {
                    Rich::Rtf(bytes) => (ns_string!("public.rtf"), bytes),
                    Rich::Html(bytes) => (ns_string!("public.html"), bytes),
                };
                item.setData_forType(&NSData::with_bytes(bytes), kind)
                    .then_some(())?;
            }
            set_text(&item, plain)?;
            if !plain_only && let Some(url) = link(plain) {
                item.setString_forType(&url, ns_string!("public.url"));
            }
            items.push(ProtocolObject::from_retained(item));
        }
        Content::Image { data, png } => {
            if plain_only || data.is_empty() {
                return None;
            }
            let item = NSPasteboardItem::new();
            let kind = if *png {
                ns_string!("public.png")
            } else {
                ns_string!("public.tiff")
            };
            item.setData_forType(&NSData::with_bytes(data), kind)
                .then_some(())?;
            items.push(ProtocolObject::from_retained(item));
        }
        Content::Files(files) => {
            if files.is_empty() || files.len() > MAX_FILES {
                return None;
            }
            if plain_only {
                let item = NSPasteboardItem::new();
                set_text(&item, &joined_text(&[content])?)?;
                items.push(ProtocolObject::from_retained(item));
            } else {
                for url in files {
                    file_path(url)?;
                    let item = NSPasteboardItem::new();
                    item.setString_forType(&NSString::from_str(url), ns_string!("public.file-url"))
                        .then_some(())?;
                    items.push(ProtocolObject::from_retained(item));
                }
            }
        }
    }
    Some(())
}

pub(super) fn set_text(item: &NSPasteboardItem, value: &str) -> Option<()> {
    item.setString_forType(
        &NSString::from_str(value),
        ns_string!("public.utf8-plain-text"),
    )
    .then_some(())
}
