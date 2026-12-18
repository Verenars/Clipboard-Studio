//! Login items, Privacy settings and explicit Open actions.
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL, ns_string};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

pub fn login_enabled() -> bool {
    // SAFETY: only access the login item for the calling application bundle.
    unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
}

pub fn toggle_login() -> Result<(), String> {
    // SAFETY: the user explicitly selected this app's login-item button.
    unsafe {
        let service = SMAppService::mainAppService();
        if login_enabled() {
            service
                .unregisterAndReturnError()
                .map_err(|e| e.localizedDescription().to_string())?;
        } else {
            if service.status() != SMAppServiceStatus::RequiresApproval {
                service
                    .registerAndReturnError()
                    .map_err(|e| e.localizedDescription().to_string())?;
            }
            if service.status() == SMAppServiceStatus::RequiresApproval {
                SMAppService::openSystemSettingsLoginItems();
            }
        }
    }
    Ok(())
}

pub fn open_privacy() {
    if let Some(url) = NSURL::URLWithString(ns_string!(
        "x-apple.systempreferences:com.apple.preference.security?Privacy_Pasteboard"
    )) {
        NSWorkspace::sharedWorkspace().openURL(&url);
    }
}

/// Only an explicit Open action may launch a browser. File cards are revealed
/// in Finder instead of executing applications or opening arbitrary files.
pub fn open_original(content: &clipboard_core::Content) -> bool {
    use clipboard_core::Content;
    let ws = NSWorkspace::sharedWorkspace();
    match content {
        Content::Text { plain, .. } => {
            let mut value = plain.trim().to_owned();
            if value.starts_with("www.") {
                value.insert_str(0, "https://");
            }
            let Some(url) = NSURL::URLWithString(&NSString::from_str(&value)) else {
                return false;
            };
            if !url.scheme().is_some_and(|s| {
                matches!(
                    s.to_string().to_ascii_lowercase().as_str(),
                    "http" | "https" | "mailto"
                )
            }) {
                return false;
            }
            ws.openURL(&url)
        }
        Content::Files(urls) => {
            let urls: Vec<_> = urls
                .iter()
                .filter_map(|s| NSURL::URLWithString(&NSString::from_str(s)))
                .filter(|url| url.isFileURL())
                .collect();
            if urls.is_empty() {
                return false;
            }
            ws.activateFileViewerSelectingURLs(&objc2_foundation::NSArray::from_retained_slice(
                &urls,
            ));
            true
        }
        _ => false,
    }
}
