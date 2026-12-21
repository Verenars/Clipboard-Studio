//! Horizontal clipboard shelf on the screen under the pointer.
use super::{
    card::{Card, Icons},
    widgets::*,
};
use crate::{action::*, native::Target};

use objc2::{MainThreadOnly, runtime::ProtocolObject};
use objc2_app_kit::*;
use objc2_foundation::{NSRect, NSSize, NSString, ns_string};

mod layout;
mod render;
pub use layout::{Layout, screen};

pub struct Shelf {
    pub search: Obj<NSSearchField>,
    pub filters: Obj<NSPopUpButton>,
    buttons: Vec<(Obj<NSButton>, Obj<NSBox>)>,
    pub boards: Obj<NSPopUpButton>,
    names: Vec<String>,
    locks: Vec<String>,
    card_area: Obj<Surface>,
    card_size: NSSize,
    compact: bool,
    cards: Vec<Card>,
    apps: Icons,
    empty: Option<EmptyState>,
    count: Obj<NSTextField>,
    info: Obj<NSTextField>,
    pause: Obj<NSButton>,
    smart: Obj<NSButton>,
    use_button: Obj<NSButton>,
    stack: Obj<NSButton>,
    tools: Vec<Obj<NSButton>>,
}

/// Construct the application icon and labels only when the first empty result
/// is displayed. They can be reused as the search field changes.
struct EmptyState {
    view: Obj<Surface>,
    heading: Obj<NSTextField>,
    detail: Obj<NSTextField>,
}

impl EmptyState {
    fn new(area: &NSView) -> Self {
        let size = area.bounds().size;
        let width = size.width - 36.;
        let view = surface(area, rect(18., 0., width, size.height));
        let center = size.height / 2.;
        let img = NSImageView::initWithFrame(
            NSImageView::alloc(area.mtm()),
            rect(width / 2. - 31., center - 74., 62., 62.),
        );
        img.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        img.setImage(
            NSApplication::sharedApplication(area.mtm())
                .applicationIconImage()
                .as_deref(),
        );
        view.addSubview(&img);
        let heading = label(&view, rect(0., center - 1., width, 30.), "", 20., 0.32);
        let detail = note(&view, rect(0., center + 33., width, 25.), "", 14.);
        for field in [&heading, &detail] {
            field.setAlignment(NSTextAlignment::Center);
        }
        Self {
            view,
            heading,
            detail,
        }
    }
}

fn search_field(view: &NSView, target: &Target, x: f64, width: f64) -> Obj<NSSearchField> {
    let search = NSSearchField::new(view.mtm());
    search.setControlSize(NSControlSize::Large);
    search.setPlaceholderString(Some(if width < 165. {
        ns_string!("Ara")
    } else {
        ns_string!("Panoda ara")
    }));
    // A search may contain private clipboard text. Disable both AppKit's
    // recent-search menu and its optional UserDefaults persistence.
    search.setSearchMenuTemplate(None);
    search.setRecentsAutosaveName(None);
    search.setMaximumRecents(0);
    search.setSendsWholeSearchString(false);
    search.setSendsSearchStringImmediately(true);
    search.setToolTip(Some(ns_string!(
        "⌘F   ·   app:Safari   tür:kod   son:7g   pano:İş   ad:taslak"
    )));
    let height = search
        .sizeThatFits(NSSize::new(width, 35.))
        .height
        .clamp(28., 35.);
    search.setFrame(rect(x, ((59. - height) / 2.).round(), width, height));
    // SAFETY: The app retains Target for the entire lifetime of the field.
    // Its NSSearchFieldDelegate uses the existing text-change notifications.
    unsafe { search.setDelegate(Some(ProtocolObject::from_ref(target))) };
    view.addSubview(&search);
    search
}

fn separator(view: &NSView, x: f64) {
    let frame = rect(x, 20., 1., 19.);
    let line = NSBox::initWithFrame(NSBox::alloc(view.mtm()), frame);
    line.setBoxType(NSBoxType::Separator);
    line.setFrame(frame);
    view.addSubview(&line);
}

fn toolbar_button(
    view: &NSView,
    target: &Target,
    tag: isize,
    frame: NSRect,
    glyph: &str,
    hint: &str,
) -> Obj<NSButton> {
    let button = tool(view, target, tag, frame, glyph, hint);
    button.setBezelStyle(NSBezelStyle::Toolbar);
    button.setShowsBorderOnlyWhileMouseInside(true);
    button
}

impl Shelf {
    pub fn new(view: &NSView, target: &Target, layout: &Layout, compact: bool) -> Self {
        let w = layout.frame.size.width;
        let h = layout.frame.size.height;
        let wide = w >= 1110.;
        // The window owns the resize gesture. This marker has no button
        // target and never enters the keyboard focus order.
        plate(
            view,
            rect((w / 2.).round() - 24., 4., 48., 4.),
            2.,
            &NSColor::tertiaryLabelColor(),
        );
        let mut buttons = Vec::new();
        let mut x = 20.;
        let features = [
            ("clock.arrow.circlepath", "Geçmiş"),
            ("pin.fill", "Sabitler"),
            ("text.alignleft", "Metin"),
            ("link", "Bağlantı"),
            ("chevron.left.forwardslash.chevron.right", "Kod"),
            ("photo", "Görsel"),
            ("folder", "Dosya"),
        ];
        let board_width = if wide { 142. } else { 105. };
        let boards = popup(
            view,
            target,
            BOARDS,
            rect(if wide { 255. } else { 104. }, 14., board_width, 31.),
        );
        boards.setToolTip(Some(ns_string!("Kartı bir panoya eklemek için ⇧⌘N")));
        set_name(&boards, "Panolar");
        for (i, (glyph, title)) in features.into_iter().enumerate() {
            if i == 2 {
                x = if wide { 255. } else { 104. } + board_width + 12.;
                separator(view, x);
                x += 12.;
            }
            let width = if i < 2 && wide { 110. } else { 38. };
            let area = rect(x, 13., width, 33.);
            let bg = plate(view, area, 16.5, &tint().colorWithAlphaComponent(0.16));
            let b = toolbar_button(view, target, TAB + i as isize, area, glyph, title);
            if i < 2 && wide {
                b.setTitle(&NSString::from_str(&format!("  {title}")));
                b.setImagePosition(NSCellImagePosition::ImageLeading);
                b.setImageHugsTitle(true);
            }
            buttons.push((b, bg));
            x += width + 3.;
        }
        separator(view, x + 7.);
        x += 18.;
        toolbar_button(
            view,
            target,
            NEW,
            rect(x, 13., 34., 33.),
            "plus.circle",
            "Yeni metin  ⌘N",
        );
        x += 39.;
        let smart = toolbar_button(
            view,
            target,
            SMART,
            rect(x, 13., 34., 33.),
            "sparkles",
            "Önceki uygulamaya göre öner  ⌘J",
        );
        if w < 909. {
            smart.setHidden(true)
        } else {
            x += 39.;
        }
        let sw = (w - x - 190.).clamp(102., 315.);
        let search = search_field(view, target, w - sw - 176., sw);
        let filters = super::filters::control(view, target, rect(w - 169., 12., 36., 34.));
        let pause = toolbar_button(
            view,
            target,
            PAUSE,
            rect(w - 129., 12., 36., 34.),
            "pause.circle",
            "Kaydı duraklat  ⌘T",
        );
        toolbar_button(
            view,
            target,
            SETTINGS,
            rect(w - 89., 12., 36., 34.),
            "gearshape",
            "Ayarlar  ⌘,",
        );
        toolbar_button(
            view,
            target,
            CLOSE,
            rect(w - 50., 12., 36., 34.),
            "xmark",
            "Kapat  Esc",
        );
        // Keep the card region between toolbar and footer in the view tree
        // even when its controls are populated after the first capture.
        let card_area = surface(view, rect(0., 59., w, layout.card_height));
        let count = label(view, rect(25., h - 34., 106., 20.), "", 13., 0.23);
        let info = note(view, rect(133., h - 34., w - 641., 20.), "", 12.5);
        let stack = pill(
            view,
            target,
            STACK,
            rect(w - 501., h - 40., 99., 30.),
            "Sıra",
            false,
        );
        stack.setToolTip(Some(ns_string!("Yapıştırma sırası  ⇧⌘C ile kart ekleyin")));
        tool(
            view,
            target,
            MORE,
            rect(w - 391., h - 42., 36., 34.),
            "ellipsis.circle",
            "Tüm işlemler",
        );
        let mut tools = vec![];
        for (idx, (action, glyph, hint)) in [
            (PREVIEW, "eye", "Önizle  Boşluk"),
            (ASSIGN, "folder.badge.plus", "Panoya ekle  ⇧⌘N"),
            (PLAIN, "textformat", "Düz metin olarak kullan  ⇧↩"),
            (DELETE, "trash", "Geçmişten sil  ⌫"),
        ]
        .into_iter()
        .enumerate()
        {
            tools.push(tool(
                view,
                target,
                action,
                rect(w - 345. + idx as f64 * 41., h - 42., 36., 34.),
                glyph,
                hint,
            ));
        }
        let use_button = pill(
            view,
            target,
            USE,
            rect(w - 166., h - 41., 144., 32.),
            "Kopyala   ↵",
            true,
        );
        Self {
            search,
            filters,
            buttons,
            boards,
            names: vec![],
            locks: vec![],
            card_area,
            card_size: NSSize::new(layout.card_width, layout.card_height),
            compact,
            cards: Vec::new(),
            apps: Icons::new(),
            empty: None,
            count,
            info,
            pause,
            use_button,
            smart,
            stack,
            tools,
        }
    }
}
