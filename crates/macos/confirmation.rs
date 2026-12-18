//! Native confirmations for explicit actions that need a user decision.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSModalPanelWindowLevel};
use objc2_foundation::{NSString, ns_string};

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
    alert.window().setLevel(NSModalPanelWindowLevel);
    alert.runModal() == NSAlertFirstButtonReturn
}
