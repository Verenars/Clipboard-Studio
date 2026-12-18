//! AppKit delegates route events into the host through explicit callbacks.
//! Storing only function pointers keeps controls independent of controller
//! lifetimes, mutable app state and other crates' event loops.
use objc2::rc::Retained;
use objc2_app_kit::{NSEvent, NSMenu};

/// Bound once at launch. AppKit invokes these on the application's main thread.
/// An input callback returns true only when it has consumed the event.
pub struct Events {
    pub did_launch: fn(),
    pub command: fn(isize),
    pub changed: fn(),
    pub lost_focus: fn(),
    pub key: fn(&NSEvent) -> bool,
    pub mouse: fn(&NSEvent) -> bool,
    pub scroll: fn(&NSEvent) -> bool,
    pub update_filters: fn(&NSMenu),
    pub apply_filter: fn(&str),
    pub items_menu: fn() -> Option<Retained<NSMenu>>,
    pub menu: fn() -> Option<Retained<NSMenu>>,
    pub flush: fn(),
    pub deliver: fn(),
}
