//! Native macOS services for Clipboard Studio.
//!
//! The host owns the AppKit event loop and schedules capture. This library
//! translates clipboard data to and from [`clipboard_core::Content`], and
//! separates registration, permission requests and user-initiated actions.
//! Tests use [`Pasteboard::isolated`] to avoid the system clipboard.

pub mod auth;
pub mod calendar;
mod confirmation;
pub mod direct;
pub mod drag;
mod pasteboard;
pub mod services;
pub mod shortcut;

pub use confirmation::{alert, choose_file, confirm};
pub use pasteboard::Pasteboard;
