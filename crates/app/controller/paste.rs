//! Assemble a selection and commit one paste into the previous frontmost app.
use super::*;

impl App {
    pub(super) fn use_card(&mut self, plain: bool, force_copy: bool) {
        let ids = self.browse.selection();
        if ids
            .iter()
            .any(|id| !self.history.visible(*id, self.browse.unlocked.as_deref()))
        {
            return;
        }
        let clips: Vec<_> = ids
            .iter()
            .filter_map(|id| self.history.get(*id).map(|e| &*e.content))
            .collect();
        if clips.is_empty() {
            return;
        }
        if clips.len() != ids.len() || !self.board.write_many(&clips, plain) {
            self.notice("Bu içerik seçilen biçimde kopyalanamadı.");
            self.render();
            return;
        }
        if self.browse.queuing && !force_copy {
            self.record_queue(false);
            self.browse.dequeue(&ids);
            self.browse.refresh(&self.history, false, calendar::day);
            self.sync_queue();
        }
        self.finish_copy(force_copy);
    }

    pub(super) fn finish_copy(&mut self, force_copy: bool) {
        if self.receiver {
            println!("CARD_CLICK=true READY={}", self.is_direct());
        }
        if self.storage.is_none() && !self.receiver {
            self.notice("Örnek özel panoya yazıldı. Sistem panosu değişmedi.");
            self.render();
            return;
        }
        if !force_copy
            && self.can_attempt_paste()
            && let Some(pid) = self.front
        {
            self.delivery = Some((pid, Instant::now(), self.board.last_write()));
            self.native.delayed_paste();
        }
        self.hide()
    }
}
