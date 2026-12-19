//! The §9.2 status-strip vocabulary: `setpoint_name` is the only mapping from
//! the domain's setpoint state to the lower-case word the UI prints, and
//! `RideStateDto.setpoint` carries that word. Every state gets its word pinned
//! here — the table was uncovered before and a renamed word reaches the
//! status strip silently otherwise.

use sb_domain::SetpointState;
use sb_ipc::{RideStateDto, setpoint_name};

#[test]
fn every_setpoint_state_maps_to_its_lower_case_status_strip_word() {
    let table = [
        (SetpointState::Idle, "idle"),
        (SetpointState::Requested, "requested"),
        (SetpointState::Applied, "applied"),
        (SetpointState::Drift, "drift"),
        (SetpointState::Retrying, "retrying"),
        (SetpointState::Advisory, "advisory"),
        (SetpointState::Warned, "warned"),
        (SetpointState::Diverted, "diverted"),
        (SetpointState::Resolved, "resolved"),
    ];
    for (state, word) in table {
        assert_eq!(setpoint_name(state), word, "{state:?} must print {word}");
    }
}

#[test]
fn ride_state_dto_serialises_the_setpoint_word_in_camel_case() {
    let dto = RideStateDto {
        ride_id: "ride-1".to_owned(),
        elapsed_ms: 37_500,
        target_w: Some(203),
        setpoint: setpoint_name(SetpointState::Drift),
        paused: false,
        enforcing: false,
        samples: 38,
    };
    let json = serde_json::to_value(&dto).unwrap();
    assert_eq!(json["setpoint"], "drift");
    assert_eq!(json["targetW"], 203);
    assert_eq!(json["elapsedMs"], 37_500);
    assert_eq!(json["samples"], 38);
}
