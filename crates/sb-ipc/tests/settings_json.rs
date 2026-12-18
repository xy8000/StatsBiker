//! The `save_settings` request contract (UI-19, PLT-15, WKT-16, WKT-19): the
//! partial camelCase patch the laptop L02 steppers send and the optional
//! fields the generated `SaveSettingsDto` type names.

use sb_ipc::SaveSettingsDto;

#[test]
fn a_full_patch_serialises_to_the_camel_case_command_args() {
    let patch = SaveSettingsDto {
        ftp_w: Some(250),
        start_scale_percent: Some(105),
    };
    assert_eq!(
        serde_json::to_value(&patch).unwrap(),
        serde_json::json!({ "ftpW": 250, "startScalePercent": 105 })
    );
}

#[test]
fn a_partial_patch_deserialises_with_the_missing_field_absent() {
    let ftp_only: SaveSettingsDto =
        serde_json::from_str(r#"{ "ftpW": 260 }"#).expect("the UI sends only the changed field");
    assert_eq!(ftp_only.ftp_w, Some(260));
    assert_eq!(ftp_only.start_scale_percent, None);

    let scale_only: SaveSettingsDto = serde_json::from_str(r#"{ "startScalePercent": 110 }"#)
        .expect("the stepper sends only its own value");
    assert_eq!(scale_only.ftp_w, None);
    assert_eq!(scale_only.start_scale_percent, Some(110));

    let empty: SaveSettingsDto = serde_json::from_str("{}").expect("both fields are optional");
    assert_eq!(
        empty,
        SaveSettingsDto {
            ftp_w: None,
            start_scale_percent: None,
        }
    );
}
