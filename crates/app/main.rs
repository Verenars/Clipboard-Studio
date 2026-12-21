//! Composition root for the native menu-bar application.
mod backup;
mod controller;
mod demo;
mod export;
mod idle_workload;
mod launch;
mod wake;

use clipboard_macos::direct;
use launch::{Check, Launch};
use objc2::{MainThreadMarker, rc::autoreleasepool};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSPasteboard};

fn main() -> Result<(), String> {
    let mtm = MainThreadMarker::new().ok_or("AppKit ana iş parçacığı gerekli.")?;
    let launch = Launch::parse(std::env::args_os().skip(1));
    // Drain AppKit's startup temporaries before restoring history, creating
    // the status item and (on first launch) building the panel.
    let app = autoreleasepool(|_| {
        let app = NSApplication::sharedApplication(mtm);
        // The bundle already says so in Info.plist. Cargo runs without one.
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        app
    });
    if launch.check != Some(Check::Access) {
        let started = autoreleasepool(|_| controller::start(mtm, launch.mode, launch.show));
        if let Err(error) = started {
            // Finder and login items discard standard error.
            if launch.mode.is_production() {
                clipboard_macos::alert(mtm, "Clipboard Studio açılamadı", &error);
            }
            return Err(error);
        }
    }
    if let Some(check) = launch.check {
        return autoreleasepool(|_| {
            app.finishLaunching();
            if check != Check::Access {
                controller::did_launch();
            }
            match check {
                Check::Access => {
                    direct::access_status();
                    // Only policy metadata, never the clipboard's contents.
                    let behavior = NSPasteboard::generalPasteboard().accessBehavior();
                    println!("Pasteboard access behavior: {}", behavior.0);
                    Ok(())
                }
                Check::Capture => controller::check_capture(),
                Check::Ui => controller::check_ui(),
            }
        });
    }
    if launch.request_access && !direct::trusted() && !direct::request_access(mtm) {
        direct::return_focus(mtm, None);
    }
    app.run();
    Ok(())
}
