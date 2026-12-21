//! Controller and state transitions. Clipboard and AppKit objects never leave
//! the main thread. The optional disk writer receives immutable Rust snapshots.
use crate::{
    demo,
    launch::Mode,
    wake::{Timer, Wake},
};
use clipboard_core::{Content, Filter, History, Refusal, Removed};
use clipboard_macos::{
    Pasteboard, calendar, direct, services,
    shortcut::{self, Shortcut},
};
use clipboard_presentation::{Browse, Recording, TABS};
use clipboard_storage::Storage;
use clipboard_ui::{Events, Native, Page, Panel, Selection, action::*};
use objc2::{MainThreadMarker, Message, rc::Retained};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventModifierFlags as Flags, NSEventType, NSMenu, NSText, NSTextView,
    NSView,
};
use objc2_foundation::{NSString, ns_string};
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

// AppKit can re-enter during orderOut or makeFirstResponder. Nested focus
// notifications describe our own transitions, not an external dismissal.
fn with<R: Default>(call: impl FnOnce(&mut App) -> R) -> R {
    access(|app| {
        let value = call(app);
        app.schedule();
        value
    })
}

fn access<R: Default>(call: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|slot| {
        if let Ok(mut state) = slot.try_borrow_mut()
            && let Some(app) = state.as_mut()
        {
            return call(app);
        }
        R::default()
    })
}

struct ImageJob {
    id: u64,
    rotate: bool,
    handle: std::thread::JoinHandle<Result<Content, String>>,
}

struct Authentication {
    result: std::sync::mpsc::Receiver<bool>,
    board: String,
    since: Instant,
    /// The application behind the panel. Unknown if the user opened the panel
    /// by launching this application again.
    pid: Option<i32>,
}

struct App {
    idle_probe: bool,
    receiver: bool,
    wait_for_receiver: bool,
    mtm: MainThreadMarker,
    native: Native,
    timer: Timer,
    work: capture::Work,
    shortcut: Option<Shortcut>,
    queue_shortcut: Option<shortcut::QueueShortcut>,
    recording: bool,
    resume_at: Option<Instant>,
    storage: Option<Storage>,
    board: Pasteboard,
    history: History,
    /// Pinned cards left no room for the last copy.
    full: bool,
    panel: Option<Panel>,
    draft: Option<drafts::Draft>,
    browse: Browse,
    front: Option<i32>,
    source: Option<String>,
    resize: Option<f64>,
    delivery: Option<(i32, Instant, isize)>,
    undo: Option<(undo::Deletion, Instant)>,
    auth: Option<Authentication>,
    image_job: Option<ImageJob>,
    drag: Option<(Retained<NSEvent>, Retained<NSView>, u64)>,
    last_housekeeping: Instant,
    message: Option<(String, Instant)>,
    wheel: f64,
    last_scroll: Instant,
}

/// Called from AppKit's launch notification. The command-line checks that
/// manually finish launching also use this path without entering NSApp.run.
pub(super) fn did_launch() {
    access(|a| {
        if !a.native.status_ready() {
            a.native
                .update(a.history.settings.paused, a.recording, a.key_name());
        }
        if a.idle_probe && a.native.status_ready() {
            eprintln!("READY {}", a.history.items().len());
        }
    });
}

static EVENTS: Events = Events {
    did_launch,
    command,
    changed,
    lost_focus,
    key,
    mouse,
    scroll,
    update_filters,
    apply_filter,
    items_menu,
    menu,
    flush,
    deliver,
};

pub fn start(mtm: MainThreadMarker, mode: Mode, show: bool) -> Result<(), String> {
    let receiver = matches!(mode, Mode::Receiver { .. });
    let (storage, history, board, first) = if receiver {
        let mut history = History::new();
        let board = Pasteboard::isolated();
        let name = board.private_board().ok_or("Özel pano yok")?.name();
        println!("BOARD={name}");
        direct::access_status();
        history
            .push(
                Content::Text {
                    plain: "Clipboard Studio • Tek tık 42".into(),
                    rich: None,
                },
                "Canlı test".into(),
            )
            .map_err(|error| format!("Deneme kartı oluşmadı. {error}"))?;
        (None, history, board, false)
    } else if mode == Mode::Idle {
        let mut history = History::new();
        let mut board = Pasteboard::isolated();
        crate::idle_workload::populate(&mut board, &mut history)?;
        (None, history, board, false)
    } else if mode == Mode::Demo {
        let mut history = History::new();
        let mut board = Pasteboard::isolated();
        demo::populate(&mut board, &mut history)?;
        (None, history, board, true)
    } else {
        let (mut store, mut history, first) = Storage::open().map_err(|error| error.to_string())?;
        let enable_direct =
            mode == Mode::EnableDirect && !store.blocked && !history.settings.direct;
        if enable_direct {
            history.settings.direct = true;
        }
        store.save_on_startup(&history, first || enable_direct);
        (Some(store), history, Pasteboard::new(mtm), first)
    };
    let shortcut = if matches!(mode, Mode::Demo | Mode::Idle) {
        None
    } else {
        Shortcut::register(mtm, history.settings.shortcut, hotkey)
            .map_err(|error| eprintln!("{error}"))
            .ok()
    };
    let mut app = App {
        idle_probe: mode == Mode::Idle,
        receiver,
        wait_for_receiver: matches!(mode, Mode::Receiver { wait: false }),
        mtm,
        native: Native::new(mtm, &EVENTS),
        timer: Timer::default(),
        work: capture::Work::Full,
        shortcut,
        queue_shortcut: None,
        recording: false,
        resume_at: None,
        storage,
        history,
        full: false,
        board,
        panel: None,
        draft: None,
        browse: Browse::default(),
        front: None,
        source: None,
        resize: None,
        delivery: None,
        undo: None,
        auth: None,
        image_job: None,
        drag: None,
        last_housekeeping: Instant::now(),
        message: None,
        wheel: 0.,
        last_scroll: Instant::now(),
    };
    app.schedule();
    // The paste test shows the panel once its receiver is in front. Opening it
    // earlier would fix the target to the application that started the test.
    let unreachable = app.shortcut.is_none() && !app.wait_for_receiver;
    let show = show || first || unreachable || app.storage.as_ref().is_some_and(|s| s.blocked);
    APP.with(|state| *state.borrow_mut() = Some(app));
    if show && mode != Mode::Idle {
        command(OPEN)
    }
    Ok(())
}

pub fn menu() -> Option<Retained<NSMenu>> {
    with(|a| {
        Some(a.native.menu(
            a.history.settings.paused,
            a.recording,
            a.shortcut.as_ref().map(|_| a.history.settings.shortcut),
        ))
    })
}
pub fn changed() {
    with(|a| {
        if let Some(Page::Shelf(s)) = a.page() {
            a.browse.query = s.search.stringValue().to_string();
            a.browse.queuing = false;
            a.refresh(true);
        }
    })
}
pub fn lost_focus() {
    with(|a| {
        if a.storage.is_some() || a.browse.unlocked.is_some() {
            a.suspend_panel()
        }
    })
}
fn hotkey() {
    with(|a| {
        if a.receiver {
            println!("HOTKEY=true");
        }
        a.command(TOGGLE);
    });
}
pub fn flush() {
    with(|a| {
        a.draft = None;
        if let Some(s) = &mut a.storage {
            s.flush(&a.history)
        }
    })
}
pub fn tick() {
    access(App::on_timer)
}
pub fn deliver() {
    with(|a| {
        if let Some((pid, time, generation)) = a.delivery.take()
            && time.elapsed() < Duration::from_millis(450)
            && !a.visible()
            && a.board.unchanged_since(generation)
        {
            let sent = (!a.receiver || direct::is_receiver(pid)) && direct::paste(pid);
            if a.receiver {
                println!("DELIVERY={sent}");
            }
            if !sent {
                a.notice("Hedef veya izin değişti. Kart panoda kaldı.");
            }
        }
    });
}

pub fn command(tag: isize) {
    if tag == FILTERS {
        input::show_filters();
        return;
    }
    if tag == QUIT {
        if let Some(mtm) = MainThreadMarker::new() {
            NSApplication::sharedApplication(mtm).terminate(None)
        }
        return;
    }
    with(|app| app.command(tag));
}

impl App {
    fn key_name(&self) -> &'static str {
        if self.shortcut.is_some() {
            clipboard_presentation::shortcut_name(self.history.settings.shortcut)
        } else {
            "Atanmadı"
        }
    }

    fn page(&self) -> Option<&Page> {
        self.panel.as_ref().map(|p| &p.page)
    }
    fn visible(&self) -> bool {
        self.panel.as_ref().is_some_and(Panel::visible)
    }
    fn can_attempt_paste(&self) -> bool {
        self.front.is_some_and(|pid| {
            self.storage.is_some() || (self.receiver && direct::is_receiver(pid))
        }) && self.history.settings.direct
            && direct::trusted()
    }
    fn is_direct(&self) -> bool {
        self.can_attempt_paste() && self.front.is_some_and(direct::permitted)
    }
    fn notice(&mut self, msg: impl Into<String>) {
        self.message = Some((msg.into(), Instant::now()))
    }

    /// Explain why a menu item or global shortcut had no effect. These also
    /// work while the panel is hidden, where a status line would go unseen.
    fn announce(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        self.notice(msg.clone());
        if self.visible() {
            self.render();
        } else {
            self.show_shelf();
        }
        if let Some(Page::Editor(editor)) = self.page() {
            editor.say(&msg);
        }
    }
}
mod actions;
mod boards;
mod capture;
mod contents;
mod drafts;
mod input;
mod panel;
mod paste;
mod preferences;
mod undo;
mod verify;

use input::{apply_filter, items_menu, key, mouse, scroll, update_filters};
pub use verify::{check_capture, check_ui};
