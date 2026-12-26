//! The athlete-value sync vocabulary and its one pure rule (SYNC-15, NFR-45,
//! BE-84, order 49 of the v0.4 plan).
//!
//! SYNC-15: athlete values — FTP first, then the zone boundaries where the
//! destination exposes them — are synchronised through Intervals.icu only when
//! the operator enables it in settings, **per destination and off by default**,
//! with a direction of `off`, `download` (`intervals → local`, the default when
//! enabled) or `twoWay`. A remote value arrives as a **proposal** with its
//! value, source and timestamp and **never overwrites the local record**: the
//! local record stays authoritative under PLT-17 and WKT-16, so accepting a
//! proposal is an ordinary confirmed FTP write (applies from the next segment
//! boundary) and declining it leaves the stored value untouched.
//!
//! The one rule stated here is the pure comparison of a fetched remote value
//! against the stored local one:
//!
//! * equal values are **no conflict** ([`compare_athlete_value`] answers
//!   `None`);
//! * two different values are a conflict that names **both values with their
//!   timestamps** and **which one would win** ([`AthleteValueConflict`]): the
//!   stored value — the conflict's [`AthleteValueWinner::Local`] — because the
//!   remote copy is a proposal until the athlete confirms it. There is no input
//!   for which this rule answers `Remote`: that is NFR-45's *0 silent
//!   overwrites*, stated once, in one function, tested with 100 injected
//!   conflicts;
//! * [`AthleteValueNewer`] states which timestamp is the later one so the
//!   conflict line can say `Remote · newer` (or `Local · newer`,
//!   `Same instant`, `Unknown`) without the screen doing arithmetic (ADR-0006).
//!
//! Pure: no I/O, no clock, no host name. The use case passes the instants in.

use crate::workout::Watt;

/// The per-destination athlete-value direction (SYNC-15, BE-84): `off` (the
/// fresh-store default), `download` (`intervals → local`, the default when the
/// operator enables the path) or `twoWay` (a locally confirmed FTP is pushed to
/// the destination too).
///
/// The words are the contract's lower-case literals, stated once here and
/// stored in the typed `sync_athlete_values.direction` column with the same
/// three CHECK values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AthleteValueDirection {
    /// Off — the default. Zero requests in both directions; what was already
    /// imported stays and nothing is deleted.
    #[default]
    Off,
    /// `intervals → local`: a fetched value arrives as a proposal only; nothing
    /// is ever pushed.
    Download,
    /// Both ways: a fetched value arrives as a proposal and a locally confirmed
    /// FTP is pushed to the destination.
    TwoWay,
}

impl AthleteValueDirection {
    /// The three words in the order the DSN-07 control draws them
    /// (`Off / Download / Two-way`).
    pub const ALL: [AthleteValueDirection; 3] = [
        AthleteValueDirection::Off,
        AthleteValueDirection::Download,
        AthleteValueDirection::TwoWay,
    ];

    /// The contract's word: `off`, `download` or `twoWay`.
    pub const fn word(self) -> &'static str {
        match self {
            AthleteValueDirection::Off => "off",
            AthleteValueDirection::Download => "download",
            AthleteValueDirection::TwoWay => "twoWay",
        }
    }

    /// Whether the direction lets the app read the destination at all
    /// (`download` or `twoWay`); `off` makes zero requests.
    pub const fn reads(self) -> bool {
        !matches!(self, AthleteValueDirection::Off)
    }

    /// Whether the direction may push a locally confirmed FTP (`twoWay` only).
    pub const fn pushes(self) -> bool {
        matches!(self, AthleteValueDirection::TwoWay)
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "off" => Some(AthleteValueDirection::Off),
            "download" => Some(AthleteValueDirection::Download),
            "twoWay" => Some(AthleteValueDirection::TwoWay),
            _ => None,
        }
    }
}

/// Where the athlete value the app holds came from (SYNC-15: "the athlete
/// record names the source and time of the value it holds").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AthleteValueSource {
    /// The 200 W fresh-store default (WKT-16) — no source and no time yet.
    #[default]
    Default,
    /// A value the athlete confirmed locally (WKT-16).
    Local,
    /// A value that came from Intervals.icu — the proposal the athlete
    /// accepted.
    Intervals,
}

impl AthleteValueSource {
    /// The three sources in the contract's order.
    pub const ALL: [AthleteValueSource; 3] = [
        AthleteValueSource::Default,
        AthleteValueSource::Local,
        AthleteValueSource::Intervals,
    ];

    /// The contract's word: `default`, `local` or `intervals`.
    pub const fn word(self) -> &'static str {
        match self {
            AthleteValueSource::Default => "default",
            AthleteValueSource::Local => "local",
            AthleteValueSource::Intervals => "intervals",
        }
    }

    /// Parse the stored/wire word back; any other value is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "default" => Some(AthleteValueSource::Default),
            "local" => Some(AthleteValueSource::Local),
            "intervals" => Some(AthleteValueSource::Intervals),
            _ => None,
        }
    }
}

/// Which of the two conflicting values carries the later timestamp — the
/// conflict line's `Remote · newer` / `Local · newer` / `Same instant` /
/// `Unknown` word (NFR-45: "shows both values with their timestamps").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AthleteValueNewer {
    /// The local value's timestamp is the later one.
    Local,
    /// The remote value's timestamp is the later one.
    Remote,
    /// Both timestamps are the same instant.
    Same,
    /// At least one side has no timestamp to compare (the 200 W default, or a
    /// destination that exposes no `updated` instant).
    Unknown,
}

impl AthleteValueNewer {
    /// The four words in the contract's order.
    pub const ALL: [AthleteValueNewer; 4] = [
        AthleteValueNewer::Local,
        AthleteValueNewer::Remote,
        AthleteValueNewer::Same,
        AthleteValueNewer::Unknown,
    ];

    /// The contract's word: `local`, `remote`, `same` or `unknown`.
    pub const fn word(self) -> &'static str {
        match self {
            AthleteValueNewer::Local => "local",
            AthleteValueNewer::Remote => "remote",
            AthleteValueNewer::Same => "same",
            AthleteValueNewer::Unknown => "unknown",
        }
    }
}

/// Which of the two conflicting values would win (NFR-45: "shows both values
/// with their timestamps and which one would win").
///
/// Only [`AthleteValueWinner::Local`] is ever answered by
/// [`compare_athlete_value`]: the stored value stays authoritative until the
/// athlete confirms the proposal (SYNC-15, PLT-17, WKT-16) — 0 silent
/// overwrites. The word exists so the conflict statement names the winner
/// instead of leaving it unsaid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AthleteValueWinner {
    /// The stored local value would stand.
    Local,
    /// The remote value would stand (only after the athlete confirmed it —
    /// never the answer of the comparison itself).
    Remote,
}

impl AthleteValueWinner {
    /// The two words.
    pub const ALL: [AthleteValueWinner; 2] =
        [AthleteValueWinner::Local, AthleteValueWinner::Remote];

    /// The contract's word: `local` or `remote`.
    pub const fn word(self) -> &'static str {
        match self {
            AthleteValueWinner::Local => "local",
            AthleteValueWinner::Remote => "remote",
        }
    }
}

/// The remote athlete value one read of the destination returned (SYNC-15,
/// BE-84): the FTP the destination holds, the power-zone boundaries it exposes
/// (empty when it exposes none) and the destination's own `updated` instant
/// when it carries one.
///
/// A pure value: no credential, no HTTP status and no error text live here —
/// those stay in the port's report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteAthleteValue {
    /// The destination's FTP in watts.
    pub ftp_w: Watt,
    /// The destination's exposed power-zone boundaries in watts, in the order
    /// the destination reports them (empty when it exposes none).
    pub power_zones: Vec<u32>,
    /// The destination's own `updated` instant of the settings, epoch
    /// milliseconds; `None` when the destination exposes no timestamp.
    pub updated_at_ms: Option<i64>,
}

/// A conflict between the stored local value and a fetched remote value
/// (SYNC-15, NFR-45, BE-84): both values, both timestamps, which one is newer
/// and which one would win.
///
/// Built only by [`compare_athlete_value`] — a conflict exists only when the
/// two FTP values differ. `winner` is always [`AthleteValueWinner::Local`]: the
/// remote value arrives as a proposal and nothing replaces the stored record
/// without the athlete's confirmation (NFR-45's 0 silent overwrites).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AthleteValueConflict {
    /// The stored local FTP in watts.
    pub local_ftp_w: Watt,
    /// Where the stored local value came from.
    pub local_source: AthleteValueSource,
    /// When the stored local value was recorded, epoch milliseconds; `None`
    /// while the store still holds the 200 W default.
    pub local_at_ms: Option<i64>,
    /// The remote FTP in watts.
    pub remote_ftp_w: Watt,
    /// The remote value's own timestamp, epoch milliseconds; `None` when the
    /// destination exposes none.
    pub remote_at_ms: Option<i64>,
    /// Which timestamp is the later one.
    pub newer: AthleteValueNewer,
    /// Which value would win — always the stored local one (NFR-45).
    pub winner: AthleteValueWinner,
}

/// The local side of the comparison: the FTP the store holds with the source
/// and instant the athlete record names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalAthleteValue {
    /// The stored FTP in watts.
    pub ftp_w: Watt,
    /// Where the stored value came from.
    pub source: AthleteValueSource,
    /// When the stored value was recorded; `None` for the 200 W default.
    pub at_ms: Option<i64>,
}

/// Compare the stored local value against a fetched remote value (SYNC-15,
/// NFR-45, BE-84): `None` when the two FTPs are equal (nothing to decide), the
/// [`AthleteValueConflict`] otherwise — both values with their timestamps,
/// which one is newer and which one would win.
///
/// **The winner is always the local value.** A remote value never replaces the
/// stored record: it arrives as a proposal and the athlete's confirmation is
/// what makes it a write (WKT-16, PLT-17, NFR-45). This is the one statement of
/// that rule; every caller reads the answer instead of re-deriving it.
pub fn compare_athlete_value(
    local: &LocalAthleteValue,
    remote: &RemoteAthleteValue,
) -> Option<AthleteValueConflict> {
    if local.ftp_w == remote.ftp_w {
        return None;
    }
    let newer = newer_of(local.at_ms, remote.updated_at_ms);
    Some(AthleteValueConflict {
        local_ftp_w: local.ftp_w,
        local_source: local.source,
        local_at_ms: local.at_ms,
        remote_ftp_w: remote.ftp_w,
        remote_at_ms: remote.updated_at_ms,
        newer,
        winner: AthleteValueWinner::Local,
    })
}

/// Which of the two instants is the later one; `Unknown` when either side has
/// none, `Same` on an exact tie.
pub fn newer_of(local_at_ms: Option<i64>, remote_at_ms: Option<i64>) -> AthleteValueNewer {
    match (local_at_ms, remote_at_ms) {
        (Some(local), Some(remote)) => {
            if remote > local {
                AthleteValueNewer::Remote
            } else if local > remote {
                AthleteValueNewer::Local
            } else {
                AthleteValueNewer::Same
            }
        }
        _ => AthleteValueNewer::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn watts(value: u16) -> Watt {
        Watt::new(value).unwrap()
    }

    fn local(ftp_w: u16, source: AthleteValueSource, at_ms: Option<i64>) -> LocalAthleteValue {
        LocalAthleteValue {
            ftp_w: watts(ftp_w),
            source,
            at_ms,
        }
    }

    fn remote(ftp_w: u16, updated_at_ms: Option<i64>) -> RemoteAthleteValue {
        RemoteAthleteValue {
            ftp_w: watts(ftp_w),
            power_zones: vec![150, 200, 240, 280, 320],
            updated_at_ms,
        }
    }

    #[test]
    fn direction_words_round_trip_in_the_drawn_order_and_default_be_off() {
        assert_eq!(
            AthleteValueDirection::ALL.map(AthleteValueDirection::word),
            ["off", "download", "twoWay"]
        );
        assert_eq!(
            AthleteValueDirection::default(),
            AthleteValueDirection::Off,
            "off by default (SYNC-15, PLT-17)"
        );
        for direction in AthleteValueDirection::ALL {
            assert_eq!(
                AthleteValueDirection::parse(direction.word()),
                Some(direction),
                "{}",
                direction.word()
            );
        }
        assert_eq!(AthleteValueDirection::parse("two_way"), None);
        assert_eq!(AthleteValueDirection::parse("Download"), None);
        assert!(!AthleteValueDirection::Off.reads());
        assert!(!AthleteValueDirection::Off.pushes());
        assert!(AthleteValueDirection::Download.reads());
        assert!(!AthleteValueDirection::Download.pushes());
        assert!(AthleteValueDirection::TwoWay.reads());
        assert!(AthleteValueDirection::TwoWay.pushes());
    }

    #[test]
    fn source_words_round_trip_and_default_is_the_200_w_default() {
        assert_eq!(
            AthleteValueSource::ALL.map(AthleteValueSource::word),
            ["default", "local", "intervals"]
        );
        assert_eq!(AthleteValueSource::default(), AthleteValueSource::Default);
        for source in AthleteValueSource::ALL {
            assert_eq!(
                AthleteValueSource::parse(source.word()),
                Some(source),
                "{}",
                source.word()
            );
        }
        assert_eq!(AthleteValueSource::parse("garmin"), None);
    }

    #[test]
    fn winner_and_newer_words_are_the_contract_literals() {
        assert_eq!(AthleteValueWinner::Local.word(), "local");
        assert_eq!(AthleteValueWinner::Remote.word(), "remote");
        assert_eq!(AthleteValueWinner::ALL.len(), 2);
        assert_eq!(
            AthleteValueNewer::ALL.map(AthleteValueNewer::word),
            ["local", "remote", "same", "unknown"]
        );
    }

    #[test]
    fn equal_values_are_no_conflict_at_any_timestamp() {
        for remote_at in [None, Some(1_000), Some(5_000)] {
            for local_at in [None, Some(1_000), Some(5_000)] {
                assert_eq!(
                    compare_athlete_value(
                        &local(250, AthleteValueSource::Local, local_at),
                        &remote(250, remote_at)
                    ),
                    None,
                    "250 W on both sides is no conflict (local {local_at:?}, remote {remote_at:?})"
                );
            }
        }
    }

    #[test]
    fn a_differing_remote_value_is_a_conflict_that_names_both_values_and_the_local_winner() {
        let conflict = compare_athlete_value(
            &local(250, AthleteValueSource::Local, Some(1_000)),
            &remote(270, Some(2_000)),
        )
        .expect("270 V 250 W is a conflict");
        assert_eq!(conflict.local_ftp_w, watts(250));
        assert_eq!(conflict.local_source, AthleteValueSource::Local);
        assert_eq!(conflict.local_at_ms, Some(1_000));
        assert_eq!(conflict.remote_ftp_w, watts(270));
        assert_eq!(conflict.remote_at_ms, Some(2_000));
        assert_eq!(
            conflict.newer,
            AthleteValueNewer::Remote,
            "the remote value is the newer one"
        );
        assert_eq!(
            conflict.winner,
            AthleteValueWinner::Local,
            "the stored value stays until the athlete confirms the proposal (NFR-45)"
        );
    }

    #[test]
    fn the_newer_word_covers_local_newer_remote_newer_same_and_unknown() {
        assert_eq!(newer_of(Some(1), Some(2)), AthleteValueNewer::Remote);
        assert_eq!(newer_of(Some(2), Some(1)), AthleteValueNewer::Local);
        assert_eq!(newer_of(Some(2), Some(2)), AthleteValueNewer::Same);
        assert_eq!(newer_of(None, Some(2)), AthleteValueNewer::Unknown);
        assert_eq!(newer_of(Some(2), None), AthleteValueNewer::Unknown);
        assert_eq!(newer_of(None, None), AthleteValueNewer::Unknown);
    }

    #[test]
    fn a_hundred_injected_conflicts_never_hand_the_win_to_the_remote_value() {
        // NFR-45: 100 injected conflicts — remote newer, remote older, equal
        // timestamps, a remote value with no timestamp — and the local value
        // stays the winner in every one of them (the confirmation is what makes
        // the write).
        let mut conflicts = 0;
        for index in 0..100_i64 {
            let local_at = 10_000 + index * 1_000;
            let local_at_ms = Some(local_at);
            let remote_at = match index % 4 {
                0 => Some(local_at + 500), // remote newer
                1 => Some(local_at - 500), // remote older
                2 => local_at_ms,          // equal timestamps
                _ => None,                 // no remote timestamp
            };
            let local_ftp = 200 + (index % 20) as u16;
            let remote_ftp = 200 + ((index + 7) % 20) as u16;
            if local_ftp == remote_ftp {
                continue;
            }
            let conflict = compare_athlete_value(
                &local(local_ftp, AthleteValueSource::Local, local_at_ms),
                &remote(remote_ftp, remote_at),
            )
            .expect("different values are a conflict");
            assert_eq!(
                conflict.winner,
                AthleteValueWinner::Local,
                "conflict {index}: the local value stays authoritative until confirmed"
            );
            assert_eq!(conflict.local_ftp_w, watts(local_ftp));
            assert_eq!(conflict.remote_ftp_w, watts(remote_ftp));
            assert_eq!(conflict.local_at_ms, local_at_ms);
            assert_eq!(conflict.remote_at_ms, remote_at);
            conflicts += 1;
        }
        assert!(
            conflicts >= 95,
            "the script injected {conflicts} differing conflicts of 100"
        );
    }

    #[test]
    fn the_default_value_s_side_has_no_timestamp_and_still_loses_to_the_confirmation_rule() {
        let conflict = compare_athlete_value(
            &local(200, AthleteValueSource::Default, None),
            &remote(260, Some(5_000)),
        )
        .expect("the default differs from the remote value");
        assert_eq!(conflict.newer, AthleteValueNewer::Unknown);
        assert_eq!(conflict.winner, AthleteValueWinner::Local);
        assert_eq!(conflict.local_at_ms, None);
    }
}
