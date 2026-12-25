//! The setup use case: the first-run step and the athlete-values capture
//! (BE-79, PLT-21, §8.11, DSN-08 `08 Setup` / `L06 Setup`, Q47 = a).
//!
//! One read answers the setup screen ([`setup_state`]): the first-run flag
//! (the inverse of the stored `first_run_done` setting, `true` on a fresh
//! store), the permission rows the platform probe actually raises (Q47 = a:
//! the **empty** list on the Linux laptop, PLT-21's order on a platform that
//! raises dialogs) and the athlete block from the stored settings with its
//! defaults visible (FTP 200 W flagged `ftp_is_default` until confirmed,
//! WKT-16; max HR no default with its source, ANA-12).
//!
//! * **[`ask_permission`]** delegates one permission request to the probe
//!   ([`HostCapabilitiesPort::ask_permission`]) and answers the rebuilt
//!   setup view: on a platform with no dialog the rows do not change and the
//!   state the platform reports comes back (Q47 = a decides what the screen
//!   shows, not this call).
//! * **[`complete_setup`]** validates the athlete values through the
//!   existing settings rules — FTP inside the WKT-16 `150–400 W` range
//!   ([`sb_domain::validate_ftp`]), max HR a `1…=255` bpm pair with its
//!   `measured` / `estimated` source word or absent (ANA-12) — writes both
//!   through [`SettingsPort`] (the same paths as [`Settings::set_ftp`] and
//!   [`Settings::set_max_hr`], WK-16/ANA-12), marks the first run done and
//!   answers the rebuilt view with `first_run: false`. A refused input
//!   changes nothing: no setting is written and the first-run flag stays
//!   untouched.
//!
//! No adapter type appears here: the probe and the settings are ports. The
//! shell maps [`SetupView`] onto RC-13's `SetupDto` with
//! `sb_ipc::setup_view_dto`, so the use case owns no wire type (ADR-0006).

use sb_domain::{MaxHr, MaxHrSource, validate_ftp};
use sb_ports::{
    AthleteSettings, HostCapabilitiesPort, SettingsPort, SetupPermission, SetupPermissionRow,
};

use crate::error::AppError;
use crate::settings::Settings;

/// One permission row of the setup screen (BE-79, PLT-21, §8.11): the row
/// word, the state word the platform reports and the core's purpose line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupPermissionRowView {
    pub row: &'static str,
    pub state: &'static str,
    pub purpose: &'static str,
}

/// The athlete block of the setup screen (`YOUR NUMBERS`, DSN-08): FTP with
/// its default flag and max HR with its source word — the same values the
/// settings block carries (WK-16, ANA-12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupAthleteView {
    pub ftp_w: u16,
    pub ftp_is_default: bool,
    pub max_hr_bpm: Option<u8>,
    pub max_hr_source: Option<&'static str>,
}

/// What the setup screen renders (BE-79, PLT-21): the first-run flag, the
/// permission rows this platform raises and the athlete block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupView {
    pub first_run: bool,
    pub permission_rows: Vec<SetupPermissionRowView>,
    pub athlete: SetupAthleteView,
}

/// The athlete block from one stored settings record: `ftp_is_default` stays
/// `true` until an FTP is confirmed (WKT-16) and max HR carries its source
/// word only when a value is stored (ANA-12 — no default).
pub fn setup_athlete_view(settings: &AthleteSettings) -> SetupAthleteView {
    SetupAthleteView {
        ftp_w: settings.ftp_w.value(),
        ftp_is_default: settings.ftp_is_default,
        max_hr_bpm: settings.max_hr.map(MaxHr::bpm),
        max_hr_source: settings.max_hr.map(|max_hr| max_hr.source().word()),
    }
}

/// Map the rows the probe reports onto the setup view rows: the core's
/// purpose line comes from [`SetupPermissionRow::purpose`], the state word
/// from [`sb_ports::SetupPermissionState::word`] — no word is invented for a
/// permission the platform cannot raise (Q47 = a).
pub fn setup_permission_rows(rows: &[SetupPermission]) -> Vec<SetupPermissionRowView> {
    rows.iter()
        .map(|reported| SetupPermissionRowView {
            row: reported.row.word(),
            state: reported.state.word(),
            purpose: reported.row.purpose(),
        })
        .collect()
}

/// Build the setup view from the first-run flag, the reported rows and the
/// stored settings record.
fn build_setup_view(
    first_run: bool,
    rows: &[SetupPermission],
    stored: &AthleteSettings,
) -> SetupView {
    SetupView {
        first_run,
        permission_rows: setup_permission_rows(rows),
        athlete: setup_athlete_view(stored),
    }
}

/// `setup_state {}` (BE-79, RC-13, PLT-21): the first-run flag, the
/// permission rows the probe reports now (read per call — a double that
/// answers two different lists answers each unchanged) and the athlete block
/// from the stored settings with its defaults visible.
pub fn setup_state(
    probe: &dyn HostCapabilitiesPort,
    settings: &dyn SettingsPort,
) -> Result<SetupView, AppError> {
    let stored = settings.load()?;
    let first_run = !settings.first_run_done()?;
    Ok(build_setup_view(
        first_run,
        &probe.permission_rows(),
        &stored,
    ))
}

/// `ask_permission { row }` (BE-79, RC-13, PLT-21): delegate the one
/// permission request to the platform probe and answer the rebuilt setup
/// view. The row the probe was asked for carries the state the platform
/// reports back; a platform with no dialog answers its reported state and
/// its rows do not change (Q47 = a).
pub fn ask_permission(
    probe: &mut dyn HostCapabilitiesPort,
    settings: &dyn SettingsPort,
    row: SetupPermissionRow,
) -> Result<SetupView, AppError> {
    let state = probe.ask_permission(row);
    let stored = settings.load()?;
    let first_run = !settings.first_run_done()?;
    let rows: Vec<SetupPermission> = probe
        .permission_rows()
        .into_iter()
        .map(|reported| {
            if reported.row == row {
                SetupPermission::new(row, state)
            } else {
                reported
            }
        })
        .collect();
    Ok(build_setup_view(first_run, &rows, &stored))
}

/// `open_permission_settings { row }` (BE-94, UI-51, PLT-21, §8.11): open the
/// platform's OS settings screen for one permission row — "a denied row …
/// offers the route into system settings and a retry" — and answer the
/// rebuilt setup view, re-read after the route was opened. A platform with no
/// such route (the Linux laptop, Q47 = a) refuses with the port's
/// `Unavailable` before the view is read: the refusal is non-retryable.
pub fn open_permission_settings(
    probe: &mut dyn HostCapabilitiesPort,
    settings: &dyn SettingsPort,
    row: SetupPermissionRow,
) -> Result<SetupView, AppError> {
    probe.open_settings(row)?;
    setup_state(probe, settings)
}

/// `complete_setup { ftpW, maxHrBpm, maxHrSource }` (BE-79, RC-13, PLT-21):
/// validate the athlete values through the existing settings rules, write
/// them through the [`SettingsPort`] (the WK-16 FTP path and the ANA-12 max-HR
/// path), mark the first run done and answer the rebuilt setup view with
/// `first_run: false`.
///
/// A refused FTP (`150–400 W`), a max HR outside `1…=255` bpm or a malformed
/// max-HR pair is refused before any write: nothing is stored and the
/// first-run flag stays as it was.
pub fn complete_setup(
    probe: &dyn HostCapabilitiesPort,
    settings: &mut dyn SettingsPort,
    ftp_w: u16,
    max_hr_bpm: Option<u8>,
    max_hr_source: Option<&str>,
) -> Result<SetupView, AppError> {
    let ftp = validate_ftp(ftp_w)?;
    let max_hr = setup_max_hr(max_hr_bpm, max_hr_source)?;
    {
        let mut usecase = Settings::new(&mut *settings);
        usecase.set_ftp(ftp)?;
        if let Some(max_hr) = max_hr {
            usecase.set_max_hr(max_hr)?;
        }
    }
    settings.mark_first_run_done()?;
    setup_state(probe, settings)
}

/// Validate the optional max-HR pair of `complete_setup` through ANA-12's
/// rule: both absent (leave the stored max HR untouched), or a `1…=255` bpm
/// value with its source word `measured` or `estimated`. Half a pair or an
/// unknown source word is refused, never guessed.
fn setup_max_hr(bpm: Option<u8>, source: Option<&str>) -> Result<Option<MaxHr>, AppError> {
    match (bpm, source) {
        (None, None) => Ok(None),
        (None, Some(_)) => Err(AppError::SetupRefused {
            reason: "maxHrSource needs maxHrBpm",
        }),
        (Some(_), None) => Err(AppError::SetupRefused {
            reason: "maxHrBpm needs maxHrSource (\"measured\" or \"estimated\")",
        }),
        (Some(bpm), Some(word)) => {
            let source = MaxHrSource::parse(word).ok_or(AppError::SetupRefused {
                reason: "maxHrSource must be \"measured\" or \"estimated\"",
            })?;
            Ok(Some(MaxHr::new(u16::from(bpm), source)?))
        }
    }
}
