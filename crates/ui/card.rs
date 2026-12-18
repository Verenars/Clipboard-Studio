//! Recycled card views are created on demand up to the visible slot count.
//! A selection change never re-decodes the same image.
use super::{thumbnail::thumbnail, widgets::*};
use crate::{action::*, native::Target};
use clipboard_core::{Content, Entry, Filter};
use clipboard_presentation::{age, caption, size_label};
use objc2::{AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_app_kit::*;
use objc2_foundation::{NSRect, NSString, NSURL, ns_string};
use std::collections::HashMap;

pub type Icons = HashMap<String, Retained<NSImage>>;

fn spec(kind: Filter) -> (&'static str, &'static str, Obj<NSColor>) {
    let (name, symbol, (r, g, b)) = match kind {
        Filter::Images => ("Görsel", "photo", (0.04, 0.53, 0.49)),
        Filter::Files => ("Dosya", "folder.fill", (0.77, 0.39, 0.10)),
        Filter::Code => (
            "Kod",
            "chevron.left.forwardslash.chevron.right",
            (0.37, 0.29, 0.79),
        ),
        Filter::Links => ("Bağlantı", "link", (0.07, 0.42, 0.81)),
        _ => ("Metin", "text.alignleft", (0.73, 0.23, 0.42)),
    };
    (
        name,
        symbol,
        NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.),
    )
}

pub fn description(entry: &Entry) -> String {
    match &*entry.content {
        Content::Text { plain, rich } => {
            if let Some([r, g, b]) = entry.rgb() {
                return format!("Renk   ·   #{r:02X}{g:02X}{b:02X}   ·   rgb({r}, {g}, {b})");
            }
            let format = if rich.is_some() {
                "Biçimli metin"
            } else {
                spec(entry.kind()).0
            };
            format!(
                "{format}   ·   {} karakter   ·   {}",
                plain.chars().count(),
                size_label(plain.len())
            )
        }
        Content::Image { .. } => caption(entry),
        Content::Files(urls) => format!("{} dosya", urls.len()),
    }
}

pub fn paths(urls: &[String], names: bool) -> String {
    urls.iter()
        .map(|raw| {
            let url = NSURL::URLWithString(&NSString::from_str(raw));
            let value = url.and_then(|url| {
                if names {
                    url.lastPathComponent()
                } else {
                    url.path()
                }
            });
            value.map_or_else(|| raw.clone(), |s| s.to_string())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

define_class!(
    // SAFETY: A main-thread layer of the card. AppKit invokes drawRect:
    // with an active graphics context. Only a value-type filter is stored.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClipboardStudioBand"]
    #[ivars = std::cell::Cell<Filter>]
    struct Band;
    impl Band {
        #[unsafe(method(drawRect:))]
        fn draw(&self,_dirty:NSRect){
            let kind=self.ivars().get();
            let (_,_,base)=spec(kind);
            let hue=match kind {
                Filter::Code=>NSColor::systemBlueColor(),
                Filter::Files=>NSColor::systemOrangeColor(),
                Filter::Links=>NSColor::systemTealColor(),
                Filter::Images=>NSColor::systemGreenColor(),
                _=>NSColor::systemPinkColor()
            };
            let end=base.blendedColorWithFraction_ofColor(0.42,&hue).unwrap_or_else(||base.clone());
            let f=self.bounds();
            let path=NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect(0.,-17.,f.size.width,f.size.height+17.),16.,16.);
            if let Some(gradient)=NSGradient::initWithStartingColor_endingColor(NSGradient::alloc(),&base,&end){
                gradient.drawInBezierPath_angle(&path,8.);
            }else{base.setFill();path.fill();}
        }
    }
);

pub(super) fn swatch([r, g, b]: [u8; 3]) -> Obj<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(
        f64::from(r) / 255.,
        f64::from(g) / 255.,
        f64::from(b) / 255.,
        1.,
    )
}

pub struct Card {
    root: Obj<Surface>,
    border: Obj<NSBox>,
    header: Obj<Band>,
    swatch: Obj<NSBox>,
    lead: Obj<NSImageView>,
    area: NSRect,
    kind: Obj<NSTextField>,
    symbol: Obj<NSImageView>,
    time: Obj<NSTextField>,
    pin: Obj<NSButton>,
    text: Obj<NSTextField>,
    photo: Obj<NSImageView>,
    source: Obj<NSTextField>,
    app_icon: Obj<NSImageView>,
    key: Obj<NSTextField>,
    action: Obj<NSButton>,
    last: Option<u64>,
    selected: bool,
    compact: bool,
}

impl Card {
    pub fn new(view: &NSView, target: &Target, slot: usize, frame: NSRect, compact: bool) -> Self {
        let root = surface(view, frame);
        let w = frame.size.width;
        let h = frame.size.height;
        let hh = if compact { 44. } else { 58. };
        let border = plate(&root, rect(0., 0., w, h), 21., &NSColor::clearColor());
        border.setHidden(true);
        border.setBorderColor(&NSColor::controlAccentColor());
        border.setBorderWidth(3.);
        let body = plate(
            &root,
            rect(5., 5., w - 10., h - 10.),
            16.,
            &NSColor::controlBackgroundColor(),
        );
        body.setBorderWidth(1.);
        body.setBorderColor(&NSColor::labelColor().colorWithAlphaComponent(0.09));
        let frame = rect(5., 5., w - 10., hh);
        let alloc = Band::alloc(view.mtm()).set_ivars(std::cell::Cell::new(Filter::Text));
        // SAFETY: All ivars are initialized before calling NSView's designated initializer.
        let header: Obj<Band> = unsafe { msg_send![super(alloc),initWithFrame:frame] };
        header.setClipsToBounds(true);
        root.addSubview(&header);
        let white = NSColor::whiteColor();
        let symbol = icon(&root, rect(20., hh / 2. - 5., 20., 20.), "doc", &white);
        let kind = label(
            &root,
            rect(49., if compact { 17. } else { 13. }, w - 103., 22.),
            "",
            15.,
            0.30,
        );
        kind.setTextColor(Some(&white));
        let time = label(&root, rect(49., 34., w - 103., 18.), "", 11.5, 0.08);
        time.setTextColor(Some(&white.colorWithAlphaComponent(0.88)));
        time.setHidden(compact);
        let area = rect(20., hh + 18., w - 40., h - hh - 65.);
        let swatch = plate(
            &root,
            rect(20., hh + 18., w - 40., h - hh - 97.),
            10.,
            &tint(),
        );
        swatch.setHidden(true);
        let lead = icon(&root, rect(20., hh + 18., 34., 34.), "globe", &tint());
        lead.setHidden(true);
        let text = NSTextField::wrappingLabelWithString(ns_string!(""), view.mtm());
        text.setFrame(area);
        text.setMaximumNumberOfLines(if compact { 3 } else { 7 });
        text.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
        text.setSelectable(false);
        root.addSubview(&text);
        let photo = NSImageView::initWithFrame(
            NSImageView::alloc(view.mtm()),
            rect(14., hh + 12., w - 28., h - hh - 60.),
        );
        photo.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        photo.setAnimates(false);
        root.addSubview(&photo);
        plate(&root, rect(20., h - 40., w - 40., 1.), 0., &soft());
        plate(&root, rect(w - 55., h - 34., 38., 23.), 7., &soft());
        let app_icon = icon(&root, rect(19., h - 32., 19., 19.), "app.dashed", &muted());
        let source = note(&root, rect(44., h - 31., w - 111., 18.), "", 12.);
        let key = label(&root, rect(w - 56., h - 31., 39., 18.), "", 12., 0.22);
        key.setStringValue(&NSString::from_str(&format!("⌘{}", slot + 1)));
        key.setAlignment(NSTextAlignment::Center);
        key.setTextColor(Some(&muted()));
        let action = button(
            &root,
            target,
            ROW + slot as isize,
            rect(4., 4., w - 8., h - 8.),
            "",
        );
        action.setTransparent(true);

        let pin = tool(
            &root,
            target,
            ROW + 50 + slot as isize,
            rect(w - 45., hh / 2. - 11., 32., 32.),
            "pin",
            "Sabitle veya kaldır  ⌘P",
        );
        pin.setContentTintColor(Some(&white));
        Self {
            root,
            border,
            header,
            lead,
            swatch,
            area,
            kind,
            symbol,
            time,
            pin,
            text,
            photo,
            source,
            app_icon,
            key,
            action,
            last: None,
            selected: false,
            compact,
        }
    }

    pub fn hit(&self, event: &NSEvent) -> Option<Obj<NSView>> {
        if self.root.isHidden() {
            return None;
        }
        let pt = self
            .root
            .convertPoint_fromView(event.locationInWindow(), None);
        let f = self.root.bounds();
        if pt.x < 4. || pt.y < 4. || pt.x > f.size.width - 4. || pt.y > f.size.height - 4. {
            return None;
        }
        let pin = self.pin.frame();
        if pt.x >= pin.origin.x
            && pt.x <= pin.origin.x + pin.size.width
            && pt.y >= pin.origin.y
            && pt.y <= pin.origin.y + pin.size.height
        {
            return None;
        }
        Some(self.root.clone().into_super())
    }

    pub fn set_click_hint(&self, single: bool, direct: bool) {
        let hint = if direct {
            ns_string!("Yapıştırmak için tıklayın. Çoklu seçim için ⌘ veya ⇧ kullanın.")
        } else if single {
            ns_string!("Kopyalamak için tıklayın. Doğrudan yapıştırmak için macOS izni gerekir.")
        } else {
            ns_string!("Seçmek için tıklayın, kopyalamak için çift tıklayın.")
        };
        self.action.setToolTip(Some(hint));
    }

    pub fn id(&self) -> Option<u64> {
        self.last
    }

    pub fn relocate(&self, slot: usize) {
        let mut origin = self.root.frame().origin;
        origin.x = 18. + (self.root.frame().size.width + 10.) * slot as f64;
        self.root.setFrameOrigin(origin);
        self.action.setTag(ROW + slot as isize);
        self.pin.setTag(ROW + 50 + slot as isize);
        self.key
            .setStringValue(&NSString::from_str(&format!("⌘{}", slot + 1)));
    }

    pub fn select(&mut self, selected: bool) {
        if self.selected == selected {
            return;
        }
        self.selected = selected;
        self.border.setHidden(!selected);
        self.key
            .setTextColor(Some(&*if selected { tint() } else { muted() }));
    }

    pub fn clear(&mut self) {
        if self.last.take().is_none() {
            return;
        }
        self.root.setHidden(true);
        self.photo.setImage(None);
        self.text.setStringValue(ns_string!(""));
        self.action.setTitle(ns_string!(""));
        self.source.setStringValue(ns_string!(""));
        self.kind.setStringValue(ns_string!(""));
        self.app_icon.setImage(None);
    }

    pub fn update(&mut self, entry: &Entry, selected: bool, now: u64, apps: &Icons) {
        self.root.setHidden(false);
        self.select(selected);
        self.time.setStringValue(&NSString::from_str(&age(
            now.saturating_sub(entry.timestamp)
        )));
        self.pin
            .setImage(symbol(if entry.pinned { "pin.fill" } else { "pin" }, 14.).as_deref());
        let app = if entry.board.is_empty() {
            entry.source.clone()
        } else {
            format!("{}  ·  {}", entry.source, entry.board)
        };
        self.source.setStringValue(&NSString::from_str(&app));
        let icon = apps
            .get(&entry.source)
            .cloned()
            .or_else(|| symbol("app.dashed", 16.));
        self.app_icon.setImage(icon.as_deref());
        let (name, glyph, color) = spec(entry.kind());
        let rgb = entry.rgb();
        let name = if rgb.is_some() {
            "Renk"
        } else if entry.kind() == Filter::Text
            && matches!(&*entry.content, Content::Text { rich: Some(_), .. })
        {
            "Biçimli metin"
        } else {
            name
        };
        let title = if entry.label.is_empty() {
            name
        } else {
            &entry.label
        };
        self.kind.setStringValue(&NSString::from_str(title));
        self.action
            .setTitle(&NSString::from_str(&format!("{title} • {}", entry.source)));
        if self.last == Some(entry.id) {
            return;
        }
        self.last = Some(entry.id);
        self.header.ivars().set(entry.kind());
        self.header.setNeedsDisplay(true);
        self.text.setFrame(self.area);
        self.lead.setHidden(true);
        self.swatch.setHidden(true);
        if !self.compact && matches!(entry.kind(), Filter::Files | Filter::Links) {
            let mut area = self.area;
            self.lead.setImage(
                symbol(
                    if entry.kind() == Filter::Links {
                        "globe"
                    } else {
                        "doc.fill"
                    },
                    24.,
                )
                .as_deref(),
            );
            self.lead.setContentTintColor(Some(&color));
            self.lead.setHidden(false);
            area.origin.y += 45.;
            area.size.height -= 45.;
            self.text.setFrame(area);
        }
        self.symbol.setImage(symbol(glyph, 16.).as_deref());
        self.photo.setImage(None);
        let mut large = false;
        let value = match &*entry.content {
            Content::Text { plain, .. } => {
                let sample: String = plain.trim().chars().take(430).collect();
                if let Some(rgb) = rgb {
                    let color = swatch(rgb);
                    self.swatch.setFillColor(&color);
                    self.swatch.setHidden(false);
                    let mut area = self.area;
                    area.origin.y += area.size.height - 24.;
                    area.size.height = 24.;
                    self.text.setFrame(area);
                    self.swatch.setToolTip(Some(&NSString::from_str(&format!(
                        "RGB  {}   {}   {}",
                        rgb[0], rgb[1], rgb[2]
                    ))));
                }
                large = sample.chars().count() < 62;
                sample
            }
            Content::Files(urls) => paths(&urls[..urls.len().min(7)], true),
            Content::Image { data, .. } => {
                if let Some(bitmap) = thumbnail(data, if self.compact { 448 } else { 560 }) {
                    self.photo.setImage(Some(&bitmap));
                    String::new()
                } else {
                    caption(entry)
                }
            }
        };
        let font = match entry.kind() {
            Filter::Code => NSFont::monospacedSystemFontOfSize_weight(12., 0.),
            Filter::Links => NSFont::systemFontOfSize_weight(15., 0.2),
            _ if large && !self.compact => NSFont::systemFontOfSize_weight(19., 0.21),
            _ => NSFont::systemFontOfSize(14.),
        };
        let ink = if entry.kind() == Filter::Links {
            NSColor::linkColor()
        } else {
            NSColor::labelColor()
        };
        self.text.setTextColor(Some(&ink));
        self.text.setFont(Some(&font));
        self.text.setStringValue(&NSString::from_str(&value));
    }
}
