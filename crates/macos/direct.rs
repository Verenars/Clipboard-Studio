//! User-initiated paste. Events go only to the previously focused process.
//! A later authorization never replays a pending paste.

use objc2::{MainThreadMarker, available};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationOptions, NSRunningApplication, NSWorkspace,
};
use objc2_application_services::{AXIsProcessTrusted, AXIsProcessTrustedWithOptions};
use objc2_core_foundation::{CFBoolean, CFBundle, CFDictionary, CFRetained, CFString, CFType};
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGPreflightPostEventAccess,
    CGRequestPostEventAccess,
};
use objc2_foundation::{NSString, NSURL};
use std::io::Write;

const V_KEY: u16 = 0x09; // kVK_ANSI_V in HIToolbox/Events.h
const PRIVACY_ROOT: &str = "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension";

/// Check current authorization without showing a permission dialog.
pub fn trusted() -> bool {
    // SAFETY: This read-only system query takes no arguments, owns no
    // resources, and does not set kAXTrustedCheckOptionPrompt.
    let authorized = unsafe { AXIsProcessTrusted() };
    authorized && CGPreflightPostEventAccess()
}

// 27.3 adds per-application trust. Resolve these constants at runtime so
// that the same binary still loads on 26.0. objc2 0.3.2 lacks this SDK symbol.
fn target_symbol(all: bool) -> Option<&'static CFString> {
    let bundle =
        CFBundle::bundle_with_identifier(Some(&CFString::from_str("com.apple.HIServices")))?;
    let name = CFString::from_str(if all {
        "kAXTrustedCheckTargetAllApplications"
    } else {
        "kAXTrustedCheckOptionTargetBundleIdentifier"
    });
    let symbol = bundle
        .data_pointer_for_name(Some(&name))
        .cast::<*const CFString>();
    // SAFETY: AXUIElement.h defines this symbol as a const CFStringRef. The
    // linked system framework lives for the process lifetime. Check both
    // the symbol address and the string reference for null before use.
    unsafe { (*symbol.as_ref()?).as_ref() }
}

fn target_check(id: &CFString, prompt: bool) -> bool {
    let Some(key) = target_symbol(false) else {
        return false;
    };
    let options = if prompt {
        // SAFETY: The constant is provided by HIServices on every supported OS.
        let ask = unsafe { objc2_application_services::kAXTrustedCheckOptionPrompt };
        CFDictionary::<CFType, CFType>::from_slices(&[key, ask], &[id, CFBoolean::new(true)])
    } else {
        CFDictionary::<CFType, CFType>::from_slices(&[key], &[id])
    };
    // SAFETY: Both keys have their SDK-defined types, with live values for
    // the synchronous query. Any prompt launched by the OS is asynchronous.
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) }
}

fn target_allowed(bundle_id: Option<&NSString>, prompt: bool) -> bool {
    if !available!(macos = 27.3) {
        return true;
    }
    bundle_id.is_some_and(|id| target_check(&CFString::from_str(&id.to_string()), prompt))
}

fn external(pid: i32) -> bool {
    pid > 1 && pid as u32 != std::process::id()
}

/// Capture before showing the panel. Never target our own search field.
pub fn front_pid() -> Option<i32> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let pid = app.processIdentifier();
    external(pid).then_some(pid)
}

/// Call after closing the panel. macOS returns the keyboard to the previous
/// application if only the panel was open. A dialog activates this process,
/// which would then stay in front without a window.
pub fn return_focus(mtm: MainThreadMarker, previous: Option<i32>) {
    if front_pid().is_some() {
        return;
    }
    let app = NSApplication::sharedApplication(mtm);
    match previous.and_then(NSRunningApplication::runningApplicationWithProcessIdentifier) {
        Some(previous) => {
            app.yieldActivationToApplication(&previous);
            previous.activateFromApplication_options(
                &NSRunningApplication::currentApplication(),
                NSApplicationActivationOptions::empty(),
            );
        }
        // The user opened the panel by launching the application again.
        // Hiding activates the next application in line.
        None => app.hide(None),
    }
}

/// `front` is missing while this process is in front. That only happens after
/// a dialog, and closing the panel then returns the focus to the target.
fn reachable(pid: i32, front: Option<i32>) -> bool {
    external(pid) && front.is_none_or(|front| front == pid)
}

/// Use the actual target for the UI too. Never cache the authorization.
/// The application may be trusted for some destinations but not this one.
pub fn permitted(pid: i32) -> bool {
    reachable(pid, front_pid())
        && NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
            .is_some_and(|app| target_allowed(app.bundleIdentifier().as_deref(), false))
}

fn paste_events() -> Option<[CFRetained<CGEvent>; 2]> {
    let source = CGEventSource::new(CGEventSourceStateID::Private)?;
    // Prepare both events first. Command is an event-local flag, never a
    // separate key that could stay down. Ignore any physical Shift/Option.
    let down = CGEvent::new_keyboard_event(Some(&source), V_KEY, true)?;
    let up = CGEvent::new_keyboard_event(Some(&source), V_KEY, false)?;
    CGEvent::set_flags(Some(&down), CGEventFlags::MaskCommand);
    CGEvent::set_flags(Some(&up), CGEventFlags::empty());
    Some([down, up])
}

/// Call once after a user selection and focus restoration. A true result
/// means the pair was posted. CoreGraphics cannot confirm the app accepted it.
pub fn paste(expected_pid: i32) -> bool {
    if !external(expected_pid) || !trusted() {
        return false;
    }
    let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return false;
    };
    if app.processIdentifier() != expected_pid
        || !target_allowed(app.bundleIdentifier().as_deref(), true)
    {
        return false;
    }
    let Some([down, up]) = paste_events() else {
        return false;
    };
    if app.isTerminated() || front_pid() != Some(expected_pid) {
        return false;
    }
    CGEvent::post_to_pid(expected_pid, Some(&down));
    CGEvent::post_to_pid(expected_pid, Some(&up));
    true
}

/// Called only by a user enabling direct paste. Any later grant applies
/// to the next explicit selection, never to a pending clipboard operation.
/// Returns whether System Settings is opening.
pub fn request_access(mtm: MainThreadMarker) -> bool {
    let open = if available!(macos = 27.3) {
        // On 27.3 the Accessibility pane is for designated assistive apps.
        // Let the user choose specific target apps in the override settings.
        crate::confirm(
            mtm,
            "Tek tıkla yapıştırma izni",
            "Gizlilik ve Güvenlik → Sistem ve Uygulama Korumasını Geçersiz Kılma bölümünde + ile Clipboard Studio’yu ekleyin. Yalnızca yapıştıracağınız uygulamaları seçebilirsiniz. İzin, seçilen uygulamaları denetlemeye ve verilerine erişmeye olanak verir. Gerekirse Clipboard Studio’yu yeniden açın.",
            "Gizlilik ve Güvenlik’i aç",
            false,
        )
    } else {
        !(CGPreflightPostEventAccess() || CGRequestPostEventAccess()) || !trusted()
    };
    if open {
        open_privacy();
    }
    open
}

const RECEIVER: &str = "dev.verenars.ClipboardStudio.PasteReceiver";

/// Check whether a process is the isolated paste test receiver.
pub fn is_receiver(pid: i32) -> bool {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
        .and_then(|app| app.bundleIdentifier())
        .is_some_and(|id| id.to_string() == RECEIVER)
}

/// Print the current authorization flags without requesting access or sending input.
pub fn access_status() {
    let all = if available!(macos = 27.3) {
        target_symbol(true).is_some_and(|id| target_check(id, false))
    } else {
        trusted()
    };
    println!(
        "Event posting: {}. Direct: {}. All: {all}. Receiver: {}.",
        CGPreflightPostEventAccess(),
        trusted(),
        target_allowed(Some(&NSString::from_str(RECEIVER)), false)
    );
    let _ = std::io::stdout().flush();
}

/// Open the relevant settings page on explicit request, changing no settings.
fn open_privacy() {
    let page = if available!(macos = 27.3) {
        PRIVACY_ROOT.to_owned()
    } else {
        format!("{PRIVACY_ROOT}?Privacy_Accessibility")
    };
    if let Some(url) = NSURL::URLWithString(&NSString::from_str(&page)) {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

#[cfg(test)]
mod tests;
