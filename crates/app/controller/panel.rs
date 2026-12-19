//! Panel navigation, rendering and status messages.
use super::*;

impl App {
    pub(super) fn status(&self, direct: bool) -> String {
        if let Some((text, when)) = &self.message
            && when.elapsed() < Duration::from_secs(5)
        {
            return text.clone();
        }
        if self.image_job.is_some() {
            return "Görsel bu Mac’te işleniyor…".into();
        }
        if self.browse.unlocked.is_some() {
            return "Kilitli pano   ·   Pencere kapanınca yeniden kilitlenir".into();
        }
        if let Some(app) = &self.browse.suggest_for
            && !self.browse.queuing
        {
            return format!("{app} için öneriler    ·    Kronolojik sıraya dön   ⌘J");
        }
        if self.recording {
            return format!(
                "Sıraya kayıt açık   ·   {} kart   ·   Bitirmek için ⌥⌘S",
                self.browse.stack.len()
            );
        }
        if self.browse.queuing {
            return "Sırayla kullan    ·    ⌘[ ve ⌘]  Taşı    ·    ⌫  Sıradan çıkar".into();
        }
        if self.receiver {
            return if direct {
                "Tek tık testi    ·    Özel pano".into()
            } else {
                "Tek tık testi    ·    Hedefi ve macOS iznini denetleyin.".into()
            };
        }
        if self.storage.is_none() {
            return "Deneme panosu    ·    ← →  Seç    ·    Boşluk  Önizle    ·    ⇧⌘C  Sıraya ekle".into();
        }
        if self.storage.as_ref().is_some_and(|s| s.blocked) {
            return "Arşiv okunamadı. Dosyalar korundu, ayarlar kaydedilmiyor.".into();
        }
        if self.storage.as_ref().is_some_and(|s| s.error) {
            return "Diske yazılamadı. Arşiv güncel olmayabilir.".into();
        }
        if self.shortcut.is_none() {
            return "Kısayol kullanımda. Ayarlardan başka bir kısayol seçin.".into();
        }
        if self.history.settings.paused {
            return if let Some(until) = self.resume_at {
                let minutes = until
                    .saturating_duration_since(Instant::now())
                    .as_secs()
                    .div_ceil(60)
                    .max(1);
                format!("Kayıt duraklatıldı    ·    {minutes} dk kaldı    ·    Devam et  ⌘T")
            } else {
                "Kayıt duraklatıldı    ·    Devam etmek için ⌘T".into()
            };
        }
        if self.board.needs_permission() {
            return "Otomatik kayıt için pano erişimine her zaman izin verin.".into();
        }
        if self.history.settings.direct && self.front.is_some() && !direct {
            return "Bu uygulamaya erişilemiyor. Tek tıkla kopyala.".into();
        }
        let memory = if self.history.settings.persistent {
            "Yerel arşiv"
        } else {
            "Yalnızca bellekte"
        };
        let action = if direct {
            "Tek tıkla yapıştır"
        } else {
            "← →  Seç"
        };
        format!(
            "{}    ·    {memory}    ·    {action}     Boşluk  Önizle",
            self.key_name()
        )
    }

    pub(super) fn refresh(&mut self, reset: bool) {
        self.browse.refresh(&self.history, reset, calendar::day);
        if self.browse.stack.is_empty() {
            self.queue_shortcut = None;
        }
        self.render()
    }
    pub(super) fn render_selection(&mut self) {
        if let Some(Page::Shelf(s)) = self.panel.as_mut().map(|panel| &mut panel.page)
            && s.select(&self.history, &self.browse)
        {
            return;
        }
        self.render()
    }

    pub(super) fn render(&mut self) {
        if self.panel.is_none() {
            return;
        }
        let direct = self.is_direct();
        let status = self.status(direct);
        let settings_status = if matches!(self.page(), Some(Page::Settings(_))) {
            self.settings_status()
        } else {
            String::new()
        };
        if let Some(panel) = &mut self.panel {
            match &mut panel.page {
                Page::Shelf(s) => s.update(
                    &self.native.target,
                    &self.history,
                    &self.browse,
                    &status,
                    direct,
                    self.board.needs_permission(),
                ),
                Page::Settings(p) => p
                    .message
                    .setStringValue(&NSString::from_str(&settings_status)),
                Page::Preview if self.browse.current().is_some() => panel.detail(
                    &self.native.target,
                    &self.history,
                    &self.browse,
                    direct,
                    false,
                ),
                Page::Preview => self.show_shelf(),
                Page::Board(_) | Page::Editor(_) => {}
            }
        }
    }

    /// Returns true when opening a new session has already populated the
    /// initial results. Page transitions keep their previous selection.
    pub(super) fn begin(&mut self) -> bool {
        self.auth = None;
        self.delivery = None;
        let opening = !self.visible();
        if opening {
            self.front = direct::front_pid();
            self.source = objc2_app_kit::NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                .and_then(|app| {
                    let name = app.localizedName()?.to_string();
                    let bundle = app.bundleIdentifier().map(|id| id.to_string());
                    if self.history.settings.excludes(&name)
                        || bundle.is_some_and(|b| self.history.settings.excludes(&b))
                    {
                        None
                    } else {
                        Some(name)
                    }
                });
            self.capture();
            self.reset_browse();
            self.browse.refresh(&self.history, true, calendar::day);
        }
        self.panel
            .get_or_insert_with(|| Panel::new(&self.native.target));
        opening
    }

    pub(super) fn show_shelf(&mut self) {
        let draft = self.draft.take();
        if !self.begin() {
            self.browse.refresh(&self.history, false, calendar::day);
        } else if let Some(draft) = draft
            && self.resume_draft(draft)
        {
            return;
        }
        if let Some(panel) = &mut self.panel {
            panel.shelf(&self.native.target, &self.history, &mut self.browse);
        }
        self.render();
        if let Some(p) = &self.panel {
            p.show()
        }
    }

    pub(super) fn settings_status(&self) -> String {
        if self.message.is_some()
            || self.history.settings.paused
            || self.board.needs_permission()
            || self.storage.as_ref().is_some_and(|s| s.blocked || s.error)
            || (self.storage.is_some() && self.shortcut.is_none())
        {
            return self.status(self.is_direct());
        }
        if self.storage.is_some() && self.history.settings.direct && !direct::trusted() {
            return "Tek tıkla yapıştırmak için macOS izinlerini açın.".into();
        }
        let count = self.history.items().len();
        let mode = if self.storage.is_none() {
            "Deneme panosu"
        } else {
            "Kayıt açık"
        };
        format!(
            "{mode}    ·    {count} kart    ·    {} sabit    ·    {} pano",
            self.history.items().iter().filter(|e| e.pinned).count(),
            self.history.boards().len()
        )
    }

    pub(super) fn show_settings(&mut self) {
        self.begin();
        if self.browse.unlocked.is_some() {
            self.reset_browse();
        }
        let status = self.settings_status();
        if let Some(p) = &mut self.panel {
            p.settings(
                &self.native.target,
                &self.history,
                &status,
                services::login_enabled(),
            );
            p.show();
        }
    }
    pub(super) fn show_detail(&mut self, assign: bool) {
        let direct = self.is_direct();
        if self.browse.current().is_some()
            && let Some(panel) = &mut self.panel
        {
            panel.detail(
                &self.native.target,
                &self.history,
                &self.browse,
                direct,
                assign,
            );
            panel.show()
        }
    }
    pub(super) fn reset_browse(&mut self) {
        self.draft = None;
        let stack = std::mem::take(&mut self.browse.stack);
        self.browse = Browse::default();
        self.browse.stack = stack;
    }

    // Keep one bounded plain-text edit, never the view, its undo history,
    // or a card from a temporarily unlocked board.
    fn pending_edit(&self) -> Option<Draft> {
        let Page::Editor(editor) = self.page()? else {
            return None;
        };
        if editor.rename || self.browse.unlocked.is_some() {
            return None;
        }
        let original = match editor.id {
            Some(id) if self.history.visible(id, None) => {
                let Content::Text { plain, .. } = &*self.history.get(id)?.content else {
                    return None;
                };
                plain.as_str()
            }
            Some(_) => return None,
            None => "",
        };
        let value = editor.text.string();
        if value.length() > clipboard_core::MAX_CLIP_BYTES {
            return None;
        }
        let text = value.to_string();
        if text == original || text.len() > clipboard_core::MAX_CLIP_BYTES {
            return None;
        }
        Some(Draft {
            id: editor.id,
            text,
            selection: editor.text.selectedRange(),
            deadline: Instant::now().checked_add(Duration::from_secs(600))?,
        })
    }

    pub(super) fn suspend_panel(&mut self) {
        if self.panel.is_some() {
            let draft = self.pending_edit();
            self.hide();
            self.draft = draft;
        }
    }

    fn resume_draft(&mut self, draft: Draft) -> bool {
        if Instant::now() >= draft.deadline {
            return false;
        }
        // begin() captured any new arrivals and rebuilt the visible list.
        if let Some(id) = draft.id {
            let Some(index) = self.browse.ids.iter().position(|item| *item == id) else {
                return false;
            };
            self.browse.select(index);
        }
        let direct = self.is_direct();
        let Some(panel) = &mut self.panel else {
            return false;
        };
        panel.edit(&self.native.target, draft.id, false, &draft.text, direct);
        let Page::Editor(editor) = &panel.page else {
            return false;
        };
        let range = draft.selection;
        if range.location.saturating_add(range.length) <= editor.text.string().length() {
            editor.text.setSelectedRange(range);
        }
        true
    }

    pub(super) fn hide(&mut self) {
        self.drag = None;
        self.resize = None;
        self.source = None;
        if let Some(panel) = self.panel.take() {
            panel.hide();
        }
        self.reset_browse();
    }
}
