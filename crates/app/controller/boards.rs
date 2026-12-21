//! Explicit authentication gates for named boards.
use super::*;

impl App {
    pub(super) fn open_board(&mut self, name: String) {
        self.browse.unlocked = None;
        if self.history.settings.locked.contains(&name) {
            self.hide();
            match clipboard_macos::auth::request() {
                Ok(result) => {
                    self.auth = Some(Authentication {
                        result,
                        board: name,
                        since: Instant::now(),
                        // The focus may still be on its way back.
                        pid: direct::front_pid().or(self.front),
                    })
                }
                Err(error) => {
                    self.notice(error);
                    self.show_shelf()
                }
            }
        } else {
            self.browse.board = name;
            self.browse.filter = Filter::All;
            self.browse.queuing = false;
            self.refresh(true);
        }
    }

    pub(super) fn poll_auth(&mut self) {
        use std::sync::mpsc::TryRecvError;
        let Some(auth) = self.auth.take() else { return };
        if auth.since.elapsed() > Duration::from_secs(90) {
            return;
        }
        match auth.result.try_recv() {
            Ok(true)
                if self.history.settings.locked.contains(&auth.board)
                    && auth.pid.is_none_or(|pid| direct::front_pid() == Some(pid)) =>
            {
                self.show_shelf();
                self.browse.unlocked = Some(auth.board.clone());
                self.browse.board = auth.board;
                self.refresh(true);
            }
            Err(TryRecvError::Empty) => self.auth = Some(auth),
            _ => {}
        }
    }

    pub(super) fn toggle_lock(&mut self) {
        let name = self.browse.board.clone();
        if name.is_empty() {
            return;
        }
        let locked = self.history.settings.locked.contains(&name);
        if locked && self.browse.unlocked.as_ref() != Some(&name) {
            return;
        }
        let (title, message, action) = if locked {
            (
                "Pano kilidi kaldırılsın mı?",
                "Kartlar genel geçmişte ve arama sonuçlarında görünecek.",
                "Kilidi kaldır",
            )
        } else {
            (
                "Pano kilitlensin mi?",
                "Panoyu açmak için macOS kimlik doğrulaması gerekecek. Bu kilit disk arşivini şifrelemez.",
                "Kilitle",
            )
        };
        if clipboard_macos::confirm(self.mtm, title, message, action, false) {
            self.apply_lock(&name, !locked);
        }
    }

    pub(super) fn apply_lock(&mut self, name: &str, locked: bool) {
        if self.history.set_locked(name, locked) {
            self.undo = None;
            self.drop_locked_draft();
            self.reset_browse();
            self.save();
            self.notice(if !locked {
                "Pano kilidi kaldırıldı."
            } else {
                "Pano kilitlendi."
            });
            self.refresh(true);
        }
    }
}
