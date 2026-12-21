//! System dialogs. They open above the panel, which stays on screen.

use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAlert, NSAlertFirstButtonReturn, NSApplication, NSModalPanelWindowLevel, NSModalResponseOK,
    NSSavePanel, NSWindow,
};
use objc2_foundation::{NSString, ns_string};

/// The panel receives key presses without activating this application. A
/// dialog cannot, and they would go to whatever application is behind it.
fn prepare(mtm: MainThreadMarker, dialog: &NSWindow) {
    dialog.setLevel(NSModalPanelWindowLevel);
    NSApplication::sharedApplication(mtm).activate();
}

/// Run a dialog that opens or saves files. Returns `false` if the user cancels.
pub fn choose_file(mtm: MainThreadMarker, dialog: &NSSavePanel) -> bool {
    prepare(mtm, dialog);
    dialog.runModal() == NSModalResponseOK
}

/// Report a failure that the panel cannot show, or that needs more room.
pub fn alert(mtm: MainThreadMarker, title: &str, message: &str) {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(message));
    prepare(mtm, &alert.window());
    alert.runModal();
}

/// Run AppKit's confirmation dialog with a safe default for destructive actions.
pub fn confirm(
    mtm: MainThreadMarker,
    title: &str,
    message: &str,
    action: &str,
    destructive: bool,
) -> bool {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&NSString::from_str(title));
    alert.setInformativeText(&NSString::from_str(message));
    let yes = alert.addButtonWithTitle(&NSString::from_str(action));
    let cancel = alert.addButtonWithTitle(ns_string!("Vazgeç"));
    yes.setHasDestructiveAction(destructive);
    cancel.setKeyEquivalent(ns_string!("\u{1b}"));
    if destructive {
        yes.setKeyEquivalent(ns_string!(""));
        alert.window().makeFirstResponder(Some(&cancel));
    }
    prepare(mtm, &alert.window());
    alert.runModal() == NSAlertFirstButtonReturn
}
