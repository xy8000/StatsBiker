//! BE-38 — the shell's `export_preview` and `export_ride` methods in the
//! default build (DATA-05, RC-05, Q32 = c).
//!
//! The feature-complete flow tests live in `export_commands.rs` behind the
//! `sim` feature; this target drives the same shell methods without a trainer
//! adapter, seeding a real temp store directly and pairing the shell with the
//! testkit's fake trainer. That is the build the workspace test and coverage
//! jobs run, so the service-layer branches and error mappings are exercised
//! there too.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_export::Format as AdapterFormat;
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Millis, RideDevice, RideHeader,
    RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId, StartModeSource, Watt,
    build_plan, ride_export, starter_templates,
};
use sb_ipc::ExportFormatDto;
use sb_ports::{Capabilities, RideLogPort};
use sb_shell_laptop::{Runtime, Shell, local_stamp};
use sb_testkit::{FakeTrainer, ManualClock};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-export-service-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the temp dir is created");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .expect("the temp dir is readable")
            .map(|entry| {
                entry
                    .expect("a readable entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

const EPOCH_MS: u64 = 1_797_444_000_000;
const HOUR_MS: u64 = 3_600_000;
/// Long enough that the background tick thread never fires during a test.
const SLOW_TICK: Duration = Duration::from_secs(600);

fn runtime_in(dir: &TempDir, clock: Arc<ManualClock>) -> Runtime {
    Runtime {
        clock,
        log: SqliteStore::open_in_data_dir(dir.path()).expect("the store opens in the temp dir"),
        trainer: Box::new(FakeTrainer::new(Capabilities::default())),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn format_word(format: ExportFormatDto) -> &'static str {
    match format {
        ExportFormatDto::Fit => "fit",
        ExportFormatDto::Tcx => "tcx",
        ExportFormatDto::Csv => "csv",
    }
}

fn adapter_format(format: ExportFormatDto) -> AdapterFormat {
    match format {
        ExportFormatDto::Fit => AdapterFormat::Fit,
        ExportFormatDto::Tcx => AdapterFormat::Tcx,
        ExportFormatDto::Csv => AdapterFormat::Csv,
    }
}

fn trainer_device() -> RideDevice {
    RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [
            DeviceRole::Power,
            DeviceRole::Cadence,
            DeviceRole::HeartRate,
        ],
    )
}

fn sample(seq: u64, t_ms: i64, power_w: u16) -> Sample {
    Sample {
        seq,
        at: Millis::from_millis(t_ms),
        source: SourceId::new(DeviceId::new("kickr"), sb_domain::Metric::Power),
        power: Some(watts(power_w)),
        cadence_rpm: Some(90),
        heart_rate_bpm: Some(150),
        speed_kmh: None,
    }
}

fn end_and_finalise(store: &mut SqliteStore, ride: &RideId, at_ms: i64) {
    store
        .append_intervention(
            ride,
            &RideIntervention::new(
                Millis::from_millis(at_ms),
                0,
                InterventionKind::EndedBy(EndedBy::Athlete),
            ),
        )
        .expect("the end mark commits");
    store.finalise(ride).expect("the ride finalises");
}

/// Seed a finalised planned ride at FTP 225 with max HR 185: three resolved
/// samples from the header's trainer and two rows of an unresolved meter.
fn seed_planned_ride(dir: &TempDir, raw_id: &str) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let template = starter_templates()
        .into_iter()
        .find(|template| template.id.as_str() == "starter-sweet-spot-3x20")
        .expect("the starter library holds the Sweet Spot template");
    let plan = build_plan(&template, None).unwrap();
    let snapshot = RidePlanSnapshot::from_plan(&plan);
    let header = RideHeader::at_start(
        ride.clone(),
        EPOCH_MS,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_plan_checksum(plan.checksum())
    .with_max_hr(Some(sb_domain::MaxHr::measured(185).unwrap()))
    .with_devices(vec![trainer_device()]);
    store
        .open_planned_ride(&header, &snapshot)
        .expect("the planned ride opens");
    let rows: Vec<Sample> = (0..5).map(|i| sample(i + 1, i as i64 * 500, 200)).collect();
    store.append(&ride, &rows).expect("the samples commit");
    end_and_finalise(&mut store, &ride, 2_500);
    ride
}

/// Seed a finalised free ride: header `free_ride = true`, no plan.
fn seed_free_ride(dir: &TempDir, raw_id: &str, started_at_ms: u64) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        started_at_ms,
        watts(225),
        0,
        ControlMode::Sim,
        StartModeSource::Carried,
    )
    .with_free_ride()
    .with_devices(vec![trainer_device()]);
    store.open_ride(&header).expect("the free ride opens");
    store
        .append(&ride, &[sample(1, 0, 210), sample(2, 1_000, 215)])
        .expect("the free samples commit");
    end_and_finalise(&mut store, &ride, 1_000);
    ride
}

/// Seed a finalised plan-less legacy ride (Q31 = a): a planned header whose
/// plan row was never stored.
fn seed_legacy_ride(dir: &TempDir, raw_id: &str, started_at_ms: u64) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        started_at_ms,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_plan_checksum(sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap())
    .with_devices(vec![trainer_device()]);
    store.open_ride(&header).expect("the legacy ride opens");
    store
        .append(&ride, &[sample(1, 0, 180), sample(2, 1_000, 182)])
        .expect("the legacy samples commit");
    end_and_finalise(&mut store, &ride, 1_000);
    ride
}

/// Seed an unfinished ride: the store row exists, no finalisation index row.
fn seed_unfinished_ride(dir: &TempDir, raw_id: &str) -> RideId {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");
    let ride = RideId::new(raw_id).unwrap();
    let header = RideHeader::at_start(
        ride.clone(),
        EPOCH_MS + 10 * HOUR_MS,
        watts(200),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_plan_checksum(sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap())
    .with_devices(vec![trainer_device()]);
    store.open_ride(&header).expect("the unfinished ride opens");
    store
        .append(&ride, &[sample(1, 0, 150)])
        .expect("the unfinished sample commits");
    ride
}

#[test]
fn shell_export_preview_reports_the_model_numbers_and_the_dialog_default_name() {
    let dir = TempDir::new("preview");
    let planned = seed_planned_ride(&dir, "ride-planned");
    let free = seed_free_ride(&dir, "ride-free", EPOCH_MS + HOUR_MS);
    let legacy = seed_legacy_ride(&dir, "ride-legacy-0b0e", EPOCH_MS + 2 * HOUR_MS);
    let unfinished = seed_unfinished_ride(&dir, "ride-unfinished");
    // A start instant outside the representable calendar range: the preview
    // cannot name a local stamp for it.
    let out_of_calendar = seed_free_ride(&dir, "ride-out-of-calendar", 9_000_000_000_000_000_000);

    let clock = Arc::new(ManualClock::new(EPOCH_MS + 3 * HOUR_MS));
    let shell = Shell::from_runtime(runtime_in(&dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");
    let store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens for the reads");

    let cases = [
        (planned.as_str(), "sweet-spot-3-20", 5usize, true),
        (free.as_str(), "free-ride", 2, false),
        (legacy.as_str(), "ride-legacy-0b0e", 2, false),
    ];
    for (ride_id, stem, sample_count, planned_ride) in cases {
        let record = store
            .read_record(&RideId::new(ride_id).unwrap())
            .unwrap()
            .expect("the ride is stored");
        let model = ride_export(&record);
        let stamp = local_stamp(record.header.started_at_epoch_ms)
            .expect("the ride's start is in the calendar range");
        assert_eq!(model.sample_count, sample_count);

        for format in [
            ExportFormatDto::Fit,
            ExportFormatDto::Tcx,
            ExportFormatDto::Csv,
        ] {
            let preview = shell
                .export_preview(ride_id, format)
                .expect("a finalised ride has a preview");
            assert_eq!(preview.format, format);
            assert_eq!(preview.duration_ms, model.duration_ms);
            assert_eq!(preview.sample_count, model.sample_count);
            assert_eq!(preview.interval_count, model.lap_count());
            assert_eq!(
                preview.suggested_file_name,
                format!("{stamp}_{stem}.{}", format_word(format)),
                "YYYY-MM-DD_HHMM_<stem>.<ext>"
            );
            if planned_ride {
                assert!(preview.interval_count > 0, "the stored plan gives laps");
                assert_eq!(preview.ftp_w, 225);
                assert_eq!(preview.max_hr_bpm, Some(185));
            } else {
                assert_eq!(preview.interval_count, 0, "Q31 = a: no laps");
            }
        }
    }

    // Unknown, empty and unfinished rides are the same non-retryable refusal.
    for refused in ["ride-missing", "", unfinished.as_str()] {
        let error = shell
            .export_preview(refused, ExportFormatDto::Fit)
            .expect_err("a ride without a finalisation row has no preview");
        assert!(!error.retryable, "{}", error.message);
    }

    // A ride whose start cannot be stamped into a local date is refused.
    let stamp_error = shell
        .export_preview(out_of_calendar.as_str(), ExportFormatDto::Csv)
        .expect_err("an out-of-calendar start has no local stamp");
    assert!(!stamp_error.retryable, "{}", stamp_error.message);
    assert!(
        stamp_error.message.contains("outside the calendar range"),
        "{}",
        stamp_error.message
    );

    shell.shutdown();
}

#[test]
fn shell_export_ride_writes_the_chosen_path_and_refuses_bad_destinations() {
    let data_dir = TempDir::new("data");
    let export_dir = TempDir::new("dest");
    let planned = seed_planned_ride(&data_dir, "ride-planned");
    let unfinished = seed_unfinished_ride(&data_dir, "ride-unfinished");
    let store = SqliteStore::open_in_data_dir(data_dir.path()).expect("the store opens");
    let record = store
        .read_record(&planned)
        .unwrap()
        .expect("the ride is stored");
    let model = ride_export(&record);

    let clock = Arc::new(ManualClock::new(EPOCH_MS + 3 * HOUR_MS));
    let shell = Shell::from_runtime(runtime_in(&data_dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    // All three formats write exactly the chosen path with the writer's bytes.
    for format in [
        ExportFormatDto::Fit,
        ExportFormatDto::Tcx,
        ExportFormatDto::Csv,
    ] {
        let destination = export_dir
            .path()
            .join(format!("renamed.{}", format_word(format)));
        let result = shell
            .export_ride(planned.as_str(), format, destination.to_str().unwrap())
            .expect("the export writes");
        assert_eq!(result.format, format);
        assert_eq!(
            result.file_name,
            destination.file_name().unwrap().to_str().unwrap()
        );
        assert_eq!(result.place, destination.to_str().unwrap());
        assert_eq!(result.sample_count, model.sample_count);
        let on_disk = fs::read(&destination).expect("the file exists at the chosen path");
        assert_eq!(on_disk.len() as u64, result.byte_count);
        assert_eq!(
            on_disk,
            sb_adapter_export::export(&model, adapter_format(format)).unwrap(),
            "the written bytes are the writer's export of the same model"
        );
    }

    // A re-export over the same path replaces the file whole and leaves no
    // temp file beside it.
    let target = export_dir.path().join("rename-me.out");
    let target_path = target.to_str().unwrap().to_owned();
    let csv = shell
        .export_ride(planned.as_str(), ExportFormatDto::Csv, &target_path)
        .expect("the CSV writes");
    let tcx = shell
        .export_ride(planned.as_str(), ExportFormatDto::Tcx, &target_path)
        .expect("the TCX overwrites");
    assert_ne!(csv.byte_count, tcx.byte_count);
    assert_eq!(fs::read(&target).unwrap().len() as u64, tcx.byte_count);
    assert_eq!(
        export_dir.entries(),
        vec![
            "rename-me.out".to_owned(),
            "renamed.csv".to_owned(),
            "renamed.fit".to_owned(),
            "renamed.tcx".to_owned(),
        ]
    );

    // Empty and blank destinations are refused before anything is read.
    for bad in ["", "   "] {
        let error = shell
            .export_ride(planned.as_str(), ExportFormatDto::Fit, bad)
            .expect_err("an empty destination is refused");
        assert!(!error.retryable, "{}", error.message);
        assert!(error.message.contains("empty"), "{}", error.message);
    }

    // Unknown and unfinished rides are refused.
    for refused in ["ride-missing", unfinished.as_str()] {
        let error = shell
            .export_ride(
                refused,
                ExportFormatDto::Fit,
                export_dir.path().join("never.fit").to_str().unwrap(),
            )
            .expect_err("a ride without a finalisation row cannot be exported");
        assert!(!error.retryable, "{}", error.message);
    }

    // A directory destination and a missing parent directory are permanent
    // export-write errors, not retryable transport failures.
    let directory_error = shell
        .export_ride(
            planned.as_str(),
            ExportFormatDto::Fit,
            export_dir.path().to_str().unwrap(),
        )
        .expect_err("a directory is not a file destination");
    assert!(!directory_error.retryable, "{}", directory_error.message);
    let missing_error = shell
        .export_ride(
            planned.as_str(),
            ExportFormatDto::Csv,
            export_dir
                .path()
                .join("missing-dir")
                .join("out.csv")
                .to_str()
                .unwrap(),
        )
        .expect_err("a missing destination directory is refused");
    assert!(!missing_error.retryable, "{}", missing_error.message);

    // None of the refusals left a file behind.
    assert_eq!(
        export_dir.entries(),
        vec![
            "rename-me.out".to_owned(),
            "renamed.csv".to_owned(),
            "renamed.fit".to_owned(),
            "renamed.tcx".to_owned(),
        ]
    );

    shell.shutdown();
}
