//! Only this module enters HIToolbox. A key registration is unique,
//! thread-bound and unregistered on drop, independently of the shared handler.

use super::{Error, HotKeyId, NOT_HANDLED, V_KEY, dispatch};
use objc2::MainThreadMarker;
use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::{NonNull, null_mut};

const EXCLUSIVE: u32 = 1;
const HOT_KEY_EXISTS: i32 = -9878;

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}

const PRESSED: EventType = EventType {
    class: u32::from_be_bytes(*b"keyb"),
    kind: 5,
};

type Handle = *mut c_void;
type Handler = unsafe extern "C" fn(Handle, Handle, Handle) -> i32;

// SAFETY: Signatures match HIToolbox/CarbonEvents{,Core}.h on macOS.
// MacTypes.h defines ItemCount and ByteCount as unsigned long (64 bits).
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> Handle;
    fn InstallEventHandler(
        target: Handle,
        handler: Handler,
        count: usize,
        events: *const EventType,
        context: Handle,
        result: *mut Handle,
    ) -> i32;
    fn RemoveEventHandler(handler: Handle) -> i32;
    fn RegisterEventHotKey(
        key_code: u32,
        modifiers: u32,
        id: HotKeyId,
        target: Handle,
        options: u32,
        result: *mut Handle,
    ) -> i32;
    fn UnregisterEventHotKey(key: Handle) -> i32;
    fn GetEventParameter(
        event: Handle,
        name: u32,
        kind: u32,
        actual_kind: *mut u32,
        size: usize,
        actual_size: *mut usize,
        data: Handle,
    ) -> i32;
}

thread_local! {
    // Carbon rejects installing the same handler twice on one target.
    static HANDLER: Cell<Option<NonNull<c_void>>> = const { Cell::new(None) };
}

unsafe extern "C" fn pressed(_: Handle, event: Handle, _: Handle) -> i32 {
    let mut id = HotKeyId::default();
    // SAFETY: Carbon supplies a live event during this callback. The direct
    // object of a hotkey event is an EventHotKeyID, with exactly this layout.
    let status = unsafe {
        GetEventParameter(
            event,
            u32::from_be_bytes(*b"----"),
            u32::from_be_bytes(*b"hkid"),
            null_mut(),
            size_of::<HotKeyId>(),
            null_mut(),
            (&raw mut id).cast(),
        )
    };
    if status != 0 {
        return NOT_HANDLED;
    }
    dispatch(id)
}

fn checked(status: i32, handle: Handle) -> Result<NonNull<c_void>, Error> {
    match status {
        0 => NonNull::new(handle).ok_or(Error::System(status)),
        HOT_KEY_EXISTS => Err(Error::Conflict),
        code => Err(Error::System(code)),
    }
}

pub(super) struct Key(NonNull<c_void>);

impl Key {
    pub(super) fn reserve(_mtm: MainThreadMarker, id: HotKeyId) -> Result<Self, Error> {
        let mut key = null_mut();
        // SAFETY: Main-thread execution is proven by the marker. The target
        // lives for the application lifetime and Carbon fills the out pointer.
        let status = unsafe {
            RegisterEventHotKey(
                V_KEY,
                id.modifiers,
                id,
                GetApplicationEventTarget(),
                EXCLUSIVE,
                &raw mut key,
            )
        };
        checked(status, key).map(Self)
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: Unique ownership of a live registration, never sent off-thread.
        unsafe { UnregisterEventHotKey(self.0.as_ptr()) };
    }
}

pub(super) fn install_handler(_mtm: MainThreadMarker) -> Result<(), Error> {
    if HANDLER.get().is_none() {
        let mut handler = null_mut();
        // SAFETY: The main-thread token guards the target. The sole event
        // descriptor and callback are static. No user-data pointer is passed.
        let status = unsafe {
            InstallEventHandler(
                GetApplicationEventTarget(),
                pressed,
                1,
                &PRESSED,
                null_mut(),
                &raw mut handler,
            )
        };
        HANDLER.set(Some(checked(status, handler)?));
    }
    Ok(())
}

pub(super) fn remove_handler() {
    if let Some(handler) = HANDLER.take() {
        // SAFETY: Taking the sole handle removes it once, on the installing
        // thread. Carbon permits removal from inside the callback.
        unsafe { RemoveEventHandler(handler.as_ptr()) };
    }
}

#[test]
fn identifies_a_system_shortcut_conflict() {
    assert!(matches!(
        checked(HOT_KEY_EXISTS, null_mut()),
        Err(Error::Conflict)
    ));
    assert!(matches!(
        checked(-9868, null_mut()),
        Err(Error::System(-9868))
    ));
}
