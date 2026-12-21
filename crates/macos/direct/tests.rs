use super::*;
use objc2_core_graphics::{CGEventField, CGEventType};

#[test]
fn rejects_system_and_self_targets_before_checking_permissions() {
    for pid in [-1, 0, 1, std::process::id() as i32] {
        assert!(!permitted(pid));
        assert!(!paste(pid));
    }
}

#[test]
fn a_target_stays_reachable_behind_a_dialog_but_not_behind_another_app() {
    let own = std::process::id() as i32;
    let (target, other) = (own + 1, own + 2);
    assert!(reachable(target, Some(target)));
    assert!(reachable(target, None));
    assert!(!reachable(target, Some(other)));
    assert!(!reachable(own, None) && !reachable(1, None));
}

#[test]
fn prepares_a_balanced_pair_without_sending_input() -> Result<(), &'static str> {
    let [down, up] = paste_events().ok_or("Could not prepare events")?;
    assert_eq!(CGEvent::r#type(Some(&down)), CGEventType::KeyDown);
    assert_eq!(CGEvent::r#type(Some(&up)), CGEventType::KeyUp);
    assert_eq!(CGEvent::flags(Some(&down)), CGEventFlags::MaskCommand);
    assert!(CGEvent::flags(Some(&up)).is_empty());
    for event in [down, up] {
        assert_eq!(
            CGEvent::integer_value_field(Some(&event), CGEventField::KeyboardEventKeycode),
            i64::from(V_KEY)
        );
    }
    Ok(())
}

#[test]
fn platform_supports_expected_target_check() {
    if available!(macos = 27.3) {
        assert!(target_symbol(false).is_some());
        assert!(target_symbol(true).is_some());
        assert!(!target_allowed(None, false));
    }
}
