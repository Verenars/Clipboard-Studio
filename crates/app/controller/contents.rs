//! Editing, OCR, image rotation and temporary paste queues.
use super::*;

impl App {
    pub(super) fn edit(&mut self, tag: isize) {
        self.begin();
        let rename = tag == RENAME;
        let id = if tag == NEW {
            None
        } else {
            self.browse.current()
        };
        if id.is_none() && tag != NEW {
            return;
        }
        let value = if let Some(e) = id.and_then(|i| self.history.get(i)) {
            if rename {
                &e.label
            } else if let Content::Text { plain, .. } = &*e.content {
                plain
            } else {
                return;
            }
        } else {
            ""
        };
        let direct = self.is_direct();
        if let Some(p) = &mut self.panel {
            p.edit(&self.native.target, id, rename, value, direct);
        }
    }

    /// Derived text opens as a draft. The source cards and queue remain intact.
    pub(super) fn derive_text(&mut self, tag: isize) {
        let result = if tag == MERGE {
            merge_text(&self.history, &self.browse.selection())
        } else {
            self.browse
                .current()
                .and_then(|id| self.history.get(id))
                .and_then(|entry| entry.rgb())
                .map(|[r, g, b]| {
                    if tag == COLOR_HEX {
                        format!("#{r:02X}{g:02X}{b:02X}")
                    } else {
                        format!("rgb({r}, {g}, {b})")
                    }
                })
                .ok_or("Önce bir renk kartı seçin.")
        };
        match result {
            Ok(text) => {
                let direct = self.is_direct();
                if let Some(panel) = &mut self.panel {
                    panel.edit(&self.native.target, None, false, &text, direct);
                }
            }
            Err(reason) => {
                self.notice(reason);
                self.render();
            }
        }
    }

    /// Paste a working copy without editing the original or consuming the queue.
    pub(super) fn use_draft(&mut self) {
        let Some(Page::Editor(editor)) = self.page() else {
            return;
        };
        if editor.rename
            || editor
                .id
                .is_some_and(|id| !self.history.visible(id, self.browse.unlocked.as_deref()))
        {
            return;
        }
        let plain = editor.text.string().to_string();
        if plain.trim().is_empty() || plain.len() > clipboard_core::MAX_CLIP_BYTES {
            editor
                .message
                .setStringValue(ns_string!("Boş metin veya 8 MiB sınırı aşıldı."));
            return;
        }
        if !self.board.write(&Content::Text { plain, rich: None }, true) {
            if let Some(Page::Editor(editor)) = self.page() {
                editor
                    .message
                    .setStringValue(ns_string!("Taslak kopyalanamadı."));
            }
            return;
        }
        if self.storage.is_none() && !self.receiver {
            self.show_shelf();
        }
        self.finish_copy(false);
    }

    pub(super) fn commit_edit(&mut self) {
        let Some(Page::Editor(editor)) = self.page() else {
            return;
        };
        let value = editor.text.string().to_string();
        let (id, rename) = (editor.id, editor.rename);
        let mut next = id;
        if let Some(id) = id
            && self.history.get(id).is_none()
        {
            self.notice("Kart artık mevcut değil.");
            self.show_shelf();
            return;
        }
        if rename {
            if let Some(id) = id {
                self.history.rename(id, &value);
            }
        } else {
            let content = Content::Text {
                plain: value,
                rich: None,
            };
            next = if let Some(id) = id {
                // A no-op edit must preserve RTF/HTML and the existing stable ID.
                if self.history.get(id).is_some_and(|e| matches!(
                    (&*e.content,&content), (Content::Text{plain:before,..},Content::Text{plain:after,..}) if before==after)) {
                    Some(id)
                } else {
                    self.history.replace(id, content)
                }
            } else {
                self.history.push(content, "Clipboard Studio".into())
            };
            if next.is_none() {
                if let Some(Page::Editor(editor)) = self.page() {
                    editor.message.setStringValue(ns_string!(
                        "Kayıt eklenemedi. İçeriği, sınırı ve duraklatmayı denetleyin."
                    ));
                }
                return;
            }
        }
        if let (Some(old), Some(new)) = (id, next)
            && old != new
        {
            self.browse.replace_id(old, new);
        }
        if id.is_none() {
            self.reset_browse();
        }
        self.browse.refresh(&self.history, true, calendar::day);
        if let Some(i) = self.browse.ids.iter().position(|id| Some(*id) == next) {
            self.browse.select(i)
        }
        self.modified();
        self.show_shelf();
    }

    pub(super) fn queue(&mut self, tag: isize) {
        if tag == STACK_NEXT {
            self.begin();
            if self.browse.stack.is_empty() {
                self.notice("Sıra boş. Kartları ⇧⌘C ile ekleyin.");
                self.show_shelf();
                return;
            }
        }
        if tag == STACK_CLEAR {
            self.record_queue(false);
            if let Some((deletion, _)) = &mut self.undo {
                deletion.queue.clear();
            }
            self.notice("Yapıştırma sırası boşaltıldı.");
        }
        let b = &mut self.browse;
        let at = b.selected;
        match tag {
            ENQUEUE => {
                b.enqueue();
                self.notice(format!(
                    "Sırada {} kart var.    ⌃⌥⌘V  Sıradakini kullan",
                    self.browse.stack.len()
                ));
                self.sync_queue();
                self.render();
                return;
            }
            STACK_LEFT | STACK_RIGHT if b.queuing => {
                let dest = at.saturating_add_signed(if tag == STACK_LEFT { -1 } else { 1 });
                if dest < b.stack.len() {
                    b.stack.swap(dest, at);
                }
            }
            STACK_CLEAR => b.stack.clear(),
            REMOVE_STACK => {
                let chosen = b.selection();
                b.dequeue(&chosen);
            }
            STACK | STACK_NEXT | STACK_ALL => {
                b.queuing = tag != STACK || !b.queuing;
                b.query.clear();
                b.filter = Filter::All;
                b.board.clear();
                b.refresh(&self.history, true, calendar::day);
                if tag == STACK_ALL {
                    b.marked = b.ids.clone();
                }
                if tag != STACK {
                    self.use_card(false, false);
                    return;
                }
            }
            _ => return,
        }
        self.refresh(false);
        self.sync_queue();
    }

    pub(super) fn image(&mut self, rotate: bool) {
        if self.image_job.is_some() {
            self.notice("Görsel işleniyor…");
            self.render();
            return;
        }
        let Some(id) = self.browse.current() else {
            return;
        };
        let Some(clip) = self.history.get(id).map(|e| e.content.clone()) else {
            return;
        };
        if !matches!(*clip, Content::Image { .. }) {
            return;
        }
        let worker = std::thread::Builder::new()
            .name("clipboard-image".into())
            .spawn(move || {
                let Content::Image { data, .. } = &*clip else {
                    return Err("Görsel bulunamadı.".to_owned());
                };
                if rotate {
                    clipboard_imaging::rotate(data).map(|data| Content::Image { data, png: true })
                } else {
                    clipboard_imaging::recognize(data)
                        .map(|plain| Content::Text { plain, rich: None })
                }
            });
        if let Ok(handle) = worker {
            self.image_job = Some(ImageJob { id, rotate, handle });
            self.notice("Görsel bu Mac’te işleniyor…");
        } else {
            self.notice("Görsel işleme başlatılamadı.")
        }
        self.show_shelf();
    }

    pub(super) fn finish_image(&mut self) {
        let Some(job) = self.image_job.take() else {
            return;
        };
        let result = job
            .handle
            .join()
            .unwrap_or_else(|_| Err("Görsel işleme durdu.".to_owned()));
        self.apply_image_result(job.id, job.rotate, result);
    }

    pub(super) fn apply_image_result(
        &mut self,
        source: u64,
        rotate: bool,
        result: Result<Content, String>,
    ) {
        if !self.history.visible(source, None) {
            return;
        }
        let content = match result {
            Ok(content) => content,
            Err(error) => {
                self.notice(error);
                self.render();
                return;
            }
        };
        // Decide before refreshing. The user may have selected another card,
        // entered a field or switched to the queue while Vision was running.
        let follow = !rotate
            && self.browse.current() == Some(source)
            && self.browse.marked.is_empty()
            && !self.browse.queuing
            && self.drag.is_none()
            && self
                .panel
                .as_ref()
                .is_some_and(|p| matches!(p.page, Page::Shelf(_)) && p.editor().is_none());
        let id = if rotate {
            self.history.replace(source, content)
        } else {
            self.history.push(content, "Metin Tanıma".into())
        };
        let Some(id) = id else {
            self.notice("Sonuç eklenemedi. Geçmiş sınırını veya filtreleri kontrol edin.");
            self.render();
            return;
        };
        if rotate {
            self.browse.replace_id(source, id);
            match self.panel.as_mut().map(|p| &mut p.page) {
                Some(Page::Editor(e)) if e.id == Some(source) => e.id = Some(id),
                Some(Page::Board(b)) if b.id == source => b.id = id,
                _ => {}
            }
            self.notice("Görsel döndürüldü.");
        } else {
            self.notice("Tanınan metin geçmişe eklendi.");
        }
        self.modified();
        if follow && let Some(i) = self.browse.ids.iter().position(|item| *item == id) {
            self.browse.select(i);
            self.render_selection();
        }
    }
}

fn merge_text(history: &History, ids: &[u64]) -> Result<String, &'static str> {
    if ids.len() < 2 {
        return Err("Birleştirmek için en az iki metin kartı seçin.");
    }
    let mut output = String::new();
    for id in ids {
        if !history.visible(*id, None) {
            return Err("Seçilen kart artık erişilebilir değil.");
        }
        let Some(Content::Text { plain, .. }) = history.get(*id).map(|e| &*e.content) else {
            return Err("Yalnızca metin, kod ve bağlantı kartları birleştirilebilir.");
        };
        if !output.is_empty() {
            output.push('\n');
        }
        if plain.len() > clipboard_core::MAX_CLIP_BYTES.saturating_sub(output.len()) {
            return Err("Birleştirilen metin 8 MiB sınırını aşıyor.");
        }
        output.push_str(plain);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merge_is_in_selection_order_and_does_not_copy_locked_content() -> Result<(), &'static str> {
        let mut h = History::new();
        let mut add = |s: &str| {
            h.push(
                Content::Text {
                    plain: s.into(),
                    rich: None,
                },
                "Test".into(),
            )
            .ok_or("kart")
        };
        let a = add("A")?;
        let b = add("B")?;
        assert!(merge_text(&h, &[a]).is_err());
        assert_eq!(merge_text(&h, &[a, b])?, "A\nB");
        assert_eq!(h.items().len(), 2);
        assert!(h.assign_board(a, "Kilit"));
        assert!(h.set_locked("Kilit", true));
        assert!(merge_text(&h, &[b, a]).is_err());
        Ok(())
    }
}
