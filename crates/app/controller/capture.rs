//! Scheduling, background task completion and capture policy.
use super::*;

/// Recomputed only on state changes and maintenance, not on every poll.
pub(super) enum Work {
    Full,
    Poll,
    PollAndAge,
}

impl Work {
    fn plan(busy: bool, maintenance: bool) -> Self {
        match (busy, maintenance) {
            (true, _) => Self::Full,
            (false, true) => Self::PollAndAge,
            (false, false) => Self::Poll,
        }
    }

    fn poll_only(&self, last_maintenance: Instant) -> bool {
        match self {
            Self::Full => false,
            Self::Poll => true,
            Self::PollAndAge => last_maintenance.elapsed() < Duration::from_secs(60),
        }
    }
}

impl App {
    pub(super) fn schedule(&mut self) {
        let pending = self.auth.is_some()
            || self.image_job.is_some()
            || self.wait_for_receiver
            || self.storage.as_ref().is_some_and(Storage::pending);
        let maintain = self.panel.is_some() || self.history.needs_maintenance();
        self.work = Work::plan(
            self.history.settings.paused
                || pending
                || self.undo.is_some()
                || self.message.is_some()
                || self.resume_at.is_some(),
            maintain,
        );
        let plan = if self.history.settings.paused {
            let maintenance = maintain.then(|| self.last_housekeeping + Duration::from_secs(60));
            let draft = self.draft.as_ref().map(|d| d.deadline);
            Wake::paused(
                pending,
                [
                    self.resume_at,
                    maintenance.into_iter().chain(draft).min(),
                    self.undo
                        .as_ref()
                        .map(|(_, t)| *t + Duration::from_secs(10)),
                    self.message
                        .as_ref()
                        .map(|(_, t)| *t + Duration::from_secs(5)),
                ],
                Instant::now(),
            )
        } else {
            Wake::Capture
        };
        self.timer.set(plan);
    }

    /// User actions recompute the plan. Between actions, an unchanged
    /// generation cannot create work or change a repeating timer's deadline.
    pub(super) fn on_timer(&mut self) {
        if self
            .draft
            .as_ref()
            .is_some_and(|d| Instant::now() >= d.deadline)
        {
            self.draft = None;
        }
        if self.work.poll_only(self.last_housekeeping) {
            if !self.capture() {
                return;
            }
        } else {
            self.tick();
        }
        self.schedule();
    }

    pub(super) fn tick(&mut self) {
        if self
            .resume_at
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.set_pause(false, None);
        }
        if self.wait_for_receiver && direct::front_pid().is_some_and(direct::is_receiver) {
            self.wait_for_receiver = false;
            self.show_shelf();
        }
        if self.auth.is_some() {
            self.poll_auth();
        }
        if self
            .undo
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed() >= Duration::from_secs(10))
        {
            self.undo = None;
        }
        if self
            .image_job
            .as_ref()
            .is_some_and(|j| j.handle.is_finished())
        {
            self.finish_image();
        }
        if let Some(s) = &mut self.storage
            && s.pending()
        {
            let error = s.error;
            s.poll(&self.history);
            if error != s.error {
                self.render()
            }
        }
        self.capture();
        if self.last_housekeeping.elapsed() >= Duration::from_secs(60) {
            self.last_housekeeping = Instant::now();
            if self.history.purge_expired() {
                self.modified()
            } else if matches!(self.page(), Some(Page::Shelf(_))) && self.visible() {
                // A negative age filter or "yesterday" can gain its first
                // match even while the current results are empty.
                if !self.browse.queuing
                    && !self.history.items().is_empty()
                    && History::query_tracks_time(&self.browse.query, calendar::day)
                {
                    self.refresh(false)
                } else {
                    self.render()
                }
            }
        }
        if self
            .message
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed() >= Duration::from_secs(5))
        {
            self.message = None;
            self.render();
        }
    }

    /// Return whether a payload reached the history. A rejected clip can
    /// rebuild the duplicate table and must re-enable its idle cleanup.
    pub(super) fn capture(&mut self) -> bool {
        let s = &self.history.settings;
        if s.paused {
            return false;
        }
        let Some((content, source)) = self.board.poll(s.capture_images, &s.excluded) else {
            return false;
        };
        match self.history.push(content, source) {
            Ok(id) => {
                if self.recording && !self.browse.stack.contains(&id) {
                    self.browse.stack.push(id);
                }
                self.modified();
            }
            // Nothing else would tell the user that new copies are lost.
            Err(Refusal::Full) if !self.full => {
                self.full = true;
                self.render();
            }
            Err(_) => {}
        }
        true
    }

    /// Persist the paused state but never silently resume on a later launch.
    /// Skip any value copied while paused, including a copy made during sleep.
    pub(super) fn set_pause(&mut self, paused: bool, duration: Option<Duration>) {
        self.recording = false;
        self.history.settings.paused = paused;
        self.resume_at = duration
            .filter(|_| paused)
            .and_then(|d| Instant::now().checked_add(d));
        self.board.skip_current();
        self.native.update(paused, false, self.key_name());
        self.save();
        self.message = None;
        self.render();
    }

    pub(super) fn record_queue(&mut self, on: bool) {
        if self.recording != on {
            self.recording = on;
            self.native.update(
                self.history.settings.paused,
                self.recording,
                self.key_name(),
            );
        }
    }

    pub(super) fn sync_queue(&mut self) {
        if self.browse.stack.is_empty() {
            self.queue_shortcut = None;
        } else if self.queue_shortcut.is_none() && self.storage.is_some() {
            match shortcut::QueueShortcut::register(self.mtm, || command(STACK_NEXT)) {
                Ok(h) => self.queue_shortcut = Some(h),
                Err(_) => self.notice("Sıra kısayolu kullanımda. Menüden sıradakini kullanın."),
            }
        }
    }

    pub(super) fn modified(&mut self) {
        self.full = false;
        self.drop_locked_draft();
        if !self.browse.stack.is_empty() {
            if !self.visible() {
                self.browse.prune_queue(&self.history);
            }
            self.sync_queue();
        }
        if self.history.settings.persistent {
            self.save()
        }
        if self.visible() {
            if !self.browse.board.is_empty()
                && !self
                    .history
                    .items()
                    .iter()
                    .any(|e| e.board == self.browse.board)
            {
                self.browse.board.clear();
            }
            self.refresh(false);
        }
    }

    pub(super) fn save(&mut self) {
        if let Some(storage) = &mut self.storage {
            storage.save(&self.history)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_work_always_runs_and_idle_time_does_not_trigger_empty_updates() {
        let now = Instant::now();
        let aged = now - Duration::from_secs(61);
        for maintenance in [false, true] {
            assert!(!Work::plan(true, maintenance).poll_only(now));
        }
        assert!(Work::plan(false, false).poll_only(aged));
        assert!(Work::plan(false, true).poll_only(now));
        assert!(!Work::plan(false, true).poll_only(aged));
    }
}
