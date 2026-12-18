use super::*;

#[test]
fn g513_windows_v_uses_control_and_leaves_paste_free() -> Result<(), Error> {
    let id = HotKeyId::for_index(WIN_V)?;
    assert_eq!(id.modifiers, CONTROL);
    assert_eq!(V_KEY, 0x09);
    assert!(!MODIFIERS.contains(&COMMAND));
    assert_eq!(
        MODIFIERS[..WIN_V],
        [COMMAND | SHIFT, CONTROL | SHIFT, CONTROL | OPTION]
    );
    ACTIVE.set(Some(Binding {
        id,
        callback: || ACTIVE.set(None),
    }));
    assert_eq!(
        dispatch(HotKeyId {
            modifiers: COMMAND,
            ..id
        }),
        NOT_HANDLED
    );
    assert_eq!(dispatch(id), 0);
    Ok(())
}

#[test]
fn only_the_active_shortcut_dispatches() -> Result<(), Error> {
    let id = HotKeyId::for_index(0)?;
    ACTIVE.set(Some(Binding {
        id,
        callback: || ACTIVE.set(None),
    }));
    assert_eq!(dispatch(HotKeyId::for_index(1)?), NOT_HANDLED);
    assert_eq!(dispatch(HotKeyId { signature: 0, ..id }), NOT_HANDLED);
    assert_eq!(dispatch(id), 0);
    assert_eq!(dispatch(id), NOT_HANDLED);
    Ok(())
}

#[test]
fn queue_and_panel_callbacks_are_independent_in_either_order() -> Result<(), Error> {
    let panel = HotKeyId::for_index(2)?;
    let queue = HotKeyId::QUEUE;
    assert_eq!(queue.modifiers, CONTROL | OPTION | COMMAND);
    assert!(!MODIFIERS.contains(&queue.modifiers));
    for (first, second) in [(queue, panel), (panel, queue)] {
        QUEUE.set(Some(Binding {
            id: queue,
            callback: || QUEUE.set(None),
        }));
        ACTIVE.set(Some(Binding {
            id: panel,
            callback: || ACTIVE.set(None),
        }));
        assert_eq!(
            dispatch(HotKeyId {
                modifiers: COMMAND,
                ..queue
            }),
            NOT_HANDLED
        );
        assert_eq!(dispatch(first), 0);
        assert_eq!(dispatch(first), NOT_HANDLED);
        assert_eq!(dispatch(second), 0);
        assert_eq!(dispatch(second), NOT_HANDLED);
    }
    Ok(())
}

#[test]
fn invalid_selection_is_rejected_before_registration() {
    assert!(matches!(
        HotKeyId::for_index(MODIFIERS.len()),
        Err(Error::Invalid)
    ));
}
