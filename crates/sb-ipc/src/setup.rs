//! Setup contract (RC-13: PLT-21)

use serde::Serialize;
use ts_rs::TS;

/// One permission row of the setup screen (`SetupDto.permissionRows`, RC-13,
/// PLT-21, §8.11, DSN-08 `08 Setup` / `L06 Setup`): the row word, the state
/// the platform reports and the short purpose line the screen prints under
/// the row label.
///
/// `row` is one of the five permission rows PLT-21 names: `bluetoothScan`,
/// `location`, `notifications`, `backgroundActivity`, `batteryExemption`.
/// `state` is one of the three setup words: `notAsked`, `granted`, `denied`.
/// There is **no fourth word** for a permission a platform cannot raise: the
/// list carries only the rows the platform actually raises (Q47 = a), so a
/// client with nothing to ask answers an **empty** `permissionRows` list —
/// the Linux laptop, which never shows a checkbox for a permission it cannot
/// request — rather than rows in an invented state. `purpose` is the purpose
/// line §8.11 states for the row ("find and control the trainer, the pedals
/// and the straps"; "keep recording when the screen is locked"), built by the
/// core so UI-47 prints the core's sentence and no UI string duplicates it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SetupPermissionRowDto {
    /// The permission row word: `bluetoothScan`, `location`, `notifications`,
    /// `backgroundActivity` or `batteryExemption` (PLT-21) — UI-47's row
    /// label and the `row` the `ask_permission { row }` command names.
    pub row: &'static str,
    /// The setup state word: `notAsked`, `granted` or `denied` — UI-47's row
    /// tick, exclamation mark and status word.
    pub state: &'static str,
    /// The short purpose line §8.11 states for the row — UI-47's purpose
    /// line under the row label; a denied row prints what stops working.
    pub purpose: &'static str,
}

/// One [`SetupPermissionRowDto`] row of the setup screen (RC-13, PLT-21,
/// BE-79): the row word, the state the platform reports and the purpose line.
pub fn setup_permission_row_dto(
    row: &'static str,
    state: &'static str,
    purpose: &'static str,
) -> SetupPermissionRowDto {
    SetupPermissionRowDto {
        row,
        state,
        purpose,
    }
}

/// The athlete block of the setup screen (`SetupDto.athlete`, RC-13, PLT-21,
/// §8.11, `YOUR NUMBERS` of `08 Setup` / `L06 Setup`): the two athlete values
/// a ride needs, with their defaults visible — the same values
/// [`AthleteSettingsDto`] carries, so the setup screen and the settings block
/// cannot disagree about them.
///
/// FTP is entered by hand and **defaults to 200 W** while
/// `ftpIsDefault` is `true`, which it stays until an FTP is confirmed for the
/// first time (WKT-16); UI-47 shows its default label while true. Max HR has
/// **no default** (ANA-12): a fresh store answers `maxHrBpm: null` and
/// `maxHrSource: null` — UI-47 prints `not set` — and `maxHrSource` is the
/// source word of a stored value: `measured` when typed or stepped,
/// `estimated` after `Estimate from age` (220 − age).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SetupAthleteDto {
    /// The base FTP in whole watts (WKT-16); `200` while `ftpIsDefault` is
    /// true — UI-47's `FTP` stepper value.
    pub ftp_w: u16,
    /// `true` until an FTP is confirmed for the first time (WKT-16); UI-47
    /// shows its default label while true.
    pub ftp_is_default: bool,
    /// The athlete's max HR in bpm (`1…=255`); `null` on a fresh store and
    /// until the athlete types or steps it or estimates it from age — never a
    /// default (ANA-12). UI-47's `MAX HEART RATE` row prints `not set` while
    /// null.
    pub max_hr_bpm: Option<u8>,
    /// The source word of `maxHrBpm`: `measured` when typed or stepped,
    /// `estimated` after `Estimate from age`; `null` together with
    /// `maxHrBpm` (ANA-12). UI-47 labels an estimate as an estimate with the
    /// ±10–12 bpm typical-deviation note.
    pub max_hr_source: Option<&'static str>,
}

/// The answer of `setup_state {}` (RC-13, PLT-21, §8.11, DSN-08 `08 Setup` /
/// `L06 Setup`, BE-79): the first-run flag, the permission rows the platform
/// raises and the athlete block. The first-run step renders this answer in
/// both compositions.
///
/// `firstRun` is `true` until `complete_setup` has run once (BE-79's
/// `first_run_done` setting): the setup screen is the first-run step, a
/// second start answers `firstRun: false`, and the screen is reachable again
/// from Settings. `permissionRows` carries **only the rows the platform
/// actually raises** (Q47 = a): on the Linux laptop that is the empty list
/// (`[]`), and UI-47 then renders the athlete block and `Continue` and no
/// checkbox for a permission it cannot request; a platform that raises
/// dialogs answers its rows in PLT-21's order, each with its purpose line.
/// There is no row for a permission a platform cannot request and no word
/// invented for one: the list is empty or it is real.
///
/// Commands fixed by RC-13: `setup_state {}` answers this DTO;
/// `ask_permission { row }` raises that one system dialog and answers the
/// rebuilt `SetupDto` (that row's state moved to `granted` or `denied`; on a
/// platform with no dialog the rows do not change); `complete_setup { ftpW,
/// maxHrBpm, maxHrSource }` validates through the existing settings rules of
/// WK-16/ANA-12, writes FTP and max HR through the settings paths and marks
/// the first run done, answering the rebuilt `SetupDto` with
/// `firstRun: false`. No job, progress or cancel type: every command is one
/// synchronous answer or an error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename_all = "camelCase")]
pub struct SetupDto {
    /// `true` until `complete_setup` has run once — the flag that makes the
    /// `setup` route the first-run step; `false` on every later start.
    pub first_run: bool,
    /// The permission rows the platform actually raises, in PLT-21's order —
    /// the empty list on a platform with no OS permission dialogs (Q47 = a,
    /// the Linux laptop); UI-47's permission rows.
    pub permission_rows: Vec<SetupPermissionRowDto>,
    /// The athlete block: FTP with its default flagged and max HR with its
    /// source — UI-47's `YOUR NUMBERS` block.
    pub athlete: SetupAthleteDto,
}

/// The [`SetupDto`] of the `setup_state`, `ask_permission` and
/// `complete_setup` commands (RC-13, PLT-21, BE-79): the first-run flag, the
/// permission rows the platform raises (possibly none, Q47 = a) and the
/// athlete block.
pub fn setup_dto(
    first_run: bool,
    permission_rows: Vec<SetupPermissionRowDto>,
    athlete: SetupAthleteDto,
) -> SetupDto {
    SetupDto {
        first_run,
        permission_rows,
        athlete,
    }
}

/// Map the setup use case's [`sb_app::SetupView`] onto the RC-13 [`SetupDto`]
/// (BE-79, PLT-21): the first-run flag, the permission rows the platform
/// probe reports (possibly none, Q47 = a) and the athlete block. The mapper
/// is the one place the view's words become the wire fields — no logic and no
/// arithmetic above the core (ADR-0006).
pub fn setup_view_dto(view: &sb_app::SetupView) -> SetupDto {
    setup_dto(
        view.first_run,
        view.permission_rows
            .iter()
            .map(|row| setup_permission_row_dto(row.row, row.state, row.purpose))
            .collect(),
        SetupAthleteDto {
            ftp_w: view.athlete.ftp_w,
            ftp_is_default: view.athlete.ftp_is_default,
            max_hr_bpm: view.athlete.max_hr_bpm,
            max_hr_source: view.athlete.max_hr_source,
        },
    )
}
