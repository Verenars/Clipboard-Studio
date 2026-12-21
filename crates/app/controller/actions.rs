//! Card selection, toolbar and shortcut command dispatch.
use super::*;

impl App {
    pub(super) fn command(&mut self, tag: isize) {
        let settings = matches!(self.page(), Some(Page::Settings(_)));
        let shelf = matches!(self.page(), Some(Page::Shelf(_)));
        if self.browse.unlocked.is_some()
            && matches!(
                tag,
                ENQUEUE
                    | ASSIGN
                    | PIN
                    | DELETE
                    | OCR
                    | ROTATE
                    | MERGE
                    | COLOR_HEX
                    | COLOR_RGB
                    | SAVE_FILE
            )
        {
            self.notice("Önce kart menüsünden pano kilidini kaldırın.");
            self.render();
            return;
        }
        match tag {
            OPEN | NEW | SETTINGS if self.holds_edit(tag) => {}
            OPEN => self.show_shelf(),
            SMART => {
                self.browse.queuing = false;
                if self.browse.suggest_for.is_none() {
                    if self.source.is_none() {
                        self.notice("Bu uygulama için öneri yok.")
                    }
                    self.browse.suggest_for = self.source.clone();
                } else {
                    self.browse.suggest_for = None;
                }
                self.refresh(true)
            }
            NEW | EDIT | RENAME => self.edit(tag),
            MERGE | COLOR_HEX | COLOR_RGB => self.derive_text(tag),
            COMMIT => self.commit_edit(),
            USE_DRAFT => self.use_draft(),
            TRIM | UPPER | LOWER | SINGLE_LINE | CLEAN_URL | UNIQUE_LINES => {
                if let Some(Page::Editor(editor)) = self.page() {
                    editor.transform(tag)
                }
            }
            OPEN_ORIGINAL => {
                if self.storage.is_some()
                    && let Some(e) = self.browse.current().and_then(|id| self.history.get(id))
                {
                    let clip = e.content.clone();
                    self.close();
                    if !services::open_original(&clip) {
                        self.notice("Bu kart açılamadı.");
                        self.show_shelf()
                    }
                }
            }
            OCR | ROTATE => self.image(tag == ROTATE),
            SAVE_FILE => self.save_file(),
            IGNORE_SOURCE => self.ignore_source(),
            COMPACT if !settings => {
                self.history.settings.compact = !self.history.settings.compact;
                self.save();
                self.show_shelf();
            }
            UNDO => self.undo_deletion(),
            ENQUEUE | STACK | STACK_ALL | STACK_CLEAR | STACK_LEFT | STACK_RIGHT | REMOVE_STACK
            | STACK_NEXT => self.queue(tag),
            ALL => {
                self.browse.marked.clone_from(&self.browse.ids);
                self.render_selection()
            }
            EXTEND_NEXT | EXTEND_PREV => {
                let index = self
                    .browse
                    .selected
                    .saturating_add_signed(if tag == EXTEND_NEXT { 1 } else { -1 });
                self.browse.choose(index, true, false);
                self.render_selection();
            }
            CLOSE => self.hide(),
            TOGGLE => {
                if self.visible() {
                    self.suspend_panel();
                    self.return_focus();
                } else {
                    self.show_shelf()
                }
            }
            SETTINGS => {
                if settings {
                    self.show_shelf()
                } else {
                    self.show_settings()
                }
            }
            ESCAPE => {
                if !shelf {
                    self.show_shelf()
                } else if !self.browse.query.is_empty() {
                    self.command(CLEAR_SEARCH)
                } else if self.browse.queuing || !self.browse.board.is_empty() {
                    self.reset_browse();
                    self.show_shelf()
                } else {
                    self.hide()
                }
            }
            RECORD_QUEUE => {
                if self.history.settings.paused {
                    self.announce("Önce geçmiş kaydını sürdürün.");
                    return;
                }
                self.capture();
                self.record_queue(!self.recording);
                if self.recording {
                    self.message = None;
                } else {
                    self.notice(format!(
                        "Sıraya kayıt kapatıldı. {} kart hazır.",
                        self.browse.stack.len()
                    ));
                }
                self.render()
            }
            PAUSE => self.set_pause(!self.history.settings.paused, None),
            PAUSE_FIVE | PAUSE_FIFTEEN | PAUSE_HOUR => {
                let minutes = match tag {
                    PAUSE_FIVE => 5,
                    PAUSE_FIFTEEN => 15,
                    _ => 60,
                };
                self.set_pause(true, Some(Duration::from_secs(minutes * 60)));
            }
            PREVIEW => {
                if shelf {
                    self.show_detail(false)
                } else {
                    self.show_shelf()
                }
            }
            ASSIGN => self.show_detail(true),
            CHOOSE_BOARD => {
                if let Some(Page::Board(p)) = self.page() {
                    let title = if p.options.indexOfSelectedItem() > 0 {
                        p.options.titleOfSelectedItem()
                    } else {
                        None
                    };
                    p.name
                        .setStringValue(title.as_deref().unwrap_or(ns_string!("")));
                }
            }
            SAVE_BOARD => {
                if let Some(Page::Board(p)) = self.page() {
                    let id = p.id;
                    if self.history.get(id).is_none() {
                        self.notice("Bu kart artık geçmişte yok.");
                        self.show_shelf();
                        return;
                    }
                    let name = p.name.stringValue().to_string();
                    let mut selected = self.browse.selection();
                    if !selected.contains(&id) {
                        selected = vec![id];
                    }
                    for id in selected {
                        self.history.assign_board(id, &name);
                        if let Some(e) = self.history.get(id)
                            && !e.pinned
                        {
                            self.history.toggle_pin(id);
                        }
                    }
                    self.browse.board.clear();
                    self.modified();
                    self.show_shelf()
                }
            }
            BOARDS => {
                if let Some(Page::Shelf(s)) = self.page() {
                    self.open_board(s.selected_board())
                }
            }
            LOCK => self.toggle_lock(),
            SEARCH | FOCUS => {
                if let Some(p) = &self.panel {
                    p.focus(tag)
                }
            }
            CLEAR_SEARCH => {
                if let Some(Page::Shelf(s)) = self.page() {
                    s.search.setStringValue(ns_string!(""))
                }
                self.browse.query.clear();
                self.command(FOCUS);
                self.refresh(true)
            }
            PIN | DELETE => {
                if self.browse.current().is_some() {
                    if tag == PIN {
                        let selection = self.browse.selection();
                        if !self.history.toggle_pins(&selection, |count| {
                            clipboard_macos::confirm(
                                self.mtm,
                                "Sabitleme kaldırılsın mı?",
                                &format!(
                                    "Saklama süresi veya geçmiş sınırı nedeniyle {count} kart hemen ve kalıcı olarak silinecek."
                                ),
                                "Sabitlemeyi kaldır ve sil",
                                true,
                            )
                        }) {
                            return;
                        }
                    } else if self.browse.queuing {
                        self.queue(REMOVE_STACK);
                        return;
                    } else {
                        let ids = self.browse.selection();
                        if ids.len() > 1
                            && !clipboard_macos::confirm(
                                self.mtm,
                                "Seçili kartlar silinsin mi?",
                                &format!(
                                    "{} kart geçmişten kaldırılacak. Sistem panosu korunacak.",
                                    ids.len()
                                ),
                                "Sil",
                                true,
                            )
                        {
                            return;
                        }
                        self.remove_cards(ids);
                    }
                    self.modified()
                }
            }
            USE | COPY | PLAIN => self.use_card(tag == PLAIN, tag == COPY),
            NEXT_TAB | PREVIOUS_TAB => {
                self.browse.board.clear();
                self.browse.queuing = false;
                self.browse.next_filter(tag == PREVIOUS_TAB);
                self.refresh(true)
            }
            NEXT | PREVIOUS | PAGE_UP | PAGE_DOWN | FIRST | LAST => {
                let delta = match tag {
                    NEXT => 1,
                    PREVIOUS => -1,
                    PAGE_UP => -(self.browse.slots as isize),
                    PAGE_DOWN => self.browse.slots as isize,
                    FIRST => isize::MIN,
                    _ => isize::MAX,
                };
                self.browse.unmark();
                self.browse.step(delta);
                self.render_selection()
            }
            TAB..ROW => {
                if let Some(filter) = TABS.get((tag - TAB) as usize) {
                    self.browse.board.clear();
                    self.browse.queuing = false;
                    self.browse.filter = if self.browse.filter == *filter {
                        Filter::All
                    } else {
                        *filter
                    };
                    self.refresh(true);
                }
            }
            ROW..QUICK_PLAIN | QUICK_PLAIN..=409 => {
                let slot = tag % 50;
                let index = self.browse.offset + slot as usize;
                if slot as usize >= self.browse.slots || index >= self.browse.ids.len() {
                    return;
                }
                self.browse.choose(index, false, false);
                self.command(FOCUS);
                if tag >= QUICK {
                    self.use_card(tag >= QUICK_PLAIN, false)
                } else if tag >= ROW + 50 {
                    self.command(PIN)
                } else if self.history.settings.direct
                    || NSApplication::sharedApplication(self.mtm)
                        .currentEvent()
                        .is_some_and(|e| {
                            matches!(
                                e.r#type(),
                                NSEventType::LeftMouseDown | NSEventType::LeftMouseUp
                            ) && e.clickCount() >= 2
                        })
                {
                    self.command(USE)
                } else {
                    self.render()
                }
            }
            _ if settings => self.setting(tag),
            _ => {}
        }
    }
}
