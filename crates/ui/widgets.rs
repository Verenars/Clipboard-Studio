//! Small native controls in a top-left coordinate system.
use crate::native::Target;
use objc2::{MainThreadOnly, define_class, msg_send, rc::Retained, runtime::ProtocolObject, sel};
use objc2_app_kit::*;
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, ns_string};

pub type Obj<T> = Retained<T>;

define_class!(
    // SAFETY: AppKit view with no additional state, confined to the main thread.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClipboardStudioSurface"]
    pub(super) struct Surface;
    impl Surface {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }
    }
);

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

pub fn surface(parent: &NSView, frame: NSRect) -> Obj<Surface> {
    // SAFETY: Surface inherits NSView's designated initializer unchanged.
    let result: Obj<Surface> =
        unsafe { msg_send![Surface::alloc(parent.mtm()), initWithFrame:frame] };
    parent.addSubview(&result);
    result
}

// Keep repeated AppKit message sequences out of each widget call site.
#[inline(never)]
pub fn dark(view: &NSView) -> bool {
    NSApplication::sharedApplication(view.mtm())
        .effectiveAppearance()
        .name()
        .containsString(ns_string!("Dark"))
}

pub fn tint() -> Obj<NSColor> {
    NSColor::controlAccentColor()
}

pub fn muted() -> Obj<NSColor> {
    NSColor::secondaryLabelColor()
}

/// A quiet fill. A label color with its own alpha would keep the shade of the
/// appearance drawn last, even after macOS switches between light and dark.
pub fn soft() -> Obj<NSColor> {
    NSColor::tertiarySystemFillColor()
}

/// A thin border that follows the appearance like [`soft`].
pub(crate) fn outline() -> Obj<NSColor> {
    NSColor::separatorColor()
}

pub fn plate(view: &NSView, frame: NSRect, radius: f64, color: &NSColor) -> Obj<NSBox> {
    let b = NSBox::initWithFrame(NSBox::alloc(view.mtm()), frame);
    b.setBoxType(NSBoxType::Custom);
    b.setTitlePosition(NSTitlePosition::NoTitle);
    b.setBorderWidth(0.);
    b.setCornerRadius(radius);
    b.setFillColor(color);
    b.setFrame(frame);
    view.addSubview(&b);
    b
}

pub fn label(view: &NSView, frame: NSRect, text: &str, size: f64, weight: f64) -> Obj<NSTextField> {
    let field = NSTextField::labelWithString(&NSString::from_str(text), view.mtm());
    field.setFrame(frame);
    field.setFont(Some(&NSFont::systemFontOfSize_weight(size, weight)));
    field.setMaximumNumberOfLines(1);
    field.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    view.addSubview(&field);
    field
}

#[inline(never)]
pub fn note(view: &NSView, frame: NSRect, text: &str, size: f64) -> Obj<NSTextField> {
    let field = label(view, frame, text, size, 0.);
    field.setTextColor(Some(&muted()));
    field
}

#[inline(never)]
pub fn field(
    view: &NSView,
    frame: NSRect,
    placeholder: &str,
    target: Option<&Target>,
) -> Obj<NSTextField> {
    let field = NSTextField::textFieldWithString(&NSString::from_str(""), view.mtm());
    field.setBordered(false);
    field.setBezeled(false);
    field.setDrawsBackground(false);
    field.setUsesSingleLineMode(true);
    field.setPlaceholderString(Some(&NSString::from_str(placeholder)));
    field.setFont(Some(&NSFont::systemFontOfSize(15.)));
    field.setFrame(frame);
    if let Some(target) = target {
        // SAFETY: Target conforms to NSTextFieldDelegate and outlives this field.
        unsafe { field.setDelegate(Some(ProtocolObject::from_ref(target))) };
    }
    view.addSubview(&field);
    field
}

pub fn symbol(name: &str, size: f64) -> Option<Obj<NSImage>> {
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        None,
    )?;
    let cfg = NSImageSymbolConfiguration::configurationWithPointSize_weight(size, 0.16);
    image.imageWithSymbolConfiguration(&cfg).or(Some(image))
}

pub fn icon(view: &NSView, frame: NSRect, name: &str, color: &NSColor) -> Obj<NSImageView> {
    let image = NSImageView::initWithFrame(NSImageView::alloc(view.mtm()), frame);
    image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
    image.setImage(symbol(name, 16.).as_deref());
    image.setContentTintColor(Some(color));
    image.setAnimates(false);
    view.addSubview(&image);
    image
}

pub fn button(
    view: &NSView,
    target: &Target,
    tag: isize,
    frame: NSRect,
    title: &str,
) -> Obj<NSButton> {
    // SAFETY: choose: is the one-argument NSButton action defined on Target.
    // The application owns Target for longer than all its controls.
    let b = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(title),
            Some(target),
            Some(sel!(choose:)),
            view.mtm(),
        )
    };
    b.setBordered(false);
    b.setFont(Some(&NSFont::systemFontOfSize_weight(13., 0.21)));
    b.setTag(tag);
    b.setFrame(frame);
    view.addSubview(&b);
    b
}

pub fn tool(
    view: &NSView,
    target: &Target,
    tag: isize,
    frame: NSRect,
    name: &str,
    hint: &str,
) -> Obj<NSButton> {
    let b = button(view, target, tag, frame, "");
    b.setImage(symbol(name, 15.).as_deref());
    b.setImagePosition(NSCellImagePosition::ImageOnly);
    b.setContentTintColor(Some(&muted()));
    set_hint(&b, hint);
    b
}

/// Show a tooltip and give VoiceOver the same name for a control without a
/// title. A shortcut follows the name after a wide gap and is not spoken.
pub(crate) fn set_hint(control: &NSControl, hint: &str) {
    control.setToolTip(Some(&NSString::from_str(hint)));
    set_name(control, hint.split("  ").next().unwrap_or(hint));
}

/// Name a control whose visible label is a separate view.
pub(crate) fn set_name(control: &NSControl, name: &str) {
    control.setAccessibilityLabel(Some(&NSString::from_str(name)));
}

pub fn pill(
    view: &NSView,
    target: &Target,
    tag: isize,
    frame: NSRect,
    title: &str,
    primary: bool,
) -> Obj<NSButton> {
    let b = button(view, target, tag, frame, title);
    b.setBordered(true);
    b.setBezelStyle(NSBezelStyle::Push);
    b.setFrame(frame);
    if primary {
        // AppKit picks a legible title for the accent color, the appearance
        // and the disabled state.
        b.setTintProminence(NSTintProminence::Primary);
    }
    b
}

pub fn popup(view: &NSView, target: &Target, tag: isize, frame: NSRect) -> Obj<NSPopUpButton> {
    let popup =
        NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(view.mtm()), frame, false);
    // SAFETY: NSPopUpButton inherits NSButton. Target implements choose: and
    // is retained by the application for the lifetime of these controls.
    unsafe {
        popup.setTarget(Some(target));
        popup.setAction(Some(sel!(choose:)));
    }
    popup.setTag(tag);
    popup.setFrame(frame);
    view.addSubview(&popup);
    popup
}

#[cfg(test)]
mod tests {
    use super::*;
    use block2::StackBlock;
    use std::cell::Cell;

    /// The brightness AppKit uses when it draws a color in an appearance.
    fn brightness(color: &NSColor, name: &NSAppearanceName) -> Option<f64> {
        let result = Cell::new(None);
        let resolve = StackBlock::new(|| {
            let gray = color.colorUsingColorSpace(&NSColorSpace::genericGrayColorSpace());
            result.set(gray.map(|gray| gray.whiteComponent()));
        });
        NSAppearance::appearanceNamed(name)?.performAsCurrentDrawingAppearance(&resolve);
        result.get()
    }

    #[test]
    fn fills_and_outlines_follow_a_switch_between_light_and_dark() {
        // SAFETY: Both constants are immutable and always available.
        let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
        for color in [soft(), outline()] {
            assert_eq!(brightness(&color, light), Some(0.));
            assert_eq!(brightness(&color, dark), Some(1.));
        }
    }
}
