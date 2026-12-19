//! BE-38 — the atomic export file write (Q32 = c, DATA-05): the file lands at
//! exactly the path the athlete chose, a re-export replaces it in one rename,
//! and a failed write leaves neither a temp file nor a partial destination.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use sb_adapter_export::{Format, export, write_export, write_export_file};
use sb_domain::{
    ControlMode, DeviceId, DeviceRole, ExportModel, RideDevice, RideHeader, RideId, RideRecord,
    StartModeSource, Watt, ride_export,
};
use sb_ports::PortError;

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A clean directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "sb-export-write-{tag}-{}-{}",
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
        // A read-only directory created by a test must be writable again
        // before it can be removed.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn watts(value: u16) -> Watt {
    Watt::new(value).unwrap()
}

fn model() -> ExportModel {
    let header = RideHeader::at_start(
        RideId::new("ride-1797444000000").unwrap(),
        1_797_444_000_000,
        watts(225),
        0,
        ControlMode::Erg,
        StartModeSource::Carried,
    )
    .with_devices(vec![RideDevice::new(
        DeviceId::new("kickr"),
        "Simulated trainer",
        [DeviceRole::Power, DeviceRole::HeartRate],
    )]);
    let record = RideRecord {
        header,
        interventions: Vec::new(),
        samples: Vec::new(),
        gaps: Vec::new(),
        connection_log: Vec::new(),
        plan: None,
    };
    ride_export(&record)
}

#[test]
fn write_export_writes_the_rendered_bytes_to_exactly_the_chosen_path() {
    let dir = TempDir::new("formats");
    let model = model();

    for (format, name) in [
        (Format::Fit, "my-ride.fit"),
        (Format::Tcx, "my-ride.tcx"),
        (Format::Csv, "my-ride.csv"),
    ] {
        let destination = dir.path().join(name);
        let written = write_export(&model, format, &destination).expect("the export writes");
        let expected = export(&model, format).expect("the format renders");

        assert_eq!(written.file_name, name, "the file's own name");
        assert_eq!(written.byte_count, expected.len() as u64);
        assert_eq!(
            written.place,
            destination.to_str().expect("a UTF-8 temp path"),
            "place is the full path the athlete chose"
        );
        assert_eq!(
            fs::read(&destination).expect("the file exists"),
            expected,
            "the file on disk is the rendered export of the model"
        );
        assert!(written.byte_count > 0, "sizes > 0");
    }

    // Every write was a temp file beside the destination that was renamed
    // over the target: only the three targets remain, no temp file is left.
    assert_eq!(dir.entries(), ["my-ride.csv", "my-ride.fit", "my-ride.tcx"]);
}

#[test]
fn a_re_export_overwrites_the_same_path_atomically() {
    let dir = TempDir::new("overwrite");
    let destination = dir.path().join("renamed-by-athlete.fit");

    let first = write_export_file(&destination, b"first export").expect("the first write");
    assert_eq!(first.byte_count, 12);
    assert_eq!(fs::read(&destination).unwrap(), b"first export");

    // A second export to the same path replaces it whole (one rename) and
    // leaves no temp file behind.
    let second =
        write_export_file(&destination, b"a longer second export").expect("the second write");
    assert_eq!(second.byte_count, 22);
    assert_eq!(second.file_name, "renamed-by-athlete.fit");
    assert_eq!(fs::read(&destination).unwrap(), b"a longer second export");
    assert_eq!(dir.entries(), ["renamed-by-athlete.fit"]);

    // The model-based entry point overwrites the same way.
    let model = model();
    let csv = dir.path().join("same-path.out");
    write_export(&model, Format::Csv, &csv).unwrap();
    let csv_bytes = fs::read(&csv).unwrap();
    write_export(&model, Format::Csv, &csv).unwrap();
    assert_eq!(fs::read(&csv).unwrap(), csv_bytes, "identical re-export");
    assert_eq!(dir.entries(), ["renamed-by-athlete.fit", "same-path.out"]);
}

#[cfg(unix)]
#[test]
fn an_unwritable_destination_directory_is_refused_and_leaves_nothing_behind() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new("readonly");
    let destination = dir.path().join("out.fit");

    // A previous export at the path stays whole when a later write fails.
    write_export_file(&destination, b"the earlier export").unwrap();

    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555)).unwrap();
    let failed = write_export(&model(), Format::Fit, &destination)
        .expect_err("a read-only directory refuses the write");
    assert!(
        matches!(failed, PortError::ExportWrite(_)),
        "the failure names the export write: {failed:?}"
    );
    assert!(
        failed.is_permanent(),
        "the same destination cannot succeed on a retry"
    );
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(
        fs::read(&destination).unwrap(),
        b"the earlier export",
        "the previous export is untouched by the failed write"
    );
    assert_eq!(
        dir.entries(),
        ["out.fit"],
        "no temp file and no partial file is left behind"
    );
}

#[test]
fn a_missing_directory_an_empty_path_and_a_directory_target_are_refused() {
    let dir = TempDir::new("refusals");

    let missing = write_export(
        &model(),
        Format::Fit,
        &dir.path().join("missing").join("out.fit"),
    )
    .expect_err("a missing directory refuses the write");
    assert!(matches!(missing, PortError::ExportWrite(_)));
    assert!(missing.is_permanent());
    assert_eq!(
        dir.entries(),
        Vec::<String>::new(),
        "nothing was created for the missing directory"
    );

    let empty_path = write_export_file(Path::new(""), b"x").expect_err("an empty path is refused");
    assert!(matches!(empty_path, PortError::ExportWrite(_)));
    assert!(empty_path.is_permanent());

    let target_is_dir = write_export_file(dir.path(), b"x").expect_err("a directory is refused");
    assert!(matches!(target_is_dir, PortError::ExportWrite(_)));
    assert_eq!(dir.entries(), Vec::<String>::new());
}
