use super::*;

// Exercise only the completion block. No LAContext or prompt is created.
#[test]
fn cancellation_cannot_turn_into_a_late_success() {
    let (sender, receiver) = mpsc::channel();
    let callback = reply(move |accepted| {
        let _ = sender.send(accepted);
    });
    callback.call((Bool::NO, std::ptr::null_mut()));
    callback.call((Bool::YES, std::ptr::null_mut()));
    assert_eq!(receiver.try_recv(), Ok(false));
    assert_eq!(receiver.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

#[test]
fn success_requires_no_error() {
    for (error, accepted) in [
        (std::ptr::null_mut(), true),
        (std::ptr::dangling_mut(), false),
    ] {
        let (sender, receiver) = mpsc::channel();
        let callback = reply(move |result| {
            let _ = sender.send(result);
        });
        callback.call((Bool::YES, error));
        assert_eq!(receiver.try_recv(), Ok(accepted));
    }
}
