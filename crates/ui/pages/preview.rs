use crate::{action::*, native::Target, widgets::*};
use crate::{
    card::{description, paths},
    thumbnail::thumbnail,
};
use clipboard_core::{Content, Entry, Filter};
use objc2::MainThreadOnly;
use objc2_app_kit::*;
use objc2_foundation::NSString;
use std::borrow::Cow;

pub fn preview(view: &NSView, target: &Target, entry: &Entry, direct: bool) {
    tool(
        view,
        target,
        PREVIEW,
        rect(16., 12., 34., 34.),
        "chevron.left",
        "Geçmişe dön",
    );
    label(view, rect(57., 17., 293., 26.), &entry.source, 17., 0.32);
    let kind = note(view, rect(348., 20., 360., 22.), &description(entry), 13.);
    kind.setAlignment(NSTextAlignment::Right);
    tool(
        view,
        target,
        CLOSE,
        rect(711., 12., 34., 34.),
        "xmark",
        "Kapat",
    );
    plate(
        view,
        rect(20., 58., 720., 363.),
        18.,
        &NSColor::textBackgroundColor(),
    );
    let frame = rect(35., 71., 690., 336.);
    match &*entry.content {
        Content::Files(urls) if crate::quicklook::show(view, rect(35., 71., 690., 307.), urls) => {
            // The path remains selectable while Quick Look renders asynchronously.
            let path = note(view, rect(35., 385., 690., 22.), &paths(urls, false), 12.5);
            path.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
            path.setSelectable(true);
            path.setAlignment(NSTextAlignment::Center);
        }
        Content::Text { .. } if entry.rgb().is_some() => {
            if let Some([r, g, b]) = entry.rgb() {
                let color = crate::card::swatch([r, g, b]);
                let fill = plate(view, rect(36., 74., 688., 270.), 14., &color);
                fill.setBorderWidth(1.);
                fill.setBorderColor(&NSColor::labelColor().colorWithAlphaComponent(0.15));
                let code = label(
                    view,
                    rect(45., 362., 250., 35.),
                    &format!("#{r:02X}{g:02X}{b:02X}"),
                    24.,
                    0.4,
                );
                code.setSelectable(true);
                let rgb = note(
                    view,
                    rect(300., 367., 412., 28.),
                    &format!("rgb({r}, {g}, {b})"),
                    18.,
                );
                rgb.setAlignment(NSTextAlignment::Right);
                rgb.setSelectable(true);
            }
        }
        Content::Image { data, .. } => {
            if let Some(image) = thumbnail(data, 1380) {
                let img = NSImageView::initWithFrame(NSImageView::alloc(view.mtm()), frame);
                img.setImage(Some(&image));
                img.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
                view.addSubview(&img);
            } else {
                note(
                    view,
                    rect(254., 214., 350., 25.),
                    "Bu görsel önizlenemiyor.",
                    16.,
                );
            }
        }
        content => {
            let body = match content {
                Content::Text { plain, .. } => Cow::Borrowed(plain.as_str()),
                Content::Files(urls) => Cow::Owned(paths(urls, false)),
                _ => Cow::Borrowed(""),
            };
            let scroll = NSTextView::scrollableTextView(view.mtm());
            scroll.setFrame(frame);
            scroll.setBorderType(NSBorderType::NoBorder);
            scroll.setHasVerticalScroller(true);
            scroll.setAutohidesScrollers(true);
            scroll.setDrawsBackground(false);
            if let Some(text) = scroll
                .documentView()
                .and_then(|v| v.downcast::<NSTextView>().ok())
            {
                text.setEditable(false);
                text.setSelectable(true);
                text.setRichText(false);
                text.setDrawsBackground(false);
                text.setString(&NSString::from_str(&body));
                let font = if entry.kind() == Filter::Code {
                    NSFont::monospacedSystemFontOfSize_weight(15., 0.)
                } else {
                    NSFont::systemFontOfSize(17.)
                };
                text.setFont(Some(&font));
                text.setTextColor(Some(&NSColor::labelColor()));
            }
            view.addSubview(&scroll);
        }
    }
    tool(
        view,
        target,
        PREVIOUS,
        rect(20., 435., 35., 34.),
        "arrow.left",
        "Önceki",
    );
    tool(
        view,
        target,
        NEXT,
        rect(59., 435., 35., 34.),
        "arrow.right",
        "Sonraki",
    );
    tool(
        view,
        target,
        PIN,
        rect(98., 435., 35., 34.),
        if entry.pinned { "pin.fill" } else { "pin" },
        "Sabitle veya kaldır",
    );
    tool(
        view,
        target,
        ASSIGN,
        rect(137., 435., 35., 34.),
        "folder.badge.plus",
        "Panoya ekle",
    );
    if entry.kind() == Filter::Images {
        pill(
            view,
            target,
            OCR,
            rect(198., 436., 139., 34.),
            "Metni çıkar",
            false,
        );
        pill(
            view,
            target,
            ROTATE,
            rect(346., 436., 126., 34.),
            "90° döndür",
            false,
        );
    } else if entry.kind() != Filter::Files {
        pill(
            view,
            target,
            EDIT,
            rect(188., 436., 127., 34.),
            "Düzenle   ⌘E",
            false,
        );
    }
    if entry.kind() != Filter::Images {
        pill(
            view,
            target,
            PLAIN,
            rect(410., 436., 155., 34.),
            "Düz metin   ⇧↩",
            false,
        );
    }
    pill(
        view,
        target,
        USE,
        rect(579., 436., 159., 34.),
        if direct {
            "Yapıştır   ↵"
        } else {
            "Kopyala   ↵"
        },
        true,
    );
}
