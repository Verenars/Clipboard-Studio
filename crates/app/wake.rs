//! One timer on AppKit's main queue. No worker, event tap or polling of keys.
//! Steady capture never backs off, even after a long period of inactivity.
use crate::controller;
use dispatch2::{
    _dispatch_source_type_timer, DispatchObject, DispatchQueue, DispatchRetained, DispatchSource,
    DispatchTime,
};
use std::time::{Duration, Instant};

#[derive(Default, Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) enum Wake {
    Capture,
    Pending,
    At(Instant),
    #[default]
    Sleep,
}

impl Wake {
    /// A paused, empty session with no UI or outstanding work can stop
    /// entirely. A timed pause must not defer the next scheduled resume.
    pub(crate) fn paused(pending: bool, deadlines: [Option<Instant>; 4], now: Instant) -> Self {
        let first = deadlines.into_iter().flatten().min();
        if pending
            && first.is_none_or(|t| t.saturating_duration_since(now) > Duration::from_secs(2))
        {
            Self::Pending
        } else {
            first.map_or(Self::Sleep, Self::At)
        }
    }

    /// Initial delay, interval and coalescing tolerance in nanoseconds.
    fn timing(self, now: Instant) -> Option<(i64, u64, u64)> {
        match self {
            Self::Capture => Some((250_000_000, 250_000_000, 40_000_000)),
            Self::Pending => Some((2_000_000_000, 2_000_000_000, 400_000_000)),
            Self::At(t) => {
                let ns = t
                    .saturating_duration_since(now)
                    .as_nanos()
                    .clamp(1, i64::MAX as u128);
                Some((ns as i64, DispatchTime::FOREVER.0, 40_000_000))
            }
            Self::Sleep => None,
        }
    }
}

#[derive(Default)]
pub(super) struct Timer {
    plan: Wake,
    source: Option<DispatchRetained<DispatchSource>>,
}

extern "C" fn fire(_: *mut std::ffi::c_void) {
    // The handler never borrows a Rust pointer through its C context.
    objc2::rc::autoreleasepool(|_| controller::tick());
}

impl Timer {
    pub(super) fn set(&mut self, plan: Wake) {
        if self.plan == plan && !matches!(plan, Wake::At(_)) {
            return;
        }
        // Re-arm one-shots from their absolute deadline even if the previous
        // callback was coalesced, early or nested inside a modal AppKit call.
        self.plan = plan;
        let Some((delay, interval, leeway)) = plan.timing(Instant::now()) else {
            if let Some(source) = self.source.take() {
                source.cancel();
            }
            return;
        };
        let start = DispatchTime::NOW.time(delay);
        if let Some(source) = &self.source {
            source.set_timer(start, interval, leeway);
            return;
        }
        // SAFETY: libdispatch's static TIMER descriptor requires a zero handle
        // and mask. The main queue is process-owned and all app state stays on it.
        let source = unsafe {
            DispatchSource::new(
                (&raw const _dispatch_source_type_timer).cast_mut(),
                0,
                0,
                Some(DispatchQueue::main()),
            )
        };
        source.set_event_handler_f(fire);
        source.set_timer(start, interval, leeway);
        source.activate();
        self.source = Some(source);
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        if let Some(source) = &self.source {
            source.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_the_capture_interval_and_leeway() {
        assert_eq!(
            Wake::Capture.timing(Instant::now()),
            Some((250_000_000, 250_000_000, 40_000_000))
        );
    }

    #[test]
    fn pauses_without_polling_and_prioritizes_due_work() {
        let now = Instant::now();
        let soon = now + Duration::from_millis(300);
        let later = now + Duration::from_secs(60);
        assert_eq!(Wake::paused(false, [None; 4], now), Wake::Sleep);
        assert!(Wake::Sleep.timing(now).is_none());
        assert_eq!(Wake::paused(true, [None; 4], now), Wake::Pending);
        assert_eq!(
            Wake::paused(false, [None, Some(later), None, None], now),
            Wake::At(later)
        );
        assert_eq!(
            Wake::paused(true, [Some(later), None, Some(soon), None], now),
            Wake::At(soon)
        );
        assert_eq!(
            Wake::At(soon).timing(now),
            Some((300_000_000, u64::MAX, 40_000_000))
        );
        assert_eq!(
            Wake::At(soon).timing(later),
            Some((1, u64::MAX, 40_000_000))
        );
    }
}
