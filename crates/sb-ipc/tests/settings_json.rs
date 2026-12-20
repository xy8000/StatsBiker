//! The `save_settings` request contract (UI-19, PLT-15, WKT-16): the partial
//! camelCase patch the laptop L02 check sends and the one optional field the
//! generated `SaveSettingsDto` type names. The start scale is not a setting
//! (operator rule 2026-12-20: every new ride starts at 100 % of the base FTP),
//! so a legacy `startScalePercent` field is ignored, never stored.

use sb_ipc::SaveSettingsDto;

#[test]
fn a_patch_serialises_to_the_camel_case_command_args() {
    let patch = SaveSettingsDto { ftp_w: Some(250) };
    assert_eq!(
        serde_json::to_value(&patch).unwrap(),
        serde_json::json!({ "ftpW": 250 })
    );
}

#[test]
fn a_partial_patch_deserialises_with_the_missing_field_absent() {
    let ftp_only: SaveSettingsDto =
        serde_json::from_str(r#"{ "ftpW": 260 }"#).expect("the UI sends only the changed field");
    assert_eq!(ftp_only.ftp_w, Some(260));

    let empty: SaveSettingsDto = serde_json::from_str("{}").expect("the field is optional");
    assert_eq!(empty, SaveSettingsDto { ftp_w: None });

    // An old client's start-scale field parses and is ignored: the stored
    // start offset is never written by a settings patch any more.
    let legacy: SaveSettingsDto =
        serde_json::from_str(r#"{ "ftpW": 250, "startScalePercent": 105 }"#)
            .expect("a legacy patch still parses");
    assert_eq!(legacy, SaveSettingsDto { ftp_w: Some(250) });
}
