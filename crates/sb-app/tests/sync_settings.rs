//! The `SyncSettings` use case through the testkit double only (BE-53,
//! SYNC-16, D-V4-8): no path, no SQL, no file I/O above the port.

use sb_app::{AppError, SyncDestination, SyncSettings, SyncSwitchKind, SyncSwitches};
use sb_ports::PortError;
use sb_testkit::InMemorySyncSwitches;

#[test]
fn a_fresh_store_reads_all_four_switches_off() {
    let mut port = InMemorySyncSwitches::new();
    let settings = SyncSettings::new(&mut port);
    let switches = settings.sync_switches("intervals").unwrap();
    assert_eq!(switches, SyncSwitches::ALL_OFF);
    for kind in SyncSwitchKind::ALL {
        assert!(!switches.is_on(kind), "{} must be off", kind.word());
    }
    assert_eq!(
        settings.switches(SyncDestination::Intervals).unwrap(),
        SyncSwitches::ALL_OFF
    );
}

#[test]
fn each_switch_persists_independently_through_the_contract_words() {
    let mut port = InMemorySyncSwitches::new();
    let mut settings = SyncSettings::new(&mut port);
    let mut expected = SyncSwitches::ALL_OFF;
    for kind in SyncSwitchKind::ALL {
        let saved = settings
            .set_sync_switch("intervals", kind.word(), true)
            .unwrap_or_else(|error| panic!("turn {} on: {error}", kind.word()));
        expected.set(kind, true);
        assert_eq!(saved, expected);
        let loaded = settings.sync_switches("intervals").unwrap();
        assert_eq!(loaded, expected);
        for other in SyncSwitchKind::ALL {
            assert_eq!(
                loaded.is_on(other),
                other == kind || expected.is_on(other),
                "after turning {} on, {} has the expected value",
                kind.word(),
                other.word()
            );
        }
    }

    for kind in SyncSwitchKind::ALL {
        let saved = settings
            .set_sync_switch("intervals", kind.word(), false)
            .unwrap_or_else(|error| panic!("turn {} off: {error}", kind.word()));
        expected.set(kind, false);
        assert_eq!(saved, expected);
        assert_eq!(settings.sync_switches("intervals").unwrap(), expected);
    }
    assert_eq!(expected, SyncSwitches::ALL_OFF);
}

#[test]
fn the_typed_use_case_methods_read_and_write_one_switch() {
    let mut port = InMemorySyncSwitches::new();
    let mut settings = SyncSettings::new(&mut port);
    let saved = settings
        .set_switch(SyncDestination::Intervals, SyncSwitchKind::RideUpload, true)
        .unwrap();
    assert_eq!(
        saved,
        SyncSwitches::ALL_OFF.with(SyncSwitchKind::RideUpload, true)
    );
    assert_eq!(
        settings.switches(SyncDestination::Intervals).unwrap(),
        saved
    );
}

#[test]
fn an_invalid_destination_or_switch_word_is_a_loud_store_error_and_changes_nothing() {
    let mut port = InMemorySyncSwitches::new();
    let mut settings = SyncSettings::new(&mut port);
    let saved = settings
        .set_sync_switch("intervals", "rideUpload", true)
        .unwrap();

    for (destination, kind) in [
        ("wahoo", "rideUpload"),
        ("Intervals", "rideUpload"),
        ("intervals", "rideupload"),
        ("intervals", "bogus"),
    ] {
        let err = settings
            .set_sync_switch(destination, kind, false)
            .expect_err("an unknown word is refused");
        assert!(
            matches!(err, AppError::Port(PortError::Store(_))),
            "{destination}/{kind}: expected a store error, got {err:?}"
        );
        assert!(!err.is_retryable(), "an unknown word is not retryable");
        assert_eq!(
            settings.sync_switches("intervals").unwrap(),
            saved,
            "a refused write changes nothing"
        );
    }

    let err = settings
        .sync_switches("wahoo")
        .expect_err("an unknown destination read is refused");
    assert!(
        matches!(err, AppError::Port(PortError::Store(_))),
        "got {err:?}"
    );
    assert!(!err.is_retryable());

    // BE-83, SYNC-10: `garmin` is the pull-only destination word; its switches
    // row is its own (all off at first run) and leaves the others untouched.
    assert_eq!(
        settings.sync_switches("garmin").unwrap(),
        SyncSwitches::ALL_OFF,
        "the pull-only source starts with every switch off"
    );
    let garmin = settings
        .set_sync_switch("garmin", "metadata", true)
        .expect("the garmin destination word is valid");
    assert_eq!(
        garmin,
        SyncSwitches::ALL_OFF.with(SyncSwitchKind::Metadata, true)
    );
    assert_eq!(settings.sync_switches("intervals").unwrap(), saved);
    assert_eq!(
        settings.sync_switches("strava").unwrap(),
        SyncSwitches::ALL_OFF
    );

    // BE-80, SYNC-11: `strava` is the second valid destination word; its
    // switches row is its own and leaves the Intervals.icu row untouched.
    let strava = settings
        .set_sync_switch("strava", "rideUpload", true)
        .expect("the strava destination word is valid");
    assert_eq!(
        strava,
        SyncSwitches::ALL_OFF.with(SyncSwitchKind::RideUpload, true)
    );
    assert_eq!(settings.sync_switches("strava").unwrap(), strava);
    assert_eq!(settings.sync_switches("intervals").unwrap(), saved);
}
