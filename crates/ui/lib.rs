//! A nonactivating panel keeps the previous application in front. All
//! clipboard and keyboard actions are scoped to this window.
pub mod action;
mod events;
mod native;

pub use events::Events;
pub use native::{Native, Selection, Target};

mod card;
mod editor;
mod filters;
pub use filters::filters;
mod pages;
mod quicklook;
mod shelf;
mod thumbnail;
mod widgets;

use action::*;
use clipboard_core::History;
use clipboard_presentation::Browse;
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::*;
use objc2_foundation::{NSRect, NSString, ns_string};
use shelf::{Layout, Shelf};
use widgets::*;

define_class!(
    // SAFETY: NSPanel subclass, instantiated and used on the main thread only.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClipboardStudioPanel"]
    #[ivars = &'static Events]
    struct Window;
    impl Window {
        #[unsafe(method(canBecomeKeyWindow))]
        fn key(&self) -> bool { true }

        #[unsafe(method(resignKeyWindow))]
        fn resign(&self) {
            // SAFETY: forward the inherited void method with its original arguments.
            unsafe { let _: () = msg_send![super(self), resignKeyWindow]; }
            (self.ivars().lost_focus)();
        }

        #[unsafe(method(sendEvent:))]
        fn send(&self, e: &NSEvent) {
            if e.r#type()==NSEventType::KeyDown && (self.ivars().key)(e) { return }
            if matches!(e.r#type(),NSEventType::LeftMouseDown|NSEventType::LeftMouseUp|NSEventType::RightMouseDown|NSEventType::LeftMouseDragged) && (self.ivars().mouse)(e) {return}
            if e.r#type()==NSEventType::ScrollWheel && (self.ivars().scroll)(e) { return }
            // SAFETY: NSEvent comes from the window server; NSPanel processes
            // field editing, pointer tracking and scrolling normally.
            unsafe { let _: () = msg_send![super(self),sendEvent:e]; }
        }

        #[unsafe(method(performKeyEquivalent:))]
        fn equivalent(&self, e:&NSEvent)->bool {
            if e.r#type()==NSEventType::KeyDown && e.modifierFlags().contains(NSEventModifierFlags::Command) && (self.ivars().key)(e) { true } else {
            // SAFETY: Forward unhandled shortcuts to NSPanel's implementation.
            unsafe { msg_send![super(self),performKeyEquivalent:e] } }
        }
    }
);

pub enum Page {
    Shelf(Box<Shelf>),
    Settings(pages::Preferences),
    Board(pages::Board),
    Preview,
    Editor(editor::Editor),
}

// Payloads are immutable for an ID. Duplicate captures can change the
// displayed source without changing that ID. Age is not shown in previews.
struct PreviewKey {
    id: u64,
    source: Box<str>,
    pinned: bool,
    direct: bool,
    dark: bool,
}

pub struct Panel {
    window: Obj<Window>,
    pub page: Page,
    preview: Option<PreviewKey>,
}

impl Panel {
    pub fn new(target: &Target) -> Self {
        let mtm = target.mtm();
        let allocated = Window::alloc(mtm).set_ivars(*target.ivars());
        let mask = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let initial = rect(0., 0., 780., 350.);
        // SAFETY: NSPanel inherits NSWindow's designated initializer. Rust
        // retains the window and manages the last release, not AppKit.
        let window: Obj<Window> = unsafe {
            let window: Obj<Window> = msg_send![super(allocated),initWithContentRect:initial,styleMask:mask,backing:NSBackingStoreType::Buffered,defer:false];
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitle(ns_string!("Clipboard Studio"));
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(true);
        window.setHidesOnDeactivate(false);
        window.setLevel(NSFloatingWindowLevel);
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        Self {
            window,
            page: Page::Preview,
            preview: None,
        }
    }

    /// Every page shares the window's undo manager. Actions recorded by a
    /// removed text view would otherwise consume the next page's first ⌘Z.
    fn leave_page(&mut self) {
        self.preview = None;
        self.window.makeFirstResponder(None);
        if let Some(manager) = self.window.undoManager() {
            manager.removeAllActions();
        }
    }

    fn replace(&mut self, frame: NSRect) -> Obj<Surface> {
        self.leave_page();
        if self.window.styleMask().contains(NSWindowStyleMask::Titled) {
            self.window.setStyleMask(
                NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            );
            self.window.setTitle(ns_string!("Clipboard Studio"));
            self.window.setOpaque(false);
            self.window.setBackgroundColor(Some(&NSColor::clearColor()));
        }
        let local = rect(0., 0., frame.size.width, frame.size.height);
        let glass =
            NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(self.window.mtm()), local);
        glass.setCornerRadius(27.);
        let container = NSView::initWithFrame(NSView::alloc(self.window.mtm()), local);
        glass.setContentView(Some(&container));
        let body = surface(&container, local);
        // Select the panel material from the app appearance, not the last
        // drawing context. They can differ during an appearance transition.
        let material = if dark(&body) {
            NSColor::colorWithSRGBRed_green_blue_alpha(0.115, 0.12, 0.145, 0.93)
        } else {
            NSColor::colorWithSRGBRed_green_blue_alpha(0.915, 0.923, 0.948, 0.89)
        };
        plate(&body, local, 27., &material);
        self.window.setFrame_display(frame, false);
        self.window.setContentView(Some(&glass));
        body
    }

    fn center(&mut self, width: f64, height: f64) -> Obj<Surface> {
        let f = shelf::screen(self.window.mtm());
        self.replace(rect(
            f.origin.x + ((f.size.width - width) * 0.5).floor(),
            f.origin.y + ((f.size.height - height) * 0.5).floor(),
            width,
            height,
        ))
    }

    pub fn show(&self) {
        // The application may have hidden itself to give up the focus.
        let app = NSApplication::sharedApplication(self.window.mtm());
        if app.isHidden() {
            app.unhideWithoutActivation();
        }
        self.window.makeKeyAndOrderFront(None);
        let responder: &NSResponder = match &self.page {
            Page::Board(page) => &page.name,
            Page::Editor(page) => &page.text,
            Page::Shelf(_) | Page::Settings(_) | Page::Preview => &self.window,
        };
        self.window.makeFirstResponder(Some(responder));
    }
    pub fn hide(&self) {
        self.window.orderOut(None);
        // A window server transition can outlive this panel. Release the
        // thumbnail and editor hierarchy immediately after leaving the screen.
        self.window.setContentView(None);
    }
    pub fn visible(&self) -> bool {
        self.window.isVisible()
    }

    /// Check the attached view hierarchy during the private AppKit smoke test.
    pub fn has_file_preview(&self) -> bool {
        fn contains_view(view: &NSView, class: &objc2::runtime::AnyClass) -> bool {
            use objc2_foundation::NSObjectProtocol;
            view.isKindOfClass(class)
                || view
                    .subviews()
                    .iter()
                    .any(|child| contains_view(&child, class))
        }
        objc2::runtime::AnyClass::get(c"QLPreviewView").is_some_and(|class| {
            self.window
                .contentView()
                .is_some_and(|view| contains_view(&view, class))
        })
    }

    pub fn shelf(&mut self, target: &Target, history: &History, b: &mut Browse) {
        let layout = Layout::new(
            target.mtm(),
            history.settings.compact,
            history.items().len(),
        );
        b.slots = layout.slots;
        b.select(b.selected);
        let body = self.replace(layout.frame);
        let shelf = Shelf::new(&body, target, &layout, history.settings.compact);
        shelf.search.setStringValue(&NSString::from_str(&b.query));
        self.page = Page::Shelf(Box::new(shelf));
    }

    pub fn settings(
        &mut self,
        target: &Target,
        history: &History,
        status: &str,
        login_enabled: bool,
        archive_unreadable: bool,
    ) {
        self.leave_page();
        if !self.window.styleMask().contains(NSWindowStyleMask::Titled) {
            self.window.setStyleMask(
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::NonactivatingPanel,
            );
            self.window
                .setTitle(ns_string!("Clipboard Studio Ayarları"));
            self.window.setOpaque(true);
            self.window
                .setBackgroundColor(Some(&NSColor::windowBackgroundColor()));
            self.window.setMovable(true);
            self.window
                .setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(target)));
            let area = shelf::screen(self.window.mtm());
            let mut frame = self
                .window
                .frameRectForContentRect(rect(0., 0., 760., 572.));
            frame.origin.x = area.origin.x + ((area.size.width - frame.size.width) / 2.).floor();
            frame.origin.y = area.origin.y + ((area.size.height - frame.size.height) / 2.).floor();
            self.window.setFrame_display(frame, false);
        }
        let local = rect(0., 0., 760., 572.);
        let container = NSView::initWithFrame(NSView::alloc(self.window.mtm()), local);
        let body = surface(&container, local);
        plate(&body, local, 0., &NSColor::windowBackgroundColor());
        plate(&body, local, 0., &soft());
        self.window.setContentView(Some(&container));
        self.page = Page::Settings(pages::Preferences::new(
            &body,
            target,
            history,
            status,
            login_enabled,
            archive_unreadable,
        ));
    }

    pub fn detail(
        &mut self,
        target: &Target,
        history: &History,
        b: &Browse,
        direct: bool,
        assign: bool,
    ) {
        if let Some(entry) = b.current().and_then(|id| history.get(id)) {
            self.page = if assign {
                let body = self.center(500., 208.);
                Page::Board(pages::Board::new(&body, target, history, entry))
            } else {
                // Keep the live text selection, scroll position and Quick Look
                // session through unrelated captures and status updates.
                if let Some(key) = &self.preview
                    && key.id == entry.id
                    && key.direct == direct
                    && key.pinned == entry.pinned
                    && key.source.as_ref() == entry.source
                    && self
                        .window
                        .contentView()
                        .is_some_and(|v| dark(&v) == key.dark)
                {
                    return;
                }
                let body = self.center(760., 486.);
                pages::preview(&body, target, entry, direct);
                self.preview = Some(PreviewKey {
                    id: entry.id,
                    source: entry.source.as_str().into(),
                    pinned: entry.pinned,
                    direct,
                    dark: dark(&body),
                });
                Page::Preview
            };
        }
    }

    pub fn editor(&self) -> Option<Obj<NSText>> {
        match &self.page {
            Page::Shelf(s) => s.search.currentEditor(),
            Page::Settings(s) => s.excluded.currentEditor(),
            Page::Board(b) => b.name.currentEditor(),
            Page::Preview | Page::Editor(_) => None,
        }
    }

    pub fn edit(
        &mut self,
        target: &Target,
        id: Option<u64>,
        rename: bool,
        value: &str,
        direct: bool,
    ) {
        let body = self.center(680., if rename { 249. } else { 450. });
        if let Some(editor) = editor::Editor::new(&body, target, id, rename, value, direct) {
            self.window.makeKeyAndOrderFront(None);
            self.window.makeFirstResponder(Some(&editor.text));
            self.page = Page::Editor(editor);
        }
    }

    /// Whether an input method or a dead key has unfinished text in a field.
    pub fn composing(&self) -> bool {
        self.window
            .firstResponder()
            .and_then(|responder| responder.downcast::<NSTextView>().ok())
            .is_some_and(|text| text.hasMarkedText())
    }

    pub fn preview_text(&self) -> Option<Obj<NSTextView>> {
        if !matches!(self.page, Page::Preview) {
            return None;
        }
        self.window.firstResponder()?.downcast::<NSTextView>().ok()
    }

    pub fn focus(&self, tag: isize) {
        if tag == FOCUS {
            self.window.makeFirstResponder(Some(&self.window));
        } else if let Page::Shelf(s) = &self.page {
            self.window.makeFirstResponder(Some(&s.search));
        }
    }
}

impl Panel {
    pub fn number(&self) -> isize {
        self.window.windowNumber()
    }

    /// Buttons, menus and switches that VoiceOver could not name. Checked on
    /// every page during the private AppKit smoke test.
    pub fn unnamed_controls(&self) -> usize {
        fn count(view: &NSView) -> usize {
            if view.isHidden() {
                return 0;
            }
            let name = view.accessibilityLabel().unwrap_or_default().to_string();
            let unnamed = if let Some(button) = view.downcast_ref::<NSButton>() {
                // AppKit names an image after its symbol, not after its action.
                let hint = button.toolTip().unwrap_or_default().to_string();
                button.title().is_empty() && (name.is_empty() || !hint.starts_with(&name))
            } else {
                view.downcast_ref::<NSSwitch>().is_some() && name.is_empty()
            };
            usize::from(unnamed) + view.subviews().iter().map(|v| count(&v)).sum::<usize>()
        }
        self.window.contentView().map_or(0, |view| count(&view))
    }

    /// Render only our own private demo view. No display or other app is read.
    pub fn demo_png(&self) -> Result<Vec<u8>, String> {
        let view = self.window.contentView().ok_or("Görünüm yok")?;
        view.displayIfNeeded();
        let bounds = view.bounds();
        let bitmap = view
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .ok_or("Görüntü oluşturulamadı")?;
        view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        // SAFETY: PNG encoding accepts an empty options dictionary. The bitmap
        // was created by this view and remains retained until encoding finishes.
        let bytes = unsafe {
            bitmap.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &objc2_foundation::NSDictionary::new(),
            )
        }
        .ok_or("PNG boş")?;
        Ok(bytes.to_vec())
    }
}
