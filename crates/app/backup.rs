//! Native file choosers and macOS volume checks for explicit local backups.

use clipboard_core::History;
use clipboard_storage::backup;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSSavePanel};
use objc2_foundation::{
    NSArray, NSNumber, NSURL, NSURLIsUbiquitousItemKey, NSURLVolumeIsLocalKey, ns_string,
};
use std::path::{Path, PathBuf};

fn selected_path(url: Option<&NSURL>) -> Result<PathBuf, String> {
    url.filter(|url| url.isFileURL())
        .and_then(NSURL::to_file_path)
        .ok_or_else(|| backup::Error::NonLocal.to_string())
}

pub fn export(mtm: MainThreadMarker, h: &History) -> Result<String, String> {
    backup::check_export(h).map_err(|e| e.to_string())?;
    let panel = NSSavePanel::savePanel(mtm);
    panel.setNameFieldStringValue(ns_string!("Clipboard Studio Yedeği"));
    panel.setCanCreateDirectories(true);
    panel.setPrompt(Some(ns_string!("Yedekle")));
    panel.setMessage(Some(ns_string!(
        "Geçmişiniz yeni bir klasöre şifrelenmeden kaydedilir. Yalnızca sizin erişebildiğiniz yerel bir konum seçin."
    )));
    if panel.runModal() != NSModalResponseOK {
        return Ok("Yedekleme iptal edildi.".into());
    }
    let path = selected_path(panel.URL().as_deref())?;
    backup::save_new(&path, h, local_volume).map_err(|e| e.to_string())?;
    Ok(format!("{} öğe yedeklendi.", h.items().len()))
}

pub fn import(mtm: MainThreadMarker, h: &mut History) -> Result<String, String> {
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(false);
    panel.setCanChooseDirectories(true);
    panel.setAllowsMultipleSelection(false);
    panel.setResolvesAliases(false);
    panel.setPrompt(Some(ns_string!("İçe aktar")));
    panel.setMessage(Some(ns_string!(
        "Güvendiğiniz bir Clipboard Studio yedek klasörünü seçin. Mevcut öğeler ve ayarlar korunur."
    )));
    if panel.runModal() != NSModalResponseOK {
        return Ok("İçe aktarma iptal edildi.".into());
    }
    let path = selected_path(panel.URL().as_deref())?;
    let (added, skipped) = backup::restore(&path, h, local_volume).map_err(|e| e.to_string())?;
    if skipped == 0 {
        Ok(format!("{added} öğe içe aktarıldı."))
    } else {
        Ok(format!("{added} öğe eklendi, {skipped} öğe atlandı."))
    }
}

/// The storage layer supplies the canonical directory. Reject a missing
/// locality flag and any item Foundation identifies as cloud-backed.
fn local_volume(directory: &Path) -> bool {
    let Some(url) = NSURL::from_directory_path(directory) else {
        return false;
    };
    // SAFETY: Both Foundation resource-key constants are immutable NSStrings.
    let (local, cloud) = unsafe { (NSURLVolumeIsLocalKey, NSURLIsUbiquitousItemKey) };
    let Ok(values) = url.resourceValuesForKeys_error(&NSArray::from_slice(&[local, cloud])) else {
        return false;
    };
    let flag = |key| {
        values
            .objectForKey(key)
            .and_then(|value| value.downcast_ref::<NSNumber>().map(NSNumber::boolValue))
    };
    flag(local) == Some(true) && flag(cloud) != Some(true)
}
