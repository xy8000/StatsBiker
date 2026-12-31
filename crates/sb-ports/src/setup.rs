//! The setup-permission vocabulary (BE-79, PLT-21, §8.11, Q47 = a).
//!
//! PLT-21 names five permission rows and three state words. The host probe
//! answers only the rows the platform actually raises (Q47 = a): the Linux
//! laptop raises no OS permission dialog, so its list is empty; a platform
//! that raises dialogs answers its rows in PLT-21's order. There is no fourth
//! state word for a permission a platform cannot raise — the RC-13 contract
//! carries none, and neither does this vocabulary.

/// One of the five permission rows PLT-21 names, in the fixed order of §8.11.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetupPermissionRow {
    /// Bluetooth scan and connect — find and control the trainer, the pedals
    /// and the straps.
    BluetoothScan,
    /// Location, where the platform requires it for BLE scanning.
    Location,
    /// Notifications — a running ride and a dropped trainer.
    Notifications,
    /// Background activity — keep recording when the screen is locked.
    BackgroundActivity,
    /// Battery-optimisation exemption — keep the app awake while a ride records.
    BatteryExemption,
}

impl SetupPermissionRow {
    /// The five rows in PLT-21's order.
    pub const ALL: [SetupPermissionRow; 5] = [
        SetupPermissionRow::BluetoothScan,
        SetupPermissionRow::Location,
        SetupPermissionRow::Notifications,
        SetupPermissionRow::BackgroundActivity,
        SetupPermissionRow::BatteryExemption,
    ];

    /// The wire and storage word of the row (RC-13 `SetupPermissionRowDto.row`).
    pub const fn word(self) -> &'static str {
        match self {
            SetupPermissionRow::BluetoothScan => "bluetoothScan",
            SetupPermissionRow::Location => "location",
            SetupPermissionRow::Notifications => "notifications",
            SetupPermissionRow::BackgroundActivity => "backgroundActivity",
            SetupPermissionRow::BatteryExemption => "batteryExemption",
        }
    }

    /// Parse the wire word; `None` for anything else (a loud refusal at the
    /// command edge, never a guessed row).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "bluetoothScan" => Some(SetupPermissionRow::BluetoothScan),
            "location" => Some(SetupPermissionRow::Location),
            "notifications" => Some(SetupPermissionRow::Notifications),
            "backgroundActivity" => Some(SetupPermissionRow::BackgroundActivity),
            "batteryExemption" => Some(SetupPermissionRow::BatteryExemption),
            _ => None,
        }
    }

    /// The §8.11 purpose line printed under the row's label — the core's one
    /// sentence, so the setup screen and any other surface state the same
    /// reason for the permission.
    pub const fn purpose(self) -> &'static str {
        match self {
            SetupPermissionRow::BluetoothScan => {
                "find and control the trainer, the pedals and the straps"
            }
            SetupPermissionRow::Location => {
                "Android requires it for BLE discovery; the app does not record or use a position"
            }
            SetupPermissionRow::Notifications => {
                "say that a ride is running and that the trainer dropped, with the screen off; and that cluster sync is running while the app is minimised"
            }
            SetupPermissionRow::BackgroundActivity => {
                "keep recording with the screen locked and keep cluster sync running while the app is minimised"
            }
            SetupPermissionRow::BatteryExemption => "keep the app awake while a ride records",
        }
    }
}

/// The three setup states RC-13 fixes: `notAsked`, `granted` and `denied`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetupPermissionState {
    /// No OS dialog was shown yet for the row.
    NotAsked,
    /// The platform granted the permission.
    Granted,
    /// The platform refused the permission; the screen says what stops working.
    Denied,
}

impl SetupPermissionState {
    /// The wire contract word of the state.
    pub const fn word(self) -> &'static str {
        match self {
            SetupPermissionState::NotAsked => "notAsked",
            SetupPermissionState::Granted => "granted",
            SetupPermissionState::Denied => "denied",
        }
    }

    /// Parse the wire word; `None` for anything else (no invented state word).
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "notAsked" => Some(SetupPermissionState::NotAsked),
            "granted" => Some(SetupPermissionState::Granted),
            "denied" => Some(SetupPermissionState::Denied),
            _ => None,
        }
    }
}

/// One permission row the platform reports: the row and its state now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetupPermission {
    pub row: SetupPermissionRow,
    pub state: SetupPermissionState,
}

impl SetupPermission {
    pub const fn new(row: SetupPermissionRow, state: SetupPermissionState) -> Self {
        Self { row, state }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_five_rows_carry_the_plt_21_words_and_a_purpose_each() {
        assert_eq!(
            SetupPermissionRow::ALL.map(SetupPermissionRow::word),
            [
                "bluetoothScan",
                "location",
                "notifications",
                "backgroundActivity",
                "batteryExemption"
            ]
        );
        for row in SetupPermissionRow::ALL {
            assert_eq!(SetupPermissionRow::parse(row.word()), Some(row));
            assert!(
                !row.purpose().is_empty(),
                "every row carries its §8.11 purpose line"
            );
        }
        assert_eq!(SetupPermissionRow::parse("other"), None);
        assert_eq!(SetupPermissionRow::parse(""), None);
    }

    #[test]
    fn the_three_state_words_are_the_contract_words_and_no_invented_fourth() {
        assert_eq!(
            [
                SetupPermissionState::NotAsked.word(),
                SetupPermissionState::Granted.word(),
                SetupPermissionState::Denied.word(),
            ],
            ["notAsked", "granted", "denied"]
        );
        for state in [
            SetupPermissionState::NotAsked,
            SetupPermissionState::Granted,
            SetupPermissionState::Denied,
        ] {
            assert_eq!(SetupPermissionState::parse(state.word()), Some(state));
        }
        assert_eq!(SetupPermissionState::parse("notApplicable"), None);
        assert_eq!(SetupPermissionState::parse("allowed"), None);
        let reported = SetupPermission::new(
            SetupPermissionRow::Notifications,
            SetupPermissionState::Granted,
        );
        assert_eq!(reported.row, SetupPermissionRow::Notifications);
        assert_eq!(reported.state, SetupPermissionState::Granted);
    }
}
