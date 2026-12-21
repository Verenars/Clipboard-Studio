//! Preference validation, confirmations and persistence.
use super::*;

impl App {
    pub(super) fn setting(&mut self, tag: isize) {
        self.message = None;
        let demo = self.storage.is_none();
        let s = &self.history.settings;
        // Rebuilding the controls must not commit or discard unsubmitted text.
        // While typing, the field editor can be ahead of the control's value.
        let (value, mut exclusions) = match self.page() {
            Some(Page::Settings(p)) => {
                let text = p
                    .excluded
                    .currentEditor()
                    .map_or_else(|| p.excluded.stringValue(), |editor| editor.string());
                (p.value(tag), Some(text))
            }
            _ => (None, None),
        };
        match tag {
            LAUNCH | DIRECT | PERSIST | SHORTCUT | PERMISSION if demo => {
                self.notice("Bu ayar deneme panosunda kapalı.")
            }
            PERSIST if self.storage.as_ref().is_some_and(|s| s.blocked) => {
                self.notice("Mevcut arşiv okunamadı. Önce yeni bir arşiv başlatın.")
            }
            NEW_ARCHIVE => {
                if !clipboard_macos::confirm(
                    self.mtm,
                    "Yeni arşiv başlatılsın mı?",
                    "Okunamayan dosyalar silinmez. Aynı konumdaki “Okunamayan arşiv” klasörüne taşınır. Kayıt şu anki ayarlarla sürer.",
                    "Yeni arşiv başlat",
                    false,
                ) {
                    return;
                }
                match self.storage.as_mut().map(Storage::set_aside) {
                    Some(Ok(())) => {
                        self.set_pause(false, None);
                        self.notice("Yeni arşiv başlatıldı. Eski dosyalar korunuyor.");
                    }
                    Some(Err(error)) => {
                        eprintln!("Arşiv taşınamadı. {error}");
                        self.notice("Arşiv taşınamadı. Dosyalar korunuyor.");
                    }
                    None => return,
                }
            }
            PERSIST => {
                let enabled = s.persistent;
                let (title, message, action) = if enabled {
                    (
                        "Disk arşivi silinsin mi?",
                        "Kartlar uygulamadan çıkana kadar bellekte kalacak. Daha önce dışa aktardığınız yedekler korunacak.",
                        "Arşivi sil",
                    )
                } else {
                    (
                        "Geçmiş bu Mac’e kaydedilsin mi?",
                        "Mevcut ve yeni kartlar yerel arşive şifresiz yazılacak. Kilitli panolar da arşive dahil edilir.",
                        "Diske kaydet",
                    )
                };
                if !clipboard_macos::confirm(self.mtm, title, message, action, enabled) {
                    self.reload_settings(exclusions);
                    return;
                }
                self.history.settings.persistent = !enabled;
            }
            LAUNCH => {
                if let Err(error) = services::toggle_login() {
                    self.notice(error)
                }
            }
            PERMISSION => {
                if s.direct && !self.board.needs_permission() && !direct::trusted() {
                    if !direct::request_access(self.mtm) {
                        return;
                    }
                } else {
                    services::open_privacy();
                }
                self.close();
                return;
            }
            PROTECT => self.history.settings.skip_secrets = !s.skip_secrets,
            IMAGES => self.history.settings.capture_images = !s.capture_images,
            COMPACT => self.history.settings.compact = !s.compact,
            DIRECT => {
                let enable = !s.direct;
                self.history.settings.direct = enable;
                if enable && !direct::trusted() {
                    // Keep the user preference even if permission arrives later.
                    self.save();
                    if direct::request_access(self.mtm) {
                        self.close();
                        return;
                    }
                }
            }
            SHORTCUT => {
                let Some(index) = value else { return };
                let result = if let Some(h) = self.shortcut.as_mut() {
                    h.change(index)
                } else {
                    Shortcut::register(self.mtm, index, hotkey).map(|h| self.shortcut = Some(h))
                };
                match result {
                    Ok(()) => {
                        self.history.settings.shortcut = index;
                        self.native.update(
                            self.history.settings.paused,
                            self.recording,
                            self.key_name(),
                        );
                    }
                    Err(error) => self.notice(error.to_string()),
                }
            }
            IMPORT | EXPORT => {
                if demo {
                    self.notice("Deneme panosunda yedekleme kapalı.")
                } else {
                    let result = if tag == IMPORT {
                        crate::backup::import(self.mtm, &mut self.history)
                    } else {
                        crate::backup::export(self.mtm, &self.history)
                    };
                    self.notice(match result {
                        Ok(info) | Err(info) => info,
                    });
                }
            }
            RETAIN | LIMIT => {
                let Some(selected) = value else { return };
                let mut proposed = self.history.clone();
                if tag == RETAIN {
                    proposed.settings.retention_days = selected as u64;
                } else {
                    proposed.settings.limit = selected;
                }
                if proposed.purge_expired() {
                    let count = self.history.items().len() - proposed.items().len();
                    if !clipboard_macos::confirm(
                        self.mtm,
                        "Geçmiş sınırı değiştirilsin mi?",
                        &format!("Yeni sınır uygulandığında {count} kart kalıcı olarak silinecek."),
                        "Sil ve uygula",
                        true,
                    ) {
                        self.reload_settings(exclusions);
                        return;
                    }
                }
                self.history = proposed;
                self.full = false;
                self.sync_queue();
            }
            EXCLUDE => {
                if let Some(text) = &exclusions {
                    let apps = text
                        .to_string()
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect::<Vec<_>>();
                    if self.history.settings.set_excluded(apps) {
                        exclusions = None;
                        self.notice("Hariç tutulan uygulamalar kaydedildi.")
                    } else {
                        self.notice("Liste çok uzun. Uygulama adlarını kısaltın.");
                    }
                }
            }
            CLEAR | CLEAR_ALL => {
                let question = if tag == CLEAR {
                    "Sabitlenmemiş tüm kartlar kalıcı olarak silinecek. Sistem panosu korunacak."
                } else {
                    "Sabitler dahil tüm kilitsiz kartlar kalıcı olarak silinecek. Sistem panosu korunacak."
                };
                if !clipboard_macos::confirm(
                    self.mtm,
                    "Geçmiş temizlensin mi?",
                    question,
                    "Sil",
                    true,
                ) {
                    return;
                }
                if tag == CLEAR {
                    self.history.clear_unpinned();
                } else {
                    self.history.clear_all();
                }
                self.full = false;
                self.record_queue(false);
                self.undo = None;
                self.draft = None;
                self.browse.stack.clear();
                self.sync_queue();
                self.reset_browse();
                self.notice("Geçmiş temizlendi. Sistem panosu korunuyor.");
            }
            _ => return,
        }
        self.save();
        self.reload_settings(exclusions);
    }

    fn reload_settings(&mut self, pending: Option<Retained<NSString>>) {
        self.show_settings();
        if let (Some(text), Some(Page::Settings(page))) = (pending, self.page()) {
            page.excluded.setStringValue(&text);
        }
    }
}
