//! Global shortcuts delivered on the application's main event loop.
//!
//! AppKit does not register system-wide hotkeys. The private Carbon adapter
//! covers registration functions missing from objc2-carbon 0.3.2. It avoids
//! continuous keyboard monitoring, accessibility permissions and polling.

mod carbon;

use carbon::{Key, install_handler};
use std::cell::Cell;

use objc2::MainThreadMarker;
use thiserror::Error;

// The archive stores indices. Append shortcuts without reordering old IDs.
// WIN_V is Control-V. PC keyboards can map the Windows key to Control.
pub use clipboard_core::WIN_V;

// HIToolbox/Events.h uses Carbon modifier bits, not NSEventModifierFlags.
const COMMAND: u32 = 1 << 8;
const SHIFT: u32 = 1 << 9;
const OPTION: u32 = 1 << 11;
const CONTROL: u32 = 1 << 12;
const V_KEY: u32 = 0x09;
const MODIFIERS: [u32; clipboard_core::PANEL_SHORTCUT_COUNT] =
    [COMMAND | SHIFT, CONTROL | SHIFT, CONTROL | OPTION, CONTROL];
const NOT_HANDLED: i32 = -9874;

/// Failure to reserve a system-wide keyboard shortcut.
#[derive(Debug, Error)]
pub enum Error {
    /// The preference does not refer to a supported combination.
    #[error("Geçersiz kısayol seçimi")]
    Invalid,
    /// The desired shortcut is already in use.
    #[error("Kısayol kullanımda. Başka bir kısayol seçin.")]
    Conflict,
    /// The operating system returned a Carbon status code.
    #[error("Kısayol kaydedilemedi (macOS {0})")]
    System(i32),
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct HotKeyId {
    signature: u32,
    modifiers: u32,
}

impl HotKeyId {
    const QUEUE: Self = Self {
        signature: u32::from_be_bytes(*b"ClpQ"),
        modifiers: CONTROL | OPTION | COMMAND,
    };

    fn for_index(index: usize) -> Result<Self, Error> {
        Ok(Self {
            signature: u32::from_be_bytes(*b"ClpS"),
            modifiers: *MODIFIERS.get(index).ok_or(Error::Invalid)?,
        })
    }
}

#[derive(Clone, Copy)]
struct Binding {
    id: HotKeyId,
    callback: fn(),
}

thread_local! {
    // The system never holds a pointer into Rust-owned state. A callback may
    // safely replace or drop its own shortcut while it runs.
    static ACTIVE: Cell<Option<Binding>> = const { Cell::new(None) };
    static QUEUE: Cell<Option<Binding>> = const { Cell::new(None) };
}

fn dispatch(id: HotKeyId) -> i32 {
    let binding = if id == HotKeyId::QUEUE {
        QUEUE.get()
    } else {
        ACTIVE.get()
    };
    let Some(binding) = binding.filter(|binding| binding.id == id) else {
        return NOT_HANDLED;
    };
    // Do not unwind into the system event dispatcher.
    match std::panic::catch_unwind(binding.callback) {
        Ok(()) => 0,
        Err(_) => NOT_HANDLED,
    }
}

fn remove_handler_if_idle() {
    if ACTIVE.get().is_none() && QUEUE.get().is_none() {
        carbon::remove_handler();
    }
}

/// A temporary ⌃⌥⌘V registration. Drop it when the queue is empty or disabled.
/// The normal ⌘V shortcut remains entirely under the focused app's control.
pub struct QueueShortcut {
    _key: Key,
}

impl QueueShortcut {
    /// Install the queue binding until the returned registration is dropped.
    pub fn register(mtm: MainThreadMarker, callback: fn()) -> Result<Self, Error> {
        if QUEUE.get().is_some() {
            return Err(Error::Conflict);
        }
        let key = Key::reserve(mtm, HotKeyId::QUEUE)?;
        install_handler(mtm)?;
        QUEUE.set(Some(Binding {
            id: HotKeyId::QUEUE,
            callback,
        }));
        Ok(Self { _key: key })
    }
}

impl Drop for QueueShortcut {
    fn drop(&mut self) {
        QUEUE.set(None);
        remove_handler_if_idle();
    }
}

/// Dropping this value releases the panel shortcut independently of the queue.
pub struct Shortcut {
    mtm: MainThreadMarker,
    key: Key,
    binding: Binding,
}

impl Shortcut {
    /// Register the stored shortcut ID after initializing AppKit.
    pub fn register(mtm: MainThreadMarker, index: usize, callback: fn()) -> Result<Self, Error> {
        if ACTIVE.get().is_some() {
            return Err(Error::Conflict);
        }
        let id = HotKeyId::for_index(index)?;
        let key = Key::reserve(mtm, id)?;
        install_handler(mtm)?;
        let binding = Binding { id, callback };
        ACTIVE.set(Some(binding));
        Ok(Self { mtm, key, binding })
    }

    /// Reserve the replacement first so a conflict keeps the old shortcut live.
    pub fn change(&mut self, index: usize) -> Result<(), Error> {
        let id = HotKeyId::for_index(index)?;
        if id != self.binding.id {
            self.key = Key::reserve(self.mtm, id)?;
            self.binding.id = id;
            ACTIVE.set(Some(self.binding));
        }
        Ok(())
    }
}

impl Drop for Shortcut {
    fn drop(&mut self) {
        ACTIVE.set(None);
        remove_handler_if_idle();
    }
}

#[cfg(test)]
mod tests;
