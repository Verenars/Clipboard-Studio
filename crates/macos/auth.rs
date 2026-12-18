//! One native macOS authentication per explicit request to open a locked board.
//! The application receives only the decision, never a biometric or password.

use std::sync::{
    Mutex,
    mpsc::{self, Receiver},
};

use block2::RcBlock;
use dispatch2::{DispatchQueue, MainThreadBound};
use objc2::{MainThreadMarker, runtime::Bool};
use objc2_foundation::{NSError, ns_string};
use objc2_local_authentication::{LAContext, LAPolicy};

type Reply = RcBlock<dyn Fn(Bool, *mut NSError)>;

// LocalAuthentication invokes a block on its own private queue. Transfer
// only the boolean result and take the completion once to break ownership
// of the context as soon as the system replies.
fn reply(finish: impl FnOnce(bool) + Send + 'static) -> Reply {
    let pending = Mutex::new(Some(finish));
    RcBlock::new(move |success: Bool, error: *mut NSError| {
        let Some(finish) = pending.lock().ok().and_then(|mut slot| slot.take()) else {
            return;
        };
        finish(success.as_bool() && error.is_null());
    })
}

/// Start on the AppKit thread. Use `try_recv` on the main loop. Only an
/// explicit `Ok(true)` can reveal the requested board. Drop the receiver to
/// discard a late result when the user leaves the board or closes the panel.
pub fn request() -> Result<Receiver<bool>, String> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| String::from("Kimlik doğrulama ana iş parçacığında başlatılmalı."))?;
    let policy = LAPolicy::DeviceOwnerAuthentication;
    // SAFETY: LAContext's standard constructor has no arguments. A fresh
    // context defaults to zero Touch ID reuse. The SDK policy is available
    // on every supported Mac and is checked before starting the evaluation.
    let context = unsafe {
        let context = LAContext::new();
        context
            .canEvaluatePolicy_error(policy)
            .map_err(|error| error.localizedDescription().to_string())?;
        context
    };
    let (sender, receiver) = mpsc::channel();
    let keep_alive = MainThreadBound::new(context.clone(), mtm);
    let callback = reply(move |granted| {
        DispatchQueue::main().exec_async(move || {
            // Release the last client reference on its original thread.
            drop(keep_alive);
            let _ = sender.send(granted);
        });
    });
    // SAFETY: A nonempty localized reason is mandatory. The heap block
    // accepts the declared BOOL and nullable NSError pointer, captures
    // only Send state behind a mutex, and never dereferences the pointer.
    unsafe {
        context.evaluatePolicy_localizedReason_reply(
            policy,
            ns_string!("kilitli panonun içeriğini göstermek"),
            &callback,
        );
    }
    Ok(receiver)
}

#[cfg(test)]
mod tests;
