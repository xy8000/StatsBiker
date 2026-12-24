//! PLT-09 — the schema status and rollback contract: golden JSON for
//! `SchemaStatusDto` (with and without a pre-migration backup) and
//! `SchemaRollbackDto`, the mapping from the core's view, and the negative
//! contract (no key, credential, secret, path or file-content field). No
//! `std::fs` here (arch rule R5 scans test code too): the golden files are
//! read with `include_str!`.

use sb_app::{
    NO_PRE_MIGRATION_BACKUP_REASON, SchemaBackupView, SchemaMigrationView, SchemaStatusView,
};
use sb_ipc::{
    SchemaBackupDto, SchemaMigrationDto, SchemaRollbackDto, SchemaStatusDto, schema_rollback_dto,
    schema_status_dto,
};

const STATUS_GOLDEN: &str = include_str!("golden/schema_status_dto.json");
const STATUS_NO_BACKUP_GOLDEN: &str = include_str!("golden/schema_status_no_backup_dto.json");
const ROLLBACK_GOLDEN: &str = include_str!("golden/schema_rollback_dto.json");

fn assert_golden(actual: serde_json::Value, golden_str: &str) {
    let golden: serde_json::Value = serde_json::from_str(golden_str).expect("golden is valid JSON");
    assert_eq!(actual, golden);
}

fn sorted_keys(value: &serde_json::Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(|key| key.as_str())
        .collect();
    keys.sort_unstable();
    keys
}

/// The store upgraded from v27 to v28 with a backup of the v27 store holding
/// 47 rides — the DSN-08 `Roll back to version 2 — restores the v2 store · 47
/// rides` shape.
fn upgraded_view() -> SchemaStatusView {
    SchemaStatusView {
        version: 28,
        last_migration: Some(SchemaMigrationView {
            from_version: 27,
            to_version: 28,
            migrated_at_epoch_ms: 1_797_444_000_000,
        }),
        backup: Some(SchemaBackupView {
            version: 27,
            rides: 47,
        }),
        rollback_available: true,
        rollback_unavailable_reason: None,
    }
}

/// A fresh store at v28: one run from 0, no backup, the rollback disabled
/// with its reason.
fn fresh_view() -> SchemaStatusView {
    SchemaStatusView {
        version: 28,
        last_migration: Some(SchemaMigrationView {
            from_version: 0,
            to_version: 28,
            migrated_at_epoch_ms: 1_797_444_000_000,
        }),
        backup: None,
        rollback_available: false,
        rollback_unavailable_reason: Some(NO_PRE_MIGRATION_BACKUP_REASON),
    }
}

#[test]
fn the_status_with_a_backup_names_the_version_the_last_run_and_the_backup_rides() {
    let json = serde_json::to_value(schema_status_dto(&upgraded_view())).unwrap();
    assert_golden(json.clone(), STATUS_GOLDEN);
    assert_eq!(
        sorted_keys(&json),
        [
            "backup",
            "lastMigration",
            "rollbackAvailable",
            "rollbackUnavailableReason",
            "version"
        ]
    );
    assert_eq!(json["version"], 28);
    assert_eq!(json["lastMigration"]["fromVersion"], 27);
    assert_eq!(json["lastMigration"]["toVersion"], 28);
    assert_eq!(
        json["lastMigration"]["migratedAtEpochMs"],
        1_797_444_000_000_i64
    );
    assert_eq!(json["backup"]["version"], 27);
    assert_eq!(json["backup"]["rides"], 47);
    assert_eq!(json["rollbackAvailable"], true);
    assert_eq!(json["rollbackUnavailableReason"], serde_json::Value::Null);
}

#[test]
fn the_status_without_a_backup_disables_the_rollback_and_names_the_reason() {
    let json = serde_json::to_value(schema_status_dto(&fresh_view())).unwrap();
    assert_golden(json.clone(), STATUS_NO_BACKUP_GOLDEN);
    assert_eq!(json["backup"], serde_json::Value::Null);
    assert_eq!(json["rollbackAvailable"], false);
    assert_eq!(
        json["rollbackUnavailableReason"],
        "no pre-migration backup exists for this store"
    );
}

#[test]
fn a_store_with_no_journal_row_serialises_a_null_last_migration() {
    let view = SchemaStatusView {
        version: 28,
        last_migration: None,
        backup: None,
        rollback_available: false,
        rollback_unavailable_reason: Some(NO_PRE_MIGRATION_BACKUP_REASON),
    };
    let json = serde_json::to_value(schema_status_dto(&view)).unwrap();
    assert_eq!(json["lastMigration"], serde_json::Value::Null);
    assert_eq!(json["version"], 28);
}

#[test]
fn the_rollback_answer_names_the_restored_version() {
    let json = serde_json::to_value(schema_rollback_dto(27)).unwrap();
    assert_golden(json.clone(), ROLLBACK_GOLDEN);
    assert_eq!(sorted_keys(&json), ["version"]);
    assert_eq!(json["version"], 27);
}

#[test]
fn the_schema_contract_is_constructible_by_hand() {
    let status = SchemaStatusDto {
        version: 28,
        last_migration: Some(SchemaMigrationDto {
            from_version: 27,
            to_version: 28,
            migrated_at_epoch_ms: 1_797_444_000_000,
        }),
        backup: Some(SchemaBackupDto {
            version: 27,
            rides: 47,
        }),
        rollback_available: true,
        rollback_unavailable_reason: None,
    };
    let rollback = SchemaRollbackDto { version: 27 };
    assert!(
        serde_json::to_string(&status)
            .unwrap()
            .contains("rollbackAvailable")
    );
    assert!(
        serde_json::to_string(&rollback)
            .unwrap()
            .contains("version")
    );
}

fn keys(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, nested) in map {
                out.push(key.to_ascii_lowercase());
                keys(nested, out);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                keys(item, out);
            }
        }
        _ => {}
    }
}

#[test]
fn the_schema_contract_carries_no_key_secret_or_path_field() {
    let forbids = ["key", "credential", "secret", "path", "file"];
    for golden in [STATUS_GOLDEN, STATUS_NO_BACKUP_GOLDEN, ROLLBACK_GOLDEN] {
        let value: serde_json::Value = serde_json::from_str(golden).expect("golden is valid JSON");
        let mut names = Vec::new();
        keys(&value, &mut names);
        for name in names {
            for forbidden in forbids {
                assert!(
                    !name.contains(forbidden),
                    "the PLT-09 contract must not carry a `{name}` field"
                );
            }
        }
    }
}
