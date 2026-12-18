//! Manual integration fixture. Launch with --board NAME, where NAME is the
//! sender's unique AppKit pasteboard. Never invoke the standard paste action.

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::{Retained, autoreleasepool},
};
use objc2_app_kit::*;
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, ns_string};
use std::{cell::Cell, io::Write};

const EXPECTED: &str = "Clipboard Studio • Tek tık 42";

struct State {
    board: Retained<NSPasteboard>,
    editor: Retained<NSTextView>,
    status: Retained<NSTextField>,
    count: Cell<usize>,
}

define_class!(
    // SAFETY: A main-thread NSWindow. The window owns all its state and
    // the selectors below have their original AppKit signatures.
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClipboardStudioPasteReceiver"]
    #[ivars = State]
    struct Receiver;
    impl Receiver {
        #[unsafe(method(performKeyEquivalent:))]
        fn equivalent(&self, event: &NSEvent) -> bool {
            self.handle_key(event)
        }

        #[unsafe(method(sendEvent:))]
        fn send(&self, event: &NSEvent) {
            // Consume the shortcut here if AppKit sends a keyDown directly.
            // No contextual menu or command shortcut may use the system pasteboard.
            if self.handle_key(event) || event.r#type() == NSEventType::RightMouseDown
                || event.modifierFlags().contains(NSEventModifierFlags::Control) {
                return;
            }
            // SAFETY: Forward the event to the inherited NSWindow handler.
            unsafe { let _: () = msg_send![super(self), sendEvent:event]; }
        }

        #[unsafe(method(close))]
        fn close_receiver(&self) {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
    }
);

impl Receiver {
    fn handle_key(&self, event: &NSEvent) -> bool {
        if event.r#type() != NSEventType::KeyDown {
            return false;
        }
        let flags = event.modifierFlags();
        let cmd = flags.contains(NSEventModifierFlags::Command);
        if event.keyCode() == 53 || (cmd && matches!(event.keyCode(), 12 | 13)) {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
            return true;
        }
        if !cmd {
            return false;
        }
        if self.isKeyWindow()
            && event.keyCode() == 9
            && !event.isARepeat()
            && !flags.intersects(
                NSEventModifierFlags::Shift
                    | NSEventModifierFlags::Control
                    | NSEventModifierFlags::Option,
            )
        {
            let state = self.ivars();
            let count = state.count.get() + 1;
            state.count.set(count);
            let inserted = state.editor.readSelectionFromPasteboard(&state.board);
            let exact = state.editor.string().to_string() == EXPECTED;
            let success = inserted && exact && count == 1;
            let result = if success {
                "Başarılı"
            } else {
                "Başarısız"
            };
            state.status.setStringValue(&NSString::from_str(&format!(
                "{result}   •   ⌘V sayısı {count}"
            )));
            let color = if success {
                NSColor::systemGreenColor()
            } else {
                NSColor::systemRedColor()
            };
            state.status.setTextColor(Some(&color));
            println!("RESULT success={success} count={count} exact={exact} inserted={inserted}");
            let _ = std::io::stdout().flush();
        }
        true
    }
}

fn unique_board(name: &str) -> bool {
    name.strip_prefix("CFPasteboardUnique-").is_some_and(|hex| {
        (1..=16).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

fn main() -> Result<(), &'static str> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [flag, name] = args.as_slice() else {
        return Err("--board NAME gerekli.");
    };
    if flag != "--board" || !unique_board(name) {
        return Err("Yalnızca benzersiz bir test panosu kabul edilir.");
    }
    let mtm = MainThreadMarker::new().ok_or("Ana iş parçacığı gerekli.")?;
    autoreleasepool(|_| {
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        let board = NSPasteboard::pasteboardWithName(&NSString::from_str(name));
        if board.name().to_string() != *name {
            return Err("Test panosu eşleşmedi.");
        }
        let rect = |x, y, w, h| NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
        let editor = NSTextView::initWithFrame(NSTextView::alloc(mtm), rect(20., 20., 530., 92.));
        editor.setRichText(false);
        editor.setEditable(true);
        editor.setImportsGraphics(false);
        editor.setFont(Some(&NSFont::systemFontOfSize(20.)));
        editor.setTextContainerInset(NSSize::new(10., 12.));
        editor.unregisterDraggedTypes();
        let status =
            NSTextField::labelWithString(ns_string!("Özel test panosu   •   ⌘V bekleniyor"), mtm);
        status.setFrame(rect(20., 128., 530., 28.));
        status.setFont(Some(&NSFont::systemFontOfSize_weight(17., 0.3)));
        let state = State {
            board,
            editor,
            status,
            count: Cell::new(0),
        };
        let alloc = Receiver::alloc(mtm).set_ivars(state);
        let mask = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable;
        // SAFETY: Use NSWindow's designated initializer. The retained Rust
        // handle owns the window until the event loop exits.
        let window: Retained<Receiver> = unsafe {
            let window: Retained<Receiver> = msg_send![super(alloc), initWithContentRect:rect(0.,0.,570.,172.),styleMask:mask,backing:NSBackingStoreType::Buffered,defer:false];
            window.setReleasedWhenClosed(false);
            window
        };
        window.setTitle(ns_string!("Studio Paste Receiver"));
        let view = window.contentView().ok_or("Pencere oluşturulamadı.")?;
        view.addSubview(&window.ivars().status);
        view.addSubview(&window.ivars().editor);
        window.center();
        window.makeKeyAndOrderFront(None);
        window.makeFirstResponder(Some(&window.ivars().editor));
        app.activate();
        println!("READY");
        let _ = std::io::stdout().flush();
        app.run();
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::unique_board;

    #[test]
    fn permits_only_the_generated_board_name_format() {
        assert!(unique_board("CFPasteboardUnique-1abc23ef456"));
        for name in [
            "NSGeneralPboard",
            "general",
            "",
            "CFPasteboardUnique-",
            "CFPasteboardUnique-abc/xyz",
        ] {
            assert!(!unique_board(name));
        }
    }
}
