//! AppKit event bridge. Only registered shortcuts are observed outside the panel.
mod menu;
mod status;

pub use menu::Selection;

use crate::{Events, action::*};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::ProtocolObject, sel,
};
use objc2_app_kit::*;
use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSString, NSTimer, ns_string};

define_class!(
    // SAFETY: AppKit owns no Rust borrow. Callbacks have static lifetime and run on the main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClipboardStudioTarget"]
    #[ivars = &'static Events]
    pub struct Target;
    // SAFETY: NSObject supplies NSObjectProtocol.
    unsafe impl NSObjectProtocol for Target {}
    // SAFETY: AppKit sends main-thread edit notifications to this target.
    unsafe impl NSControlTextEditingDelegate for Target {
        #[unsafe(method(controlTextDidChange:))]
        fn changed(&self, _: &NSNotification) { (self.ivars().changed)() }
    }
    // SAFETY: all additional delegate methods are optional.
    unsafe impl NSTextFieldDelegate for Target {}
    // SAFETY: NSSearchFieldDelegate inherits the text editing callbacks above.
    unsafe impl NSSearchFieldDelegate for Target {}
    // SAFETY: This delegate is only used by the search pull-down menu on the UI thread.
    unsafe impl NSMenuDelegate for Target {
        #[unsafe(method(menuNeedsUpdate:))]
        fn update_filters(&self, menu: &NSMenu) { (self.ivars().update_filters)(menu) }
    }
    // SAFETY: The delegate handles the native close button on the main thread.
    unsafe impl NSWindowDelegate for Target {
        #[unsafe(method(windowShouldClose:))]
        fn should_close(&self, _: &NSWindow) -> bool {
            (self.ivars().command)(CLOSE);
            false
        }
    }
    // SAFETY: methods match the declared application delegate selectors.
    unsafe impl NSApplicationDelegate for Target {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_launch(&self, _: &NSNotification) { (self.ivars().did_launch)() }
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopen(&self, _: &NSApplication, visible: bool) -> bool { if !visible {(self.ivars().command)(OPEN)} true }
        #[unsafe(method(applicationWillTerminate:))]
        fn terminating(&self, _: &NSNotification) { (self.ivars().flush)() }
    }
    impl Target {
        #[unsafe(method(filterTerm:))]
        fn term(&self, sender: &NSMenuItem) {
            if let Some(token) = sender.representedObject().and_then(|obj| obj.downcast::<NSString>().ok()) {
                (self.ivars().apply_filter)(&token.to_string())
            }
        }
        #[unsafe(method(switchAction:))]
        fn toggle(&self, sender: &NSSwitch) { (self.ivars().command)(sender.tag()) }
        #[unsafe(method(choose:))]
        fn choose(&self, sender: &NSButton) {
            if sender.tag()==MORE {
                if let Some(menu)=(self.ivars().items_menu)(){
                    menu.popUpMenuPositioningItem_atLocation_inView(None,objc2_foundation::NSPoint::ZERO,Some(sender));
                }
            } else {(self.ivars().command)(sender.tag());}
        }
        #[unsafe(method(menuItem:))]
        fn menu_item(&self, sender: &NSMenuItem) { (self.ivars().command)(sender.tag()) }
        #[unsafe(method(status:))]
        fn status(&self, sender: &NSStatusBarButton) {
            let right_click = NSApplication::sharedApplication(self.mtm()).currentEvent()
                .is_some_and(|e| e.r#type() == NSEventType::RightMouseUp
                    || e.modifierFlags().contains(NSEventModifierFlags::Control));
            if right_click {
                if let Some(menu) = (self.ivars().menu)() {
                    menu.popUpMenuPositioningItem_atLocation_inView(None, objc2_foundation::NSPoint::ZERO, Some(sender));
                }
            } else { (self.ivars().command)(TOGGLE) }
        }
        #[unsafe(method(paste:))]
        fn paste(&self, _: &NSTimer) { (self.ivars().deliver)() }
    }
);

pub struct Native {
    pub target: Retained<Target>,
    status: Option<Retained<NSStatusItem>>,
}

impl Native {
    pub fn new(mtm: MainThreadMarker, events: &'static Events) -> Self {
        let allocated = Target::alloc(mtm).set_ivars(events);
        // SAFETY: The callback reference is initialized before NSObject's designated initializer.
        let target: Retained<Target> = unsafe { msg_send![super(allocated), init] };
        NSApplication::sharedApplication(mtm).setDelegate(Some(ProtocolObject::from_ref(&*target)));
        Self {
            target,
            status: None,
        }
    }

    // Build the menu-bar window once AppKit has finished setting up the
    // application. No status item is needed during history restoration.
    fn make_status(target: &Target) -> Retained<NSStatusItem> {
        let mtm = target.mtm();
        let status =
            NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        if let Some(b) = status.button(mtm) {
            // SAFETY: Target owns the declared status: action for this button
            // and is retained for the lifetime of the status item.
            unsafe {
                b.setTarget(Some(target));
                b.setAction(Some(sel!(status:)));
            }
            b.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
        }
        status
    }

    /// The button must already have a template when the first event arrives.
    pub fn status_ready(&self) -> bool {
        self.status
            .as_ref()
            .and_then(|status| status.button(self.target.mtm()))
            .and_then(|button| button.image())
            .is_some()
    }

    pub fn update(&mut self, paused: bool, recording: bool, key: &str) {
        let status = self
            .status
            .get_or_insert_with(|| Self::make_status(&self.target));
        if let Some(button) = status.button(self.target.mtm()) {
            button.setImage(Some(&status::icon(paused, recording)));
            let hint = if recording {
                "Sıraya kayıt açık    •    Bitirmek için sağ tıklayın".into()
            } else {
                format!("Clipboard Studio    {key}    •    Sağ tık ile seçenekler")
            };
            button.setToolTip(Some(&NSString::from_str(&hint)));
        }
    }

    pub fn delayed_paste(&self) {
        // SAFETY: the one-shot timer retains Target and sends paste: on this run loop.
        unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                0.085,
                &self.target,
                sel!(paste:),
                None,
                false,
            )
        };
    }
}
