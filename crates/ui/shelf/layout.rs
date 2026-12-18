//! Size the shelf against the visible frame of the screen under the pointer.
use crate::widgets::rect;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSScreen};
use objc2_foundation::NSRect;

pub struct Layout {
    pub frame: NSRect,
    pub slots: usize,
    pub(super) card_width: f64,
    pub(super) card_height: f64,
}

pub fn screen(mtm: MainThreadMarker) -> NSRect {
    let mouse = NSEvent::mouseLocation();
    NSScreen::screens(mtm)
        .iter()
        .find(|s| {
            let f = s.frame();
            mouse.x >= f.origin.x
                && mouse.x < f.origin.x + f.size.width
                && mouse.y >= f.origin.y
                && mouse.y < f.origin.y + f.size.height
        })
        .or_else(|| NSScreen::mainScreen(mtm))
        .map_or(rect(0., 0., 1280., 800.), |s| s.visibleFrame())
}

impl Layout {
    pub fn new(mtm: MainThreadMarker, compact: bool, count: usize) -> Self {
        let screen = screen(mtm);
        let preferred = 26. + count.clamp(4, 9) as f64 * if compact { 228. } else { 276. };
        let width = (screen.size.width - 32.).clamp(780., preferred);
        let slots = ((width - 38.) / if compact { 218. } else { 260. })
            .floor()
            .clamp(3., 9.) as usize;
        let card_width = (width - 36. - 10. * (slots - 1) as f64) / slots as f64;
        let card_height = if compact { 165. } else { 232. };
        let frame = rect(
            screen.origin.x + ((screen.size.width - width) / 2.).floor(),
            screen.origin.y + 12.,
            width,
            card_height + 112.,
        );
        Self {
            frame,
            slots,
            card_width,
            card_height,
        }
    }
}
