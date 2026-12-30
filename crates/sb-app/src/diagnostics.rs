//! The diagnostics read and the capability matrix (BE-78, PLT-10, PLT-12,
//! DSN-09, Q52 = a).
//!
//! PLT-10 asks for local diagnostics — version, storage health and structured
//! logs — readable and exportable from the app; PLT-12 asks the client to
//! state what this device can do instead of failing at the first device call.
//! One read answers both: [`diagnostics`] fills the RC-12 `DiagnosticsDto`
//! through its view here (the shell maps the view with
//! `sb_ipc::diagnostics_dto`), and [`report_entries`] turns the same view into
//! the one fact list `export_diagnostics` renders as JSON or plain text
//! (DEV-10's parity rule holds by construction — both formats render the same
//! entries).
//!
//! * **Build version.** The caller passes it (`env!("CARGO_PKG_VERSION")` at
//!   the shell edge, BE-78): the use case reads no environment.
//! * **Schema version.** Read through [`SchemaPort`] (BE-69) — the `user_version`
//!   the open store runs at.
//! * **Storage facts.** The edge reads the filesystem and the store: the
//!   database file's size, the free space on its volume, the ride count and
//!   the template count arrive as [`StorageHealth`]. The use case formats
//!   nothing (D-V4-16: dates, sizes and counts are formatted by the screen).
//! * **Capability rows.** The five rows of PLT-12 in the fixed order `ble`,
//!   `ant`, `backgroundRecording`, `notifications`, `localNetwork` and no
//!   more — no replication row in v0.4 (Q52 = a); the cluster's local-network
//!   permission is the `localNetwork` row (issue #494). The probe is read per
//!   call ([`HostCapabilitiesPort`]): a probe whose answer flips is answered
//!   flipped on the next read. The state-word mapping is [`capability_rows`]:
//!   the two hardware rows read `available` / `notOnThisDevice`;
//!   `backgroundRecording` reads `allowed` when it can run and
//!   `notOnThisDevice` otherwise (the Linux laptop has no background
//!   recording until PLT-22); `notifications` reads `allowed` / `notAsked`
//!   (the laptop raises no runtime notification permission — Q47 = a);
//!   `localNetwork` reads the probe's OS state word — `allowed` / `denied` /
//!   `notAsked`, and `allowed` where the platform has no such permission to
//!   ask for (the laptop's mDNS, Android below API 37).
//! * **Connection-log entry.** The caller passes the existing BE-51 preview
//!   (format, ride id, entry count, suggested file name — never a raw payload
//!   or an entry line, DSN-09 decision 3).
//! * **Cluster log.** The caller passes the cluster service's in-memory event
//!   log, newest first (issue 639, PLT-20, CLU-01): the named events with
//!   their timestamps the Diagnostics cluster-log row and its read-only view
//!   print. Local only, nothing uploaded; the shell edge maps it onto
//!   `DiagnosticsDto.clusterLog` (at most `CLUSTER_LOG_VIEW_LIMIT` entries
//!   plus the ring total).
//! * **Sync summary.** The existing RC-11 [`sync_status`](crate::sync_status)
//!   while a destination is configured (its aggregate state is not
//!   `notConfigured`), `None` otherwise. The credential record is
//!   `saved`/`lastFour`/`state` only — never a key (D-V4-12).
//!
//! No adapter type appears here: the probe, the schema, the switch rows, the
//! queue, the credential record, the keystore and the ride log are ports. The
//! plan named the signature `diagnostics(probe, clock, store_health, schema,
//! log_preview)`; no part of the answer is computed from "now" (every instant
//! it carries is a stored fact), so the use case takes no `ClockPort` — the
//! dead parameter `schema_status` already dropped for the same reason
//! (BE-70).

use sb_ports::{
    DiagnosticsReportEntry, ErrorReportPort, HostCapabilities, HostCapabilitiesPort, RideLogPort,
    SchemaPort, SecretPort, SyncCredentialsPort, SyncQueuePort, SyncSwitchKind, SyncSwitchesPort,
    diagnostics_report_entry,
};

use crate::connection_log_export::ConnectionLogPreview;
use crate::error::AppError;
use crate::error_reports::{ErrorReport, error_reports};
use crate::sync_status::{SyncStatusView, sync_status};

/// The destination-level state word of a destination nobody configured
/// (D-V4-9): the diagnostics read answers `syncSummary: null` for it.
pub const NOT_CONFIGURED_STATE: &str = "notConfigured";

/// The capability row words of PLT-12, in the fixed order (Q52 = a: no
/// replication row in v0.4; `localNetwork` is the cluster's local-network
/// permission, issue #494).
pub const CAPABILITY_ROW_BLE: &str = "ble";
pub const CAPABILITY_ROW_ANT: &str = "ant";
pub const CAPABILITY_ROW_BACKGROUND_RECORDING: &str = "backgroundRecording";
pub const CAPABILITY_ROW_NOTIFICATIONS: &str = "notifications";
pub const CAPABILITY_ROW_LOCAL_NETWORK: &str = "localNetwork";

/// Storage health of the local store as the shell edge read it (BE-78,
/// PLT-10, DSN-09): the database file's size in bytes, the free space on its
/// volume in bytes, and the counts of stored rides and workout templates.
/// The edge reads the filesystem and the store; the use case formats nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StorageHealth {
    /// The database file's size in bytes.
    pub database_bytes: u64,
    /// Free space on the volume holding the store, in bytes.
    pub free_bytes: u64,
    /// How many rides the store holds.
    pub ride_count: u32,
    /// How many workout templates the library holds.
    pub template_count: u32,
}

/// One row of the capability matrix (BE-78, PLT-12): the row word and the
/// state word this device reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapabilityRow {
    /// `ble`, `ant`, `backgroundRecording`, `notifications` or
    /// `localNetwork`.
    pub row: &'static str,
    /// `available`, `notOnThisDevice`, `allowed`, `denied` or `notAsked`.
    pub state: &'static str,
}

/// The ports the sync summary of the diagnostics read is built from (BE-78):
/// the same five ports [`sync_status`](crate::sync_status) takes — switches,
/// queue and audit log, credential record, keystore and ride log.
pub struct DiagnosticsSyncPorts<'a> {
    pub switches: &'a dyn SyncSwitchesPort,
    pub queue: &'a dyn SyncQueuePort,
    pub records: &'a dyn SyncCredentialsPort,
    pub secrets: &'a dyn SecretPort,
    pub log: &'a dyn RideLogPort,
    /// The replication store that holds the link records (CLU-20, CLU-21).
    pub links: &'a dyn sb_ports::ClusterReplicationStorePort,
    /// The trust list that names this device and its paired peers.
    pub trust: &'a dyn sb_ports::ClusterTrustStorePort,
}

/// What the diagnostics read answers (BE-78, PLT-10, PLT-12, RC-12): the
/// build version, the schema version, the storage facts, the capability
/// matrix, the connection-log entry, the error reports the error-report directory
/// holds (newest first, capped — DSN-09's error-report surface) and the sync summary
/// when a destination is configured. `sb_ipc::diagnostics_dto` maps this view
/// onto the RC-12 `DiagnosticsDto`; the error reports live beside it in the
/// `error_reports` answer and in the report export's `crash` entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticsView {
    pub version: String,
    pub schema_version: u32,
    pub storage: StorageHealth,
    pub capabilities: Vec<CapabilityRow>,
    pub connection_log: ConnectionLogPreview,
    pub errors: Vec<ErrorReport>,
    pub sync_summary: Option<SyncStatusView>,
    /// Adverts the LAN-cluster discovery adapter dropped, with the reason
    /// (CLU-01, issue 514): the report export carries one `cluster_advert`
    /// entry each — a dropped advert is never silent.
    pub cluster_ignored: Vec<sb_ports::IgnoredAdvert>,
    /// The cluster service's event log, newest first (issue 639, PLT-20,
    /// CLU-01): the named events with timestamps, local only.
    pub cluster_log: Vec<sb_ports::ClusterLogEntry>,
}

/// The probe → state-word mapping of the capability matrix (BE-78, PLT-12):
/// the five rows in the fixed order `ble`, `ant`, `backgroundRecording`,
/// `notifications`, `localNetwork`.
///
/// * the hardware rows (`ble`, `ant`): `available` / `notOnThisDevice`;
/// * `backgroundRecording`: `allowed` when background recording can run and
///   `notOnThisDevice` otherwise (the Linux laptop has none until PLT-22);
/// * `notifications`: `allowed` when allowed, `notAsked` otherwise (the
///   laptop raises no runtime notification permission, Q47 = a);
/// * `localNetwork` (issue #494): the probe's OS state word — `allowed`,
///   `denied` or `notAsked`; `allowed` where the platform has no local-network
///   permission to ask for (the laptop's mDNS, Android below API 37).
pub fn capability_rows(capabilities: HostCapabilities) -> Vec<CapabilityRow> {
    vec![
        CapabilityRow {
            row: CAPABILITY_ROW_BLE,
            state: hardware_state(capabilities.ble),
        },
        CapabilityRow {
            row: CAPABILITY_ROW_ANT,
            state: hardware_state(capabilities.ant),
        },
        CapabilityRow {
            row: CAPABILITY_ROW_BACKGROUND_RECORDING,
            state: background_recording_state(capabilities.background_recording),
        },
        CapabilityRow {
            row: CAPABILITY_ROW_NOTIFICATIONS,
            state: permission_state(capabilities.notifications),
        },
        CapabilityRow {
            row: CAPABILITY_ROW_LOCAL_NETWORK,
            state: capabilities.local_network.word(),
        },
    ]
}

fn hardware_state(available: bool) -> &'static str {
    if available {
        "available"
    } else {
        "notOnThisDevice"
    }
}

fn background_recording_state(allowed: bool) -> &'static str {
    if allowed {
        "allowed"
    } else {
        "notOnThisDevice"
    }
}

fn permission_state(allowed: bool) -> &'static str {
    if allowed { "allowed" } else { "notAsked" }
}

/// Read the local diagnostics (BE-78, PLT-10, PLT-12, DSN-09).
///
/// `version` is the shell edge's build version string (`env!(
/// "CARGO_PKG_VERSION")`); `storage` the edge-read storage facts; `schema` the
/// store's schema port (BE-69); `log_preview` the existing BE-51 preview;
/// `sync` the ports of the destination's sync summary, which is `Some` exactly
/// while a destination is configured (the aggregate state is not
/// `notConfigured`); `errors` the error-report port the newest-first,
/// capped report list is read from (DSN-09). The probe is read here, per call
/// — nothing is cached.
#[allow(clippy::too_many_arguments)]
pub fn diagnostics(
    probe: &dyn HostCapabilitiesPort,
    version: &str,
    storage: &StorageHealth,
    schema: &dyn SchemaPort,
    log_preview: &ConnectionLogPreview,
    sync: DiagnosticsSyncPorts<'_>,
    errors: &dyn ErrorReportPort,
    ignored_adverts: &[sb_ports::IgnoredAdvert],
    cluster_log: &[sb_ports::ClusterLogEntry],
) -> Result<DiagnosticsView, AppError> {
    let capabilities = capability_rows(probe.host_capabilities());
    let schema_version = schema.schema_status()?.version;
    let status = sync_status(crate::SyncStatusPorts {
        switches: sync.switches,
        queue: sync.queue,
        records: sync.records,
        secrets: sync.secrets,
        log: sync.log,
        links: sync.links,
        trust: sync.trust,
    })?;
    let sync_summary = if status.state == NOT_CONFIGURED_STATE {
        None
    } else {
        Some(status)
    };
    let reports = error_reports(errors)?;
    Ok(DiagnosticsView {
        version: version.to_owned(),
        schema_version,
        storage: *storage,
        capabilities,
        connection_log: log_preview.clone(),
        errors: reports,
        sync_summary,
        cluster_ignored: ignored_adverts.to_vec(),
        cluster_log: cluster_log.to_vec(),
    })
}

/// Turn the diagnostics view into the one fact list `export_diagnostics`
/// renders (BE-78, PLT-10, DEV-10): the build, the schema, the storage, one
/// `capability` entry per row (five), the connection-log entry and — while a
/// destination is configured — the `sync` entry, its four `sync_switch`
/// entries and one `sync_queue` entry per queued ride.
///
/// Both export formats render this one list, so neither can omit an entry the
/// other contains (DEV-10's parity rule). Every value is the canonical string;
/// an absent value is the empty string. Nothing here carries a credential
/// value: the sync summary carries `lastFour` and `state` only (D-V4-12).
pub fn report_entries(view: &DiagnosticsView) -> Vec<DiagnosticsReportEntry> {
    let mut entries = vec![
        diagnostics_report_entry("build", vec![("version", view.version.clone())]),
        diagnostics_report_entry("schema", vec![("version", view.schema_version.to_string())]),
        diagnostics_report_entry(
            "storage",
            vec![
                ("database_bytes", view.storage.database_bytes.to_string()),
                ("free_bytes", view.storage.free_bytes.to_string()),
                ("ride_count", view.storage.ride_count.to_string()),
                ("template_count", view.storage.template_count.to_string()),
            ],
        ),
    ];
    for row in &view.capabilities {
        entries.push(diagnostics_report_entry(
            "capability",
            vec![("row", row.row.to_owned()), ("state", row.state.to_owned())],
        ));
    }
    entries.push(diagnostics_report_entry(
        "connection_log",
        vec![
            ("format", view.connection_log.format.word().to_owned()),
            (
                "ride_id",
                view.connection_log.ride_id.clone().unwrap_or_default(),
            ),
            ("entry_count", view.connection_log.entry_count.to_string()),
            (
                "suggested_file_name",
                view.connection_log
                    .suggested_file_name
                    .clone()
                    .unwrap_or_default(),
            ),
        ],
    ));
    for report in &view.errors {
        entries.push(diagnostics_report_entry(
            "errors",
            vec![
                ("file_name", report.file_name.clone()),
                ("kind", report.kind.to_owned()),
                (
                    "timestamp_ms",
                    report
                        .timestamp_ms
                        .map(|value| value.to_string())
                        .unwrap_or_default(),
                ),
                ("text", report.text.clone()),
            ],
        ));
    }
    // A dropped LAN-cluster advert is never silent: one `cluster_advert`
    // entry per advert with the reason word (CLU-01, issue 514).
    for ignored in &view.cluster_ignored {
        entries.push(diagnostics_report_entry(
            "cluster_advert",
            vec![
                ("fullname", ignored.fullname.clone()),
                ("reason", ignored.reason.word().to_owned()),
                ("seen_at_ms", ignored.seen_at_ms.to_string()),
            ],
        ));
    }
    if let Some(sync) = &view.sync_summary {
        entries.push(diagnostics_report_entry(
            "sync",
            vec![
                ("destination", sync.destination.to_owned()),
                ("state", sync.state.to_owned()),
                (
                    "last_synced_at_epoch_ms",
                    optional_instant(sync.last_synced_at_epoch_ms),
                ),
                ("queued_count", sync.queued_count.to_string()),
                ("conflict_count", sync.conflict_count.to_string()),
                (
                    "next_attempt_at_epoch_ms",
                    optional_instant(sync.next_attempt_at_epoch_ms),
                ),
                ("credential_saved", bool_word(sync.credential.saved())),
                (
                    "credential_last_four",
                    sync.credential.last_four.clone().unwrap_or_default(),
                ),
                ("credential_state", sync.credential.state.word().to_owned()),
            ],
        ));
        for kind in [
            SyncSwitchKind::Metadata,
            SyncSwitchKind::PlannedWorkouts,
            SyncSwitchKind::TemplateLibrary,
            SyncSwitchKind::RideUpload,
        ] {
            entries.push(diagnostics_report_entry(
                "sync_switch",
                vec![
                    ("kind", kind.word().to_owned()),
                    ("enabled", bool_word(sync.switches.is_on(kind))),
                ],
            ));
        }
        for row in &sync.queue {
            entries.push(diagnostics_report_entry(
                "sync_queue",
                vec![
                    ("ride_id", row.ride_id.clone()),
                    ("started_at_epoch_ms", row.started_at_epoch_ms.to_string()),
                    ("workout_name", row.workout_name.clone().unwrap_or_default()),
                    ("destination", row.destination.to_owned()),
                    ("state", row.state.to_owned()),
                    ("attempts", row.attempts.to_string()),
                    (
                        "next_attempt_at_epoch_ms",
                        optional_instant(row.next_attempt_at_epoch_ms),
                    ),
                    (
                        "http_status",
                        row.http_status
                            .map(|status| status.to_string())
                            .unwrap_or_default(),
                    ),
                    ("error_text", row.error_text.clone().unwrap_or_default()),
                ],
            ));
        }
    }
    entries
}

fn optional_instant(instant: Option<i64>) -> String {
    instant.map(|value| value.to_string()).unwrap_or_default()
}

fn bool_word(value: bool) -> String {
    if value { "true" } else { "false" }.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection_log_export::{
        ConnectionLogExportFormat, connection_log_preview, no_connection_log_preview,
    };
    use crate::sync_credential::set_credential;
    use sb_domain::{CalendarDate, ExportStamp};
    use sb_ports::{
        LocalNetworkAccess, PortError, SchemaStatus, Secret, SyncCredentialState, SyncSwitches,
    };
    use sb_testkit::{
        FakeProbe, InMemoryClusterReplication, InMemoryClusterTrust, InMemoryErrorReports,
        InMemoryLog, InMemorySecrets, InMemorySyncCredentials, InMemorySyncSwitches,
    };

    struct FixedSchema {
        version: u32,
    }

    impl SchemaPort for FixedSchema {
        fn schema_status(&self) -> Result<SchemaStatus, PortError> {
            Ok(SchemaStatus {
                version: self.version,
                history: Vec::new(),
                backup: None,
            })
        }

        fn rollback_pre_migration(&mut self) -> Result<(), PortError> {
            Ok(())
        }
    }

    struct RefusingSchema;

    impl SchemaPort for RefusingSchema {
        fn schema_status(&self) -> Result<SchemaStatus, PortError> {
            Err(PortError::Store("the schema journal is corrupt".to_owned()))
        }

        fn rollback_pre_migration(&mut self) -> Result<(), PortError> {
            Err(PortError::Store("the schema journal is corrupt".to_owned()))
        }
    }

    fn storage() -> StorageHealth {
        StorageHealth {
            database_bytes: 432_128_000,
            free_bytes: 1_600_000_000,
            ride_count: 47,
            template_count: 5,
        }
    }

    fn stamp() -> ExportStamp {
        ExportStamp::new(CalendarDate::new(2026, 12, 16).unwrap(), 18, 0).unwrap()
    }

    fn probe() -> FakeProbe {
        FakeProbe::new(HostCapabilities {
            ble: true,
            ant: false,
            background_recording: false,
            notifications: true,
            local_network: LocalNetworkAccess::Allowed,
        })
    }

    fn preview() -> ConnectionLogPreview {
        let stored = crate::connection_log_export::StoredConnectionLog {
            ride: sb_domain::RideId::new("ride-1792596000000").unwrap(),
            started_at_epoch_ms: 1_792_596_000_000,
            entries: Vec::new(),
        };
        connection_log_preview(&stored, ConnectionLogExportFormat::Json, stamp())
    }

    /// The five rows of PLT-12 read from the probe, in the fixed order, with
    /// the state words the platform answers (BE-78, PLT-12, issue #494).
    #[test]
    fn the_capability_matrix_is_the_five_rows_and_follows_the_probe_per_call() {
        let probe = probe();
        let log = InMemoryLog::default();
        let switches = InMemorySyncSwitches::new();
        let records = InMemorySyncCredentials::new();
        let secrets = InMemorySecrets::new();
        let schema = FixedSchema { version: 28 };
        let view = diagnostics(
            &probe,
            "0.1.17",
            &storage(),
            &schema,
            &preview(),
            DiagnosticsSyncPorts {
                switches: &switches,
                queue: &log.sync,
                records: &records,
                secrets: &secrets,
                log: &log,
                links: &InMemoryClusterReplication::new(),
                trust: &InMemoryClusterTrust::new(),
            },
            &InMemoryErrorReports::default(),
            &[],
            &[],
        )
        .expect("the diagnostics read answers");
        assert_eq!(
            view.capabilities,
            vec![
                CapabilityRow {
                    row: "ble",
                    state: "available"
                },
                CapabilityRow {
                    row: "ant",
                    state: "notOnThisDevice"
                },
                CapabilityRow {
                    row: "backgroundRecording",
                    state: "notOnThisDevice"
                },
                CapabilityRow {
                    row: "notifications",
                    state: "allowed"
                },
                CapabilityRow {
                    row: "localNetwork",
                    state: "allowed"
                },
            ]
        );

        // Flipping the probe changes the next read: nothing is cached.
        probe.set_answer(HostCapabilities {
            ble: false,
            ant: true,
            background_recording: true,
            notifications: false,
            local_network: LocalNetworkAccess::Denied,
        });
        let flipped = diagnostics(
            &probe,
            "0.1.17",
            &storage(),
            &schema,
            &preview(),
            DiagnosticsSyncPorts {
                switches: &switches,
                queue: &log.sync,
                records: &records,
                secrets: &secrets,
                log: &log,
                links: &InMemoryClusterReplication::new(),
                trust: &InMemoryClusterTrust::new(),
            },
            &InMemoryErrorReports::default(),
            &[],
            &[],
        )
        .expect("the diagnostics read answers");
        assert_eq!(
            flipped.capabilities,
            vec![
                CapabilityRow {
                    row: "ble",
                    state: "notOnThisDevice"
                },
                CapabilityRow {
                    row: "ant",
                    state: "available"
                },
                CapabilityRow {
                    row: "backgroundRecording",
                    state: "allowed"
                },
                CapabilityRow {
                    row: "notifications",
                    state: "notAsked"
                },
                CapabilityRow {
                    row: "localNetwork",
                    state: "denied"
                },
            ]
        );
    }

    /// The read answers the version it was given, the schema version of the
    /// port, the edge-read storage facts and the preview; with no destination
    /// configured the sync summary is `None` (BE-78, RC-12).
    #[test]
    fn the_diagnostics_read_answers_version_schema_storage_and_no_sync_summary() {
        let log = InMemoryLog::default();
        let switches = InMemorySyncSwitches::new();
        let records = InMemorySyncCredentials::new();
        let secrets = InMemorySecrets::new();
        let schema = FixedSchema { version: 28 };
        let view = diagnostics(
            &probe(),
            "0.1.17",
            &storage(),
            &schema,
            &preview(),
            DiagnosticsSyncPorts {
                switches: &switches,
                queue: &log.sync,
                records: &records,
                secrets: &secrets,
                log: &log,
                links: &InMemoryClusterReplication::new(),
                trust: &InMemoryClusterTrust::new(),
            },
            &InMemoryErrorReports::default(),
            &[],
            &[],
        )
        .expect("the diagnostics read answers");
        assert_eq!(view.version, "0.1.17");
        assert_eq!(view.schema_version, 28);
        assert_eq!(view.storage, storage());
        assert_eq!(view.sync_summary, None);
        assert_eq!(
            view.connection_log.ride_id.as_deref(),
            Some("ride-1792596000000")
        );
        assert_eq!(view.connection_log.entry_count, 0);
        assert_eq!(
            view.connection_log.suggested_file_name.as_deref(),
            Some("2026-12-16_1800_connection-log.json")
        );

        // The no-ride preview passes through as the frozen no-ride shape.
        let empty = diagnostics(
            &probe(),
            "0.1.17",
            &storage(),
            &schema,
            &no_connection_log_preview(ConnectionLogExportFormat::Json),
            DiagnosticsSyncPorts {
                switches: &switches,
                queue: &log.sync,
                records: &records,
                secrets: &secrets,
                log: &log,
                links: &InMemoryClusterReplication::new(),
                trust: &InMemoryClusterTrust::new(),
            },
            &InMemoryErrorReports::default(),
            &[],
            &[],
        )
        .expect("the diagnostics read answers");
        assert_eq!(empty.connection_log.ride_id, None);
        assert_eq!(empty.connection_log.entry_count, 0);
    }

    /// With a destination configured (a saved credential) the sync summary is
    /// part of the read; it carries the credential record — `lastFour` and
    /// `state` — and never the key (BE-78, D-V4-12).
    #[test]
    fn a_configured_destination_adds_the_sync_summary_without_the_key() {
        let log = InMemoryLog::default();
        let switches = InMemorySyncSwitches::new();
        let mut records = InMemorySyncCredentials::new();
        let mut secrets = InMemorySecrets::new();
        let key = Secret::new("test-key-not-real");
        set_credential(&mut secrets, &mut records, &key, 1_000).expect("the credential saves");
        let schema = FixedSchema { version: 28 };
        let view = diagnostics(
            &probe(),
            "0.1.17",
            &storage(),
            &schema,
            &preview(),
            DiagnosticsSyncPorts {
                switches: &switches,
                queue: &log.sync,
                records: &records,
                secrets: &secrets,
                log: &log,
                links: &InMemoryClusterReplication::new(),
                trust: &InMemoryClusterTrust::new(),
            },
            &InMemoryErrorReports::default(),
            &[],
            &[],
        )
        .expect("the diagnostics read answers");
        let summary = view
            .sync_summary
            .as_ref()
            .expect("the destination is configured");
        assert_eq!(summary.destination, "intervals");
        assert_eq!(summary.state, "synced");
        assert_eq!(summary.credential.state, SyncCredentialState::Saved);
        assert_eq!(summary.credential.last_four.as_deref(), Some("real"));
        assert_eq!(summary.switches, SyncSwitches::ALL_OFF);

        // The report entries carry the summary and never the key.
        let entries = report_entries(&view);
        assert!(
            entries.iter().any(|entry| entry.entry == "sync"),
            "the sync entry is in the report"
        );
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry.entry == "sync_switch")
                .count(),
            4,
            "one entry per switch"
        );
        for entry in &entries {
            for (_, value) in &entry.fields {
                assert_ne!(
                    value, "test-key-not-real",
                    "the report must not carry the key"
                );
                assert!(!value.contains("test-key-not-real"));
            }
        }
    }

    /// The report list carries every fact of the view in a fixed order: build,
    /// schema, storage, the five capability rows, the connection-log entry —
    /// and no sync entry without a configured destination (BE-78, DEV-10).
    #[test]
    fn the_report_entries_carry_every_fact_of_the_view() {
        let log = InMemoryLog::default();
        let switches = InMemorySyncSwitches::new();
        let records = InMemorySyncCredentials::new();
        let secrets = InMemorySecrets::new();
        let schema = FixedSchema { version: 28 };
        let view = diagnostics(
            &probe(),
            "0.1.17",
            &storage(),
            &schema,
            &preview(),
            DiagnosticsSyncPorts {
                switches: &switches,
                queue: &log.sync,
                records: &records,
                secrets: &secrets,
                log: &log,
                links: &InMemoryClusterReplication::new(),
                trust: &InMemoryClusterTrust::new(),
            },
            &InMemoryErrorReports::default(),
            &[],
            &[],
        )
        .expect("the diagnostics read answers");
        let entries = report_entries(&view);
        let words: Vec<&str> = entries.iter().map(|entry| entry.entry).collect();
        assert_eq!(
            words,
            vec![
                "build",
                "schema",
                "storage",
                "capability",
                "capability",
                "capability",
                "capability",
                "capability",
                "connection_log",
            ]
        );
        assert_eq!(entries[0].fields, vec![("version", "0.1.17".to_owned())]);
        assert_eq!(entries[1].fields, vec![("version", "28".to_owned())]);
        assert_eq!(
            entries[2].fields,
            vec![
                ("database_bytes", "432128000".to_owned()),
                ("free_bytes", "1600000000".to_owned()),
                ("ride_count", "47".to_owned()),
                ("template_count", "5".to_owned()),
            ]
        );
        assert_eq!(
            entries[3].fields,
            vec![("row", "ble".to_owned()), ("state", "available".to_owned())]
        );
        assert_eq!(
            entries[8].fields,
            vec![
                ("format", "json".to_owned()),
                ("ride_id", "ride-1792596000000".to_owned()),
                ("entry_count", "0".to_owned()),
                (
                    "suggested_file_name",
                    "2026-12-16_1800_connection-log.json".to_owned()
                ),
            ]
        );
    }

    /// A queued ride and a finished upload are part of the sync summary and
    /// its report entries: the last upload instant, the queue row's wait,
    /// attempts and redacted error line (BE-78, DEV-10).
    #[test]
    fn a_queued_ride_and_a_finished_upload_are_in_the_sync_entries() {
        use sb_ports::{SyncActor, SyncAuditEntry, SyncDestination, SyncFailure};
        use sb_testkit::InMemorySyncQueue;

        let ride = sb_domain::RideId::new("ride-1777").unwrap();
        let mut queue = InMemorySyncQueue::new();
        queue
            .enqueue(
                &ride,
                SyncDestination::Intervals,
                1_700_000_000_000,
                "fnv1a64:abc",
            )
            .expect("the ride is queued");
        queue
            .record_failure(
                &ride,
                SyncDestination::Intervals,
                &SyncFailure {
                    attempt: 1,
                    next_attempt_at_ms: Some(1_700_000_060_000),
                    http_status: Some(429),
                    error_text: Some("HTTP 429 Too Many Requests"),
                    at_ms: 1_700_000_010_000,
                },
            )
            .expect("the failed attempt is recorded");
        queue
            .audit_append(&SyncAuditEntry {
                ride_id: Some(ride.clone()),
                at_ms: 1_700_000_005_000,
                destination: SyncDestination::Intervals,
                category: "rideUpload".to_owned(),
                event: "upload".to_owned(),
                outcome: "uploaded".to_owned(),
                http_status: Some(201),
                error_text: None,
                actor: SyncActor::Automatic,
            })
            .expect("the audit row is written");

        let log = InMemoryLog::default();
        let switches = InMemorySyncSwitches::new();
        let mut records = InMemorySyncCredentials::new();
        let mut secrets = InMemorySecrets::new();
        set_credential(
            &mut secrets,
            &mut records,
            &Secret::new("test-key-not-real"),
            1_000,
        )
        .expect("the credential saves");
        let schema = FixedSchema { version: 28 };
        let view = diagnostics(
            &probe(),
            "0.1.17",
            &storage(),
            &schema,
            &preview(),
            DiagnosticsSyncPorts {
                switches: &switches,
                queue: &queue,
                records: &records,
                secrets: &secrets,
                log: &log,
                links: &InMemoryClusterReplication::new(),
                trust: &InMemoryClusterTrust::new(),
            },
            &InMemoryErrorReports::default(),
            &[],
            &[],
        )
        .expect("the diagnostics read answers");
        let summary = view
            .sync_summary
            .as_ref()
            .expect("the destination is configured");
        assert_eq!(summary.last_synced_at_epoch_ms, Some(1_700_000_005_000));
        assert_eq!(summary.next_attempt_at_epoch_ms, Some(1_700_000_060_000));
        assert_eq!(summary.queued_count, 1);
        assert_eq!(summary.queue.len(), 1);
        let row = &summary.queue[0];
        assert_eq!(row.ride_id, "ride-1777");
        assert_eq!(row.started_at_epoch_ms, 1_700_000_000_000);
        assert_eq!(row.workout_name, None);
        assert_eq!(row.state, "failed");
        assert_eq!(row.attempts, 1);
        assert_eq!(row.next_attempt_at_epoch_ms, Some(1_700_000_060_000));
        assert_eq!(row.http_status, Some(429));
        assert_eq!(
            row.error_text.as_deref(),
            Some("HTTP 429 Too Many Requests")
        );

        let entries = report_entries(&view);
        let sync = entries
            .iter()
            .find(|entry| entry.entry == "sync")
            .expect("the sync entry is in the report");
        let field = |name: &str| -> &str {
            sync.fields
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.as_str())
                .expect("the field is present")
        };
        assert_eq!(field("last_synced_at_epoch_ms"), "1700000005000");
        assert_eq!(field("next_attempt_at_epoch_ms"), "1700000060000");
        assert_eq!(field("queued_count"), "1");
        let queued = entries
            .iter()
            .find(|entry| entry.entry == "sync_queue")
            .expect("the queue row is in the report");
        let queued_field = |name: &str| -> &str {
            queued
                .fields
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.as_str())
                .expect("the field is present")
        };
        assert_eq!(queued_field("ride_id"), "ride-1777");
        assert_eq!(queued_field("state"), "failed");
        assert_eq!(queued_field("attempts"), "1");
        assert_eq!(queued_field("http_status"), "429");
        assert_eq!(queued_field("error_text"), "HTTP 429 Too Many Requests");
    }

    /// A store whose schema cannot be read is a loud non-retryable error, never
    /// a silent zero (BE-78, BE-70's rule).
    #[test]
    fn a_schema_read_failure_is_a_non_retryable_error() {
        let log = InMemoryLog::default();
        let switches = InMemorySyncSwitches::new();
        let records = InMemorySyncCredentials::new();
        let secrets = InMemorySecrets::new();
        let error = diagnostics(
            &probe(),
            "0.1.17",
            &storage(),
            &RefusingSchema,
            &preview(),
            DiagnosticsSyncPorts {
                switches: &switches,
                queue: &log.sync,
                records: &records,
                secrets: &secrets,
                log: &log,
                links: &InMemoryClusterReplication::new(),
                trust: &InMemoryClusterTrust::new(),
            },
            &InMemoryErrorReports::default(),
            &[],
            &[],
        )
        .expect_err("the refusing schema fails the read");
        assert!(matches!(error, AppError::Port(PortError::Store(_))));
        assert!(!error.is_retryable());
    }

    /// The error reports ride in the diagnostics view and become one `crash`
    /// report entry each (file_name, kind, timestamp_ms, text); with no report
    /// the entry list and the read are unchanged (PLT-10, DSN-09, BE-78).
    #[test]
    fn error_reports_are_in_the_view_and_the_report_entries_only_when_present() {
        use sb_ports::{ERROR_KIND_LAUNCH, ERROR_KIND_RUST_PANIC, ErrorReportFile};

        let log = InMemoryLog::default();
        let switches = InMemorySyncSwitches::new();
        let records = InMemorySyncCredentials::new();
        let secrets = InMemorySecrets::new();
        let schema = FixedSchema { version: 28 };

        // No report: the empty list and the byte-stable entry list.
        let empty = diagnostics(
            &probe(),
            "0.1.17",
            &storage(),
            &schema,
            &preview(),
            DiagnosticsSyncPorts {
                switches: &switches,
                queue: &log.sync,
                records: &records,
                secrets: &secrets,
                log: &log,
                links: &InMemoryClusterReplication::new(),
                trust: &InMemoryClusterTrust::new(),
            },
            &InMemoryErrorReports::default(),
            &[],
            &[],
        )
        .expect("the diagnostics read answers");
        assert!(empty.errors.is_empty());
        let words: Vec<&str> = report_entries(&empty).iter().map(|e| e.entry).collect();
        assert_eq!(
            words,
            vec![
                "build",
                "schema",
                "storage",
                "capability",
                "capability",
                "capability",
                "capability",
                "capability",
                "connection_log"
            ]
        );

        let crash_port = InMemoryErrorReports::new(vec![
            ErrorReportFile {
                file_name: "rust-panic-1798284737000.txt".to_owned(),
                kind: ERROR_KIND_RUST_PANIC,
                timestamp_ms: Some(1_798_284_737_000),
                text: "kind: rust-panic\nmessage: boom\n".to_owned(),
            },
            ErrorReportFile {
                file_name: "launch.log".to_owned(),
                kind: ERROR_KIND_LAUNCH,
                timestamp_ms: Some(1_798_284_700_000),
                text: "1798284700000 launch pid=1 version=0.1.19\n".to_owned(),
            },
        ]);
        let view = diagnostics(
            &probe(),
            "0.1.17",
            &storage(),
            &schema,
            &preview(),
            DiagnosticsSyncPorts {
                switches: &switches,
                queue: &log.sync,
                records: &records,
                secrets: &secrets,
                log: &log,
                links: &InMemoryClusterReplication::new(),
                trust: &InMemoryClusterTrust::new(),
            },
            &crash_port,
            &[],
            &[],
        )
        .expect("the diagnostics read answers");
        assert_eq!(view.errors.len(), 2);
        assert_eq!(view.errors[0].kind, ERROR_KIND_RUST_PANIC);
        assert_eq!(view.errors[1].kind, ERROR_KIND_LAUNCH);

        let entries = report_entries(&view);
        let errors: Vec<&DiagnosticsReportEntry> = entries
            .iter()
            .filter(|entry| entry.entry == "errors")
            .collect();
        assert_eq!(errors.len(), 2);
        assert_eq!(
            errors[0].fields,
            vec![
                ("file_name", "rust-panic-1798284737000.txt".to_owned()),
                ("kind", "rust-panic".to_owned()),
                ("timestamp_ms", "1798284737000".to_owned()),
                ("text", "kind: rust-panic\nmessage: boom\n".to_owned()),
            ]
        );
        assert_eq!(errors[1].fields[1], ("kind", "launch".to_owned()));
        // The `crash` entries follow the connection-log entry; with no
        // destination configured nothing follows them.
        let words: Vec<&str> = entries.iter().map(|e| e.entry).collect();
        let crash_index = words
            .iter()
            .position(|w| *w == "errors")
            .expect("a crash entry");
        assert_eq!(words[crash_index - 1], "connection_log");
        assert_eq!(&words[crash_index..], &["errors", "errors"]);
    }

    /// CLU-01, issue 514: an advert the LAN-cluster discovery dropped travels
    /// into the diagnostics view and becomes one `cluster_advert` report
    /// entry with its reason word — never silently discarded.
    #[test]
    fn a_dropped_cluster_advert_is_a_report_entry_with_its_reason() {
        use sb_ports::{AdvertIgnoreReason, IgnoredAdvert};

        let log = InMemoryLog::default();
        let switches = InMemorySyncSwitches::new();
        let records = InMemorySyncCredentials::new();
        let secrets = InMemorySecrets::new();
        let schema = FixedSchema { version: 28 };
        let ignored = vec![IgnoredAdvert {
            fullname: "sb-bad1._statsbiker._tcp.local.".to_owned(),
            reason: AdvertIgnoreReason::UnknownPlatform,
            seen_at_ms: 1_700_000_000_000,
        }];
        let view = diagnostics(
            &probe(),
            "0.1.17",
            &storage(),
            &schema,
            &preview(),
            DiagnosticsSyncPorts {
                switches: &switches,
                queue: &log.sync,
                records: &records,
                secrets: &secrets,
                log: &log,
                links: &InMemoryClusterReplication::new(),
                trust: &InMemoryClusterTrust::new(),
            },
            &InMemoryErrorReports::default(),
            &ignored,
            &[],
        )
        .expect("the diagnostics read answers");
        assert_eq!(view.cluster_ignored, ignored);
        let entries = report_entries(&view);
        let row = entries
            .iter()
            .find(|entry| entry.entry == "cluster_advert")
            .expect("the dropped advert is in the report");
        assert_eq!(
            row.fields,
            vec![
                ("fullname", "sb-bad1._statsbiker._tcp.local.".to_owned()),
                ("reason", "unknown platform".to_owned()),
                ("seen_at_ms", "1700000000000".to_owned()),
            ]
        );
    }

    /// A refusing error-report port fails the diagnostics read with the
    /// port's store error (never a silently empty crash section).
    #[test]
    fn a_refusing_error_report_port_fails_the_diagnostics_read() {
        struct RefusingReports;

        impl sb_ports::ErrorReportPort for RefusingReports {
            fn reports(&self) -> Result<Vec<sb_ports::ErrorReportFile>, PortError> {
                Err(PortError::Store(
                    "the error-report directory is unreadable".to_owned(),
                ))
            }

            fn clear(&self) -> Result<(), PortError> {
                Err(PortError::Store(
                    "the error-report directory is unreadable".to_owned(),
                ))
            }

            fn write_report(
                &self,
                _stem: &str,
                _epoch_ms: u64,
                _text: &str,
            ) -> Result<String, PortError> {
                Err(PortError::Store(
                    "the error-report directory is unreadable".to_owned(),
                ))
            }
        }

        let log = InMemoryLog::default();
        let switches = InMemorySyncSwitches::new();
        let records = InMemorySyncCredentials::new();
        let secrets = InMemorySecrets::new();
        let schema = FixedSchema { version: 28 };
        let error = diagnostics(
            &probe(),
            "0.1.17",
            &storage(),
            &schema,
            &preview(),
            DiagnosticsSyncPorts {
                switches: &switches,
                queue: &log.sync,
                records: &records,
                secrets: &secrets,
                log: &log,
                links: &InMemoryClusterReplication::new(),
                trust: &InMemoryClusterTrust::new(),
            },
            &RefusingReports,
            &[],
            &[],
        )
        .expect_err("the refusing port fails the read");
        assert!(matches!(error, AppError::Port(PortError::Store(_))));
        assert!(error.to_string().contains("unreadable"));
    }
}
