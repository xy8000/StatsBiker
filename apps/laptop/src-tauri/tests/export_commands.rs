//! BE-38 — the shell's export commands over a real temp store (DATA-05,
//! RC-05, Q32 = c): `export_preview`, `export_ride` and the save-dialog
//! default name over a planned ride, a free ride and a plan-less legacy ride,
//! each in FIT, TCX and CSV.
//!
//! The accepted behaviour: all three formats write to exactly the explicit
//! destination path the athlete chose (the sim build has no dialog — the
//! service takes the path directly), the written bytes are the export
//! writer's output of the one BE-31 export model whose numbers the preview
//! reports, a re-export replaces the file atomically with no temp file left
//! behind, a failed write is a non-retryable error and leaves nothing, an
//! unknown/unfinished ride and an empty or unwritable path are refused, and
//! no export writes into the store or mutates the ride.

#![cfg(all(feature = "sim", not(feature = "ble")))]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sb_adapter_export::Format as AdapterFormat;
use sb_adapter_sim::SimTrainer;
use sb_adapter_store::SqliteStore;
use sb_app::WorkoutLibrary;
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, EndedBy, InterventionKind, Millis, RideDevice, RideHeader,
    RideId, RideIntervention, RidePlanSnapshot, Sample, SourceId, StartModeSource, Watt,
    build_plan, ride_export, starter_templates,
};
use sb_ipc::ExportFormatDto;
use sb_ports::RideLogPort;
use sb_shell_laptop::{Runtime, Shell, local_stamp};
use sb_testkit::ManualClock;

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-export-commands-{tag}-{}-{}",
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
        trainer: Box::new(SimTrainer::new()),
        probe: Box::new(sb_testkit::FakeProbe::default()),
        library: WorkoutLibrary::starter(),
        upload_base_url: sb_shell_laptop::DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: Box::new(sb_testkit::InMemorySecrets::new()),
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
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

fn header(ride: &RideId, started_at_ms: u64, free_ride: bool) -> RideHeader {
    let mut header = RideHeader::at_start(
        ride.clone(),
        started_at_ms,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_max_hr(Some(sb_domain::MaxHr::measured(185).unwrap()))
    .with_devices(vec![trainer_device()]);
    if free_ride {
        header = header.with_free_ride();
    }
    header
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

/// A finalised planned ride at FTP 225 with max HR 185 (3 samples, 0..2 s,
/// ended at 3 s), a finalised free ride an hour later (2 samples) and a
/// finalised plan-less legacy ride a day earlier (2 samples, Q31 = a).
fn seed_rides(dir: &TempDir) -> (RideId, RideId, RideId) {
    let mut store = SqliteStore::open_in_data_dir(dir.path()).expect("the store opens");

    let planned = RideId::new("ride-1797444000000").unwrap();
    let template = starter_templates()
        .into_iter()
        .find(|template| template.id.as_str() == "starter-sweet-spot-3x20")
        .expect("the starter library holds the Sweet Spot template");
    let plan = build_plan(&template, None).unwrap();
    let snapshot = RidePlanSnapshot::from_plan(&plan);
    let planned_header = header(&planned, EPOCH_MS, false).with_plan_checksum(plan.checksum());
    store
        .open_planned_ride(&planned_header, &snapshot)
        .expect("the planned ride opens");
    store
        .append(
            &planned,
            &[
                sample(1, 0, 200),
                sample(2, 1_000, 200),
                sample(3, 2_000, 210),
            ],
        )
        .expect("the planned samples commit");
    end_and_finalise(&mut store, &planned, 3_000);

    let free = RideId::new("ride-1797447600000").unwrap();
    store
        .open_ride(&header(&free, EPOCH_MS + HOUR_MS, true))
        .expect("the free ride opens");
    store
        .append(&free, &[sample(1, 0, 150), sample(2, 1_000, 160)])
        .expect("the free-ride samples commit");
    end_and_finalise(&mut store, &free, 1_000);

    let legacy = RideId::new("ride-legacy-0b0e").unwrap();
    let placeholder = sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap();
    store
        .open_ride(&header(&legacy, EPOCH_MS - 86_400_000, false).with_plan_checksum(placeholder))
        .expect("the legacy ride opens");
    store
        .append(&legacy, &[sample(1, 0, 180), sample(2, 1_000, 182)])
        .expect("the legacy samples commit");
    end_and_finalise(&mut store, &legacy, 1_000);

    (planned, free, legacy)
}

fn adapter_format(format: ExportFormatDto) -> AdapterFormat {
    match format {
        ExportFormatDto::Fit => AdapterFormat::Fit,
        ExportFormatDto::Tcx => AdapterFormat::Tcx,
        ExportFormatDto::Csv => AdapterFormat::Csv,
    }
}

fn format_word(format: ExportFormatDto) -> &'static str {
    match format {
        ExportFormatDto::Fit => "fit",
        ExportFormatDto::Tcx => "tcx",
        ExportFormatDto::Csv => "csv",
    }
}

#[test]
fn all_three_formats_export_the_three_rides_to_the_chosen_path_with_matching_previews() {
    let data_dir = TempDir::new("data");
    let export_dir = TempDir::new("dest");
    let (planned, free, legacy) = seed_rides(&data_dir);
    let store = SqliteStore::open_in_data_dir(data_dir.path()).expect("the store opens");

    let clock = Arc::new(ManualClock::new(EPOCH_MS + 2 * HOUR_MS));
    let shell = Shell::from_runtime(runtime_in(&data_dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    let rides = [
        (planned.as_str(), "sweet-spot-3-20", 3usize, 3_000i64),
        (free.as_str(), "free-ride", 2, 1_000),
        (legacy.as_str(), "ride-legacy-0b0e", 2, 1_000),
    ];
    let formats = [
        ExportFormatDto::Fit,
        ExportFormatDto::Tcx,
        ExportFormatDto::Csv,
    ];

    // The stored records and finalisation rows before any export, compared
    // after every export: an export never mutates the ride.
    let before: Vec<_> = [&planned, &free, &legacy]
        .into_iter()
        .map(|ride| {
            (
                ride.clone(),
                store.read_record(ride).unwrap().unwrap(),
                store.finalisation(ride).unwrap().unwrap(),
            )
        })
        .collect();

    let mut written_files = Vec::new();
    for (ride_id, stem, samples, duration_ms) in rides {
        let record = store
            .read_record(&RideId::new(ride_id).unwrap())
            .unwrap()
            .expect("the ride is stored");
        let model = ride_export(&record);
        let stamp = local_stamp(record.header.started_at_epoch_ms)
            .expect("the ride's start is in the calendar range");
        assert_eq!(model.sample_count, samples);
        assert_eq!(model.duration_ms, duration_ms);

        for format in formats {
            // --- export_preview -----------------------------------------
            let preview = shell
                .export_preview(ride_id, format)
                .expect("a finalised ride has a preview");
            assert_eq!(preview.format, format);
            assert_eq!(preview.duration_ms, model.duration_ms);
            assert_eq!(preview.sample_count, model.sample_count);
            assert_eq!(preview.interval_count, model.lap_count());
            assert_eq!(preview.ftp_w, model.snapshot.effective_ftp_w.value());
            assert_eq!(preview.max_hr_bpm, model.snapshot.max_hr_bpm);
            assert_eq!(
                preview.suggested_file_name,
                format!("{stamp}_{stem}.{}", format_word(format)),
                "YYYY-MM-DD_HHMM_<slug>.<ext> for this ride and format"
            );
            if ride_id == free.as_str() || ride_id == legacy.as_str() {
                assert_eq!(preview.interval_count, 0, "Q31 = a: no laps");
            } else {
                assert!(preview.interval_count > 0, "the stored plan gives laps");
            }

            // --- export_ride to an explicit, athlete-chosen path ---------
            // Deliberately not the suggested name: the suggested name is only
            // the dialog's default, the athlete may rename it.
            let chosen = export_dir
                .path()
                .join(format!("renamed-{ride_id}.{}", format_word(format)));
            let result = shell
                .export_ride(ride_id, format, chosen.to_str().unwrap())
                .expect("the export writes");
            assert_eq!(result.format, format);
            assert_eq!(
                result.file_name,
                chosen.file_name().unwrap().to_str().unwrap()
            );
            assert_eq!(result.place, chosen.to_str().unwrap());
            assert_eq!(result.sample_count, preview.sample_count);
            assert!(result.byte_count > 0, "sizes > 0");

            let on_disk = fs::read(&chosen).expect("the file exists at the chosen path");
            assert_eq!(on_disk.len() as u64, result.byte_count);
            assert_eq!(
                on_disk,
                sb_adapter_export::export(&model, adapter_format(format)).unwrap(),
                "the written bytes are the writer's export of the same model the preview counted"
            );

            // The preview numbers equal the file's actual contents: CSV rows
            // and FIT records one per export row.
            match format {
                ExportFormatDto::Csv => {
                    let text = String::from_utf8(on_disk.clone()).expect("CSV is UTF-8");
                    let mut lines = text.lines();
                    assert_eq!(
                        lines.next(),
                        Some("t_ms,power_w,cadence_rpm,heart_rate_bpm,speed_kmh")
                    );
                    let data_rows = lines.count();
                    assert_eq!(
                        data_rows, preview.sample_count,
                        "the CSV data rows equal the preview's sampleCount"
                    );
                }
                ExportFormatDto::Fit => {
                    assert_eq!(&on_disk[8..12], b".FIT", "a FIT file carries its marker");
                    assert_eq!(
                        preview.sample_count,
                        model.rows().len(),
                        "the preview's sampleCount is the record count the FIT writer stamps"
                    );
                }
                ExportFormatDto::Tcx => {
                    let text = String::from_utf8(on_disk.clone()).expect("TCX is UTF-8");
                    assert_eq!(
                        text.matches("<Trackpoint>").count(),
                        preview.sample_count,
                        "one trackpoint per export row"
                    );
                }
            }
            written_files.push(chosen);
        }
    }

    // Nine exports wrote nine files and left no temp file behind.
    let mut expected_names: Vec<String> = written_files
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    expected_names.sort();
    assert_eq!(export_dir.entries(), expected_names);

    // No export wrote into the store or into the data dir: no `exports/`
    // folder exists and every ride record and finalisation row is byte-identical.
    assert!(
        !data_dir.path().join("exports").exists(),
        "the fixed <data-dir>/exports/ destination is gone (Q32 = c)"
    );
    for (ride, record_before, finalised_before) in &before {
        assert_eq!(
            store.read_record(ride).unwrap().unwrap(),
            *record_before,
            "the stored record is unchanged by exports"
        );
        assert_eq!(
            store.finalisation(ride).unwrap().unwrap(),
            *finalised_before,
            "the finalisation index row is unchanged by exports"
        );
    }

    shell.shutdown();
}

#[test]
fn a_re_export_overwrites_the_file_atomically_and_a_failed_write_leaves_nothing_behind() {
    let data_dir = TempDir::new("data");
    let export_dir = TempDir::new("dest");
    let (planned, _, _) = seed_rides(&data_dir);
    let clock = Arc::new(ManualClock::new(EPOCH_MS + 2 * HOUR_MS));
    let shell = Shell::from_runtime(runtime_in(&data_dir, Arc::clone(&clock)), SLOW_TICK)
        .expect("the shell opens over the store");

    // The athlete keeps the same path and re-exports: the later export wins,
    // whole, with no temp file beside it.
    let target = export_dir.path().join("my-export.out");
    let target_path = target.to_str().unwrap().to_owned();
    let csv = shell
        .export_ride(planned.as_str(), ExportFormatDto::Csv, &target_path)
        .expect("the CSV writes");
    let csv_bytes = fs::read(&target).unwrap();
    assert_eq!(csv.byte_count, csv_bytes.len() as u64);
    let tcx = shell
        .export_ride(planned.as_str(), ExportFormatDto::Tcx, &target_path)
        .expect("the TCX overwrites");
    let tcx_bytes = fs::read(&target).unwrap();
    assert_eq!(tcx.byte_count, tcx_bytes.len() as u64);
    assert_ne!(csv_bytes, tcx_bytes);
    assert_eq!(
        String::from_utf8(tcx_bytes.clone())
            .unwrap()
            .matches("<Trackpoint>")
            .count(),
        tcx.sample_count
    );
    let csv_again = shell
        .export_ride(planned.as_str(), ExportFormatDto::Csv, &target_path)
        .expect("the CSV overwrites again");
    assert_eq!(csv_again.byte_count, csv.byte_count);
    assert_eq!(fs::read(&target).unwrap(), csv_bytes);
    assert_eq!(export_dir.entries(), ["my-export.out"]);

    // --- refusals: all non-retryable, nothing written --------------------
    let unknown = shell
        .export_preview("ride-does-not-exist", ExportFormatDto::Fit)
        .expect_err("an unknown ride has no preview");
    assert!(!unknown.retryable);
    assert!(
        unknown.message.contains("no finalised ride"),
        "{}",
        unknown.message
    );
    let unknown_write = shell
        .export_ride(
            "ride-does-not-exist",
            ExportFormatDto::Fit,
            export_dir.path().join("nope.fit").to_str().unwrap(),
        )
        .expect_err("an unknown ride cannot be exported");
    assert!(!unknown_write.retryable);

    // An unfinished ride: opened with a sample and ended, never finalised.
    let unfinished = RideId::new("ride-unfinished").unwrap();
    {
        let mut store = SqliteStore::open_in_data_dir(data_dir.path()).expect("the store opens");
        let placeholder = sb_domain::PlanChecksum::parse("fnv1a64:0123456789abcdef").unwrap();
        store
            .open_ride(
                &header(&unfinished, EPOCH_MS + 3 * HOUR_MS, false).with_plan_checksum(placeholder),
            )
            .expect("the unfinished ride opens");
        store
            .append(&unfinished, &[sample(1, 0, 170)])
            .expect("the unfinished sample commits");
        store
            .append_intervention(
                &unfinished,
                &RideIntervention::new(
                    Millis::from_millis(1_000),
                    0,
                    InterventionKind::EndedBy(EndedBy::Athlete),
                ),
            )
            .expect("the unfinished end mark commits");
    }
    let unfinished_preview = shell
        .export_preview(unfinished.as_str(), ExportFormatDto::Fit)
        .expect_err("an unfinished ride has no preview");
    assert!(!unfinished_preview.retryable);
    assert!(
        unfinished_preview.message.contains("no finalised ride"),
        "{}",
        unfinished_preview.message
    );
    let unfinished_write = shell
        .export_ride(
            unfinished.as_str(),
            ExportFormatDto::Csv,
            export_dir.path().join("unfinished.csv").to_str().unwrap(),
        )
        .expect_err("an unfinished ride cannot be exported");
    assert!(!unfinished_write.retryable);

    // An empty (or whitespace-only) destination path is refused.
    for empty in ["", "   "] {
        let refused = shell
            .export_ride(planned.as_str(), ExportFormatDto::Fit, empty)
            .expect_err("an empty destination path is refused");
        assert!(!refused.retryable);
        assert!(refused.message.contains("empty"), "{}", refused.message);
    }

    // A destination whose directory does not exist is refused non-retryable
    // and writes nothing.
    let missing = export_dir.path().join("missing").join("out.fit");
    let refused = shell
        .export_ride(
            planned.as_str(),
            ExportFormatDto::Fit,
            missing.to_str().unwrap(),
        )
        .expect_err("a missing directory is refused");
    assert!(!refused.retryable, "{}", refused.message);
    assert!(
        refused.message.contains("export file"),
        "{}",
        refused.message
    );
    assert!(!export_dir.path().join("missing").exists());

    // A read-only destination directory: non-retryable and no temp/partial
    // file left behind.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let read_only = export_dir.path().join("readonly");
        fs::create_dir_all(&read_only).unwrap();
        fs::set_permissions(&read_only, fs::Permissions::from_mode(0o555)).unwrap();
        let destination = read_only.join("out.fit");
        let refused = shell
            .export_ride(
                planned.as_str(),
                ExportFormatDto::Fit,
                destination.to_str().unwrap(),
            )
            .expect_err("a read-only directory is refused");
        fs::set_permissions(&read_only, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!refused.retryable, "{}", refused.message);
        assert!(
            refused.message.contains("export file"),
            "{}",
            refused.message
        );
        assert_eq!(
            fs::read_dir(&read_only).unwrap().count(),
            0,
            "no temp or partial file is left in the unwritable directory"
        );
        assert_eq!(
            export_dir.entries(),
            ["my-export.out", "readonly"],
            "the failed write left nothing else behind"
        );
    }

    shell.shutdown();
}
