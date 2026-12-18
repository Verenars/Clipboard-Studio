//! Native outbound drag sessions. The general pasteboard is never changed.
//! Only the explicitly dragged card is turned into AppKit pasteboard writers.

use std::cell::OnceCell;

use crate::pasteboard::prepare_items;
use clipboard_core::Content;
use objc2::{
    AnyThread, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
};
use objc2_app_kit::{
    NSDragOperation, NSDraggingContext, NSDraggingFormation, NSDraggingItem, NSDraggingSession,
    NSDraggingSource, NSEvent, NSEventType, NSImage, NSImageSymbolConfiguration,
    NSPasteboardWriting, NSView,
};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, ns_string};

fn operations(context: NSDraggingContext) -> NSDragOperation {
    if context == NSDraggingContext::OutsideApplication {
        NSDragOperation::Copy
    } else {
        NSDragOperation::None
    }
}

define_class!(
    // SAFETY: Stateless NSObject subclass, used only by the main event loop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClipboardStudioDragSource"]
    struct Source;
    // SAFETY: NSObject implements the base protocol.
    unsafe impl NSObjectProtocol for Source {}
    // SAFETY: The callbacks match NSDraggingSource in NSDragging.h.
    unsafe impl NSDraggingSource for Source {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn allowed_operations(
            &self,
            _: &NSDraggingSession,
            context: NSDraggingContext,
        ) -> NSDragOperation {
            operations(context)
        }

        #[unsafe(method(ignoreModifierKeysForDraggingSession:))]
        fn ignore_modifiers(&self, _: &NSDraggingSession) -> bool {
            true
        }
    }
);

thread_local! {
    // AppKit may call the source long after start() returns. This object
    // retains neither the history nor the view and needs no cleanup callback.
    static SOURCE: OnceCell<Retained<Source>> = const { OnceCell::new() };
}

type Writer = ProtocolObject<dyn NSPasteboardWriting>;

fn writers(content: &Content) -> Option<Retained<NSArray<Writer>>> {
    prepare_items(content, false).filter(|items| !items.is_empty())
}

fn card_preview(view: &NSView) -> Option<Retained<NSImage>> {
    let bounds = view.bounds();
    // Only cache the visible, single-card view. Never snapshot the panel
    // containing other clips or decode a payload at its original resolution.
    if !(1.0..=420.0).contains(&bounds.size.width)
        || !(1.0..=280.0).contains(&bounds.size.height)
        || std::ptr::eq(&*view.window()?.contentView()?, view)
    {
        return None;
    }
    let rep = view.bitmapImageRepForCachingDisplayInRect(bounds)?;
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &rep);
    let image = NSImage::initWithSize(NSImage::alloc(), bounds.size);
    image.addRepresentation(&rep);
    Some(image)
}

fn icon(content: &Content) -> Option<Retained<NSImage>> {
    let name = match content {
        Content::Text { .. } => ns_string!("doc.text.fill"),
        Content::Image { .. } => ns_string!("photo.fill"),
        Content::Files(_) => ns_string!("doc.fill"),
    };
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(name, None)?;
    let cfg = NSImageSymbolConfiguration::configurationWithPointSize_weight(36., 0.12);
    image.imageWithSymbolConfiguration(&cfg).or(Some(image))
}

fn preview_frame(at: NSPoint, size: NSSize) -> NSRect {
    let scale = (176. / size.width.max(1.))
        .min(128. / size.height.max(1.))
        .min(1.);
    let w = (size.width * scale).max(1.);
    let h = (size.height * scale).max(1.);
    NSRect::new(
        NSPoint::new(at.x - w * 0.5, at.y - h * 0.5),
        NSSize::new(w, h),
    )
}

/// Invoke once after a card press has crossed the drag threshold. Pass the
/// original mouse-down or current drag event from the source window.
pub fn start(view: &NSView, event: &NSEvent, content: &Content) -> bool {
    if !matches!(
        event.r#type(),
        NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged
    ) || view.isHiddenOrHasHiddenAncestor()
        || view
            .window()
            .is_none_or(|w| w.windowNumber() != event.windowNumber())
    {
        return false;
    }
    let Some(writers) = writers(content) else {
        return false;
    };
    let Some(preview) = card_preview(view).or_else(|| icon(content)) else {
        return false;
    };
    let at = view.convertPoint_fromView(event.locationInWindow(), None);
    // A multi-file drag has one independent pasteboard item per file, in
    // selection order. All trailing items share one small system symbol.
    let trailing = (writers.len() > 1).then(|| icon(content)).flatten();
    let mut items = Vec::with_capacity(writers.len());
    for writer in &*writers {
        let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), &writer);
        let image = if items.is_empty() {
            Some(&*preview)
        } else {
            trailing.as_deref()
        };
        let size = image.map_or(NSSize::new(1., 1.), NSImage::size);
        let frame = preview_frame(at, size);
        // SAFETY: NSDraggingItem accepts NSImage or nil for single-image contents.
        unsafe { item.setDraggingFrame_contents(frame, image.map(AsRef::<AnyObject>::as_ref)) };
        items.push(item);
    }
    let items = NSArray::from_retained_slice(&items);
    SOURCE.with(|slot| {
        let source = slot.get_or_init(|| {
            // SAFETY: Source inherits the zero-argument NSObject initializer.
            unsafe { msg_send![Source::alloc(view.mtm()), init] }
        });
        let source: &ProtocolObject<dyn NSDraggingSource> = ProtocolObject::from_ref(&**source);
        let session = view.beginDraggingSessionWithItems_event_source(&items, event, source);
        if items.len() > 1 {
            session.setDraggingLeaderIndex(0);
            session.setDraggingFormation(NSDraggingFormation::Stack);
        }
        true
    })
}

#[cfg(test)]
mod tests;
