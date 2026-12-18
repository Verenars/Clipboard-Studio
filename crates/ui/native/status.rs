//! Resolution-independent monochrome template drawn at the menu bar's scale.
//! macOS handles tinting, selection and contrast. No symbol catalog on startup.
use block2::RcBlock;
use objc2::{rc::Retained, runtime::Bool};
use objc2_app_kit::{NSGraphicsContext, NSImage};
use objc2_core_graphics::{CGContext, CGPath};
use objc2_foundation::{NSPoint, NSRect, NSSize, ns_string};

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

pub(super) fn icon(paused: bool, recording: bool) -> Retained<NSImage> {
    let draw = RcBlock::new(move |_: NSRect| {
        let Some(context) = NSGraphicsContext::currentContext() else {
            return Bool::NO;
        };
        let dest = context.CGContext();
        let c = Some(&*dest);
        CGContext::save_g_state(c);
        CGContext::set_gray_fill_color(c, 0., 1.);
        CGContext::set_gray_stroke_color(c, 0., 1.);
        CGContext::set_line_width(c, 1.5);
        let rounded = |frame, r| {
            // SAFETY: All bounds are finite, and null means no transformation.
            let p = unsafe { CGPath::with_rounded_rect(frame, r, r, std::ptr::null()) };
            CGContext::add_path(c, Some(&p));
        };
        if paused {
            CGContext::stroke_ellipse_in_rect(c, rect(1.75, 1.75, 14.5, 14.5));
            for x in [6., 10.] {
                rounded(rect(x, 5.5, 2., 7.), 0.8);
            }
        } else if recording {
            rounded(rect(5., 1., 8., 1.5), 0.75);
            rounded(rect(3.5, 4., 11., 1.5), 0.75);
            rounded(rect(1.5, 7., 15., 9.), 2.25);
        } else {
            rounded(rect(2.75, 3.25, 12.5, 13.), 2.5);
            CGContext::stroke_path(c);
            rounded(rect(5.5, 1., 7., 4.), 1.5);
            for (y, w) in [(7.5, 7.), (11., 4.5)] {
                rounded(rect(5.5, y, w, 1.5), 0.75);
            }
        }
        CGContext::fill_path(c);
        CGContext::restore_g_state(c);
        Bool::YES
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(18., 18.), true, &draw);
    image.setTemplate(true);
    image.setAccessibilityDescription(Some(if paused {
        ns_string!("Clipboard Studio, kayıt duraklatıldı")
    } else if recording {
        ns_string!("Clipboard Studio, sıraya kayıt açık")
    } else {
        ns_string!("Clipboard Studio")
    }));
    image
}
