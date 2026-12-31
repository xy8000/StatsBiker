//! The `sb-sync` runtime of the shell (BE-62, issue 518): the dedicated sync
//! runner thread with its wake signal, the sync engine thread and its shared
//! keystore and upload handles, and the use cases the engine runs off the
//! session lane. The lane (`service.rs`) holds the handles and calls into
//! this module; every blocking HTTP pass lives on the engine thread here.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use sb_adapter_store::{SqliteStore, TemplateFolder};
use sb_app::{
    AppError, ImportRunReport, RemoteCheckPorts, RunCredential, RunStop, SyncRunPorts,
    check_remote_rides, upload_finalised_ride,
};
use sb_domain::remote_check_due;
use sb_ipc::{
    ErrorDto, StatusExtras, SyncProbeDto, SyncStatusDto, sync_probe_dto, sync_status_dto,
};
use sb_ports::{
    ClockPort, KeystoreAvailability, PortError, Secret, SecretPort, SyncDestination, SyncQueuePort,
    SyncRemoteCheckPort, SyncSwitchKind, SyncSwitchesPort, UploadPort, UploadReport,
};

use crate::service::{
    SYNC_DESTINATION, SYNC_WAIT_CAP, SyncRunKind, finish_thread, message_error,
    parse_sync_destination, poisoned, port_error, to_error,
};
use crate::wire::SyncUploads;

/// The wake signal of the `sb-sync` runner (BE-62): the lane wakes it after
/// `finish_ride` enqueued a ride, after `set_sync_switch` and after
/// `set_credential`; the runner sleeps on `wait` for at most the next due
/// instant (capped at [`SYNC_WAIT_CAP`]).
pub(super) struct SyncSignal {
    signalled: Mutex<bool>,
    condvar: Condvar,
}

impl SyncSignal {
    pub(super) fn new() -> Self {
        Self {
            signalled: Mutex::new(false),
            condvar: Condvar::new(),
        }
    }

    /// Ask the runner to run a pass at its next loop step (never lost: the
    /// flag is checked before the wait).
    pub(super) fn wake(&self) {
        *self.signalled.lock().unwrap_or_else(poisoned) = true;
        self.condvar.notify_all();
    }

    /// Wait up to `wait` for a wake; answers whether one was signalled.
    fn wait(&self, wait: Duration) -> bool {
        let mut guard = self.signalled.lock().unwrap_or_else(poisoned);
        if !*guard {
            let (next, _) = self
                .condvar
                .wait_timeout(guard, wait)
                .unwrap_or_else(poisoned);
            guard = next;
        }
        let was = *guard;
        *guard = false;
        was
    }
}

/// The handle of the running `sb-sync` runner thread plus its stop flag.
struct SyncHandle {
    stop: Arc<AtomicBool>,
    wake: Arc<SyncSignal>,
    handle: JoinHandle<()>,
    done: Receiver<()>,
}

/// The dedicated sync runner thread (BE-62): it lives beside the 1 Hz tick
/// (never inside it), waits on a bounded timeout to the next due instant and
/// runs the automatic pass on the sync engine (issue 518 — never on the
/// session lane). `Shell::open` starts it; tests built through `from_runtime`
/// drive `sync_tick` or start it explicitly.
pub(super) struct SyncRunner {
    engine: Arc<SyncEngine>,
    signal: Arc<SyncSignal>,
    current: Mutex<Option<SyncHandle>>,
}

/// How long shutdown waits for the `sb-sync` thread before detaching it.
const SYNC_SHUTDOWN_GRACE: Duration = Duration::from_millis(1_000);

/// The `sb-sync` runner thread's wake flag, readable by tests (issue 692).
#[cfg(test)]
impl SyncRunner {
    pub(super) fn signal_is_woken(&self) -> bool {
        *self
            .signal
            .signalled
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    pub(super) fn clear_signal(&self) {
        *self
            .signal
            .signalled
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = false;
    }
}

impl SyncRunner {
    pub(super) fn new(engine: Arc<SyncEngine>, signal: Arc<SyncSignal>) -> Self {
        Self {
            engine,
            signal,
            current: Mutex::new(None),
        }
    }

    pub(super) fn start(&self) {
        if let Some(previous) = self.current.lock().unwrap_or_else(poisoned).take() {
            stop_sync(previous, SYNC_SHUTDOWN_GRACE);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stop_in_thread = Arc::clone(&stop);
        let engine = Arc::clone(&self.engine);
        let signal = Arc::clone(&self.signal);
        let (done_tx, done_rx) = mpsc::channel();
        let handle = std::thread::Builder::new()
            .name("sb-sync".into())
            .spawn(move || sync_loop(engine, signal, stop_in_thread, done_tx))
            .expect("the shell spawns its sb-sync runner thread");
        *self.current.lock().unwrap_or_else(poisoned) = Some(SyncHandle {
            stop,
            wake: Arc::clone(&self.signal),
            handle,
            done: done_rx,
        });
    }

    /// Wake the `sb-sync` runner (the shell calls this after a remote delete
    /// removed a ride's queue and state rows).
    pub(super) fn wake(&self) {
        self.signal.wake();
    }

    pub(super) fn is_running(&self) -> bool {
        self.current
            .lock()
            .unwrap_or_else(poisoned)
            .as_ref()
            .is_some_and(|handle| !handle.handle.is_finished())
    }

    pub(super) fn shutdown(&self) {
        if let Some(handle) = self.current.lock().unwrap_or_else(poisoned).take() {
            stop_sync(handle, SYNC_SHUTDOWN_GRACE);
        }
    }
}

impl Drop for SyncRunner {
    fn drop(&mut self) {
        let handle = self.current.get_mut().unwrap_or_else(poisoned).take();
        if let Some(handle) = handle {
            stop_sync(handle, SYNC_SHUTDOWN_GRACE);
        }
    }
}

/// Signal the `sb-sync` runner to stop and wait at most `grace`; past the
/// grace the thread is detached so closing the window never hangs.
fn stop_sync(handle: SyncHandle, grace: Duration) {
    handle.stop.store(true, Ordering::SeqCst);
    handle.wake.wake();
    let SyncHandle {
        handle: thread,
        done,
        ..
    } = handle;
    match done.recv_timeout(grace) {
        Ok(()) => {
            let _ = thread.join();
        }
        Err(_) => {
            eprintln!("StatsBiker: sb-sync did not stop within {grace:?}; detaching it");
            drop(thread);
        }
    }
}

/// The `sb-sync` loop (BE-62): read the wait to the next due instant, sleep
/// on the wake signal for at most that wait, then run one automatic pass on
/// the sync engine (issue 518 — the pass's HTTP calls never hold the session
/// lane). A zero wait runs at once (a queued ride is due now); a wake shortens
/// the sleep, never a pass in progress on the engine.
fn sync_loop(
    engine: Arc<SyncEngine>,
    signal: Arc<SyncSignal>,
    stop: Arc<AtomicBool>,
    done_tx: Sender<()>,
) {
    loop {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let Ok(wait) = engine.call(SyncState::sync_runner_wait) else {
            break;
        };
        if stop.load(Ordering::SeqCst) {
            break;
        }
        if !wait.is_zero() {
            signal.wait(wait);
        }
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let _ = engine.call(SyncState::sync_runner_tick);
    }
    let _ = done_tx.send(());
}

/// The keystore handle shared by the session lane and the sync engine (issue
/// 518): the lane stores and deletes the credential on the athlete's command,
/// the sync engine reads it for a request. It wraps the runtime's original
/// port, so every existing `runtime.secrets` call stays unchanged; the mutex
/// is held for the short keystore call only, never across a request.
#[derive(Clone)]
pub(super) struct SharedSecrets(Arc<Mutex<Box<dyn SecretPort + Send>>>);

impl SharedSecrets {
    pub(super) fn new(inner: Box<dyn SecretPort + Send>) -> Self {
        Self(Arc::new(Mutex::new(inner)))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Box<dyn SecretPort + Send>> {
        self.0.lock().unwrap_or_else(poisoned)
    }
}

impl SecretPort for SharedSecrets {
    fn availability(&self) -> KeystoreAvailability {
        self.lock().availability()
    }

    fn store(&mut self, reference: &str, secret: &Secret) -> Result<(), PortError> {
        self.lock().store(reference, secret)
    }

    fn read(&self, reference: &str) -> Result<Option<Secret>, PortError> {
        self.lock().read(reference)
    }

    fn delete(&mut self, reference: &str) -> Result<(), PortError> {
        self.lock().delete(reference)
    }
}

/// The upload-port seam shared with the sync engine (BE-75, PLT-05, D-V4-15):
/// `None` in production, where every upload path builds the destination's
/// client at the sync state's base URL; `Some(double)` when the shell was
/// built through [`Shell::from_runtime_with_upload`], so the one boxed double
/// is reached from the engine thread.
pub(super) struct SharedUpload(Mutex<Option<Box<dyn UploadPort + Send>>>);

impl SharedUpload {
    pub(super) fn new(port: Option<Box<dyn UploadPort + Send>>) -> Self {
        Self(Mutex::new(port))
    }

    /// Run `call` with the injected double for the `intervals` destination
    /// when the shell carries one, else with the destination's real client
    /// (`SyncUploads::port`, one `UploadPort` per destination, BE-80).
    fn with<T>(
        &self,
        injected: bool,
        real: &dyn UploadPort,
        call: impl FnOnce(&dyn UploadPort) -> T,
    ) -> T {
        let guard = self.0.lock().unwrap_or_else(poisoned);
        let port: &dyn UploadPort = match (injected, guard.as_deref()) {
            (true, Some(double)) => double,
            _ => real,
        };
        call(port)
    }
}

/// Everything the sync passes read and write, owned by the sync engine thread
/// (issue 518): its own two WAL connections to the one database (the ride
/// log/settings reads and the sync queue writes), the shared keystore and
/// upload seam, the clock, the destination base URL and the runner's wake
/// signal.
///
/// The session lane keeps its own `sync_store` connection for the fast,
/// request-free sync surface (`sync_status`, switches, credentials, the queue
/// enqueue of `finish_ride`, conflict decisions): only the blocking passes
/// moved here, off the lane the boot reads wait on.
pub(super) struct SyncState {
    pub(super) log: SqliteStore,
    pub(super) sync_store: SqliteStore,
    pub(super) clock: Arc<dyn ClockPort + Send + Sync>,
    pub(super) upload_base_url: String,
    pub(super) secrets: SharedSecrets,
    pub(super) upload: Arc<SharedUpload>,
    pub(super) sync_signal: Arc<SyncSignal>,
}

/// The `upload`/`switch` status view helpers shared by the lane's
/// request-free reads and the sync engine's answers (one implementation).
fn field_mapping_of_store(
    sync_store: &mut SqliteStore,
    destination: SyncDestination,
) -> Result<sb_app::FieldMapping, ErrorDto> {
    sb_app::FieldMappingSettings::new(sync_store)
        .field_mapping(destination)
        .map_err(|error| to_error(&error))
}

pub(super) fn athlete_value_state_of(
    log: &SqliteStore,
    sync_store: &SqliteStore,
) -> Result<sb_app::AthleteValueState, ErrorDto> {
    sb_app::athlete_value_state(log, log, sync_store, sb_app::ATHLETE_VALUE_DESTINATION)
        .map_err(|error| to_error(&error))
}

fn garmin_import_state_of(
    sync_store: &SqliteStore,
    secrets: &dyn SecretPort,
) -> Result<sb_app::GarminImportView, ErrorDto> {
    sb_app::garmin_import_state(sync_store, secrets, sync_store).map_err(|error| to_error(&error))
}

pub(super) fn sync_status_of(
    log: &SqliteStore,
    sync_store: &mut SqliteStore,
    secrets: &dyn SecretPort,
) -> Result<SyncStatusDto, ErrorDto> {
    let mapping = field_mapping_of_store(sync_store, SyncDestination::Strava)?;
    let values = athlete_value_state_of(log, sync_store)?;
    let garmin = garmin_import_state_of(sync_store, secrets)?;
    let view = sb_app::sync_status(sync_status_ports(log, sync_store, secrets))
        .map_err(|error| to_error(&error))?;
    let extras = StatusExtras {
        field_mapping: Some(&mapping),
        athlete_values: Some(&values),
        garmin_import: Some(&garmin),
    };
    Ok(sync_status_dto(&view, &extras))
}

/// The read-only ports of the sync surface (BE-62, BE-80; CLU-20/CLU-21 for
/// the link state) over the shell's stores: the sync store carries the
/// switches, the queue, the credential records, the link records and the
/// trust list, the ride log is the log connection. Both connections open the
/// one database file.
pub(super) fn sync_status_ports<'a>(
    log: &'a SqliteStore,
    sync_store: &'a SqliteStore,
    secrets: &'a dyn SecretPort,
) -> sb_app::SyncStatusPorts<'a> {
    sb_app::SyncStatusPorts {
        switches: sync_store,
        queue: sync_store,
        records: sync_store,
        secrets,
        log,
        links: sync_store,
        trust: sync_store,
    }
}

/// This device's cluster id (`cluster_self`), or `None` on a store that never
/// opened the cluster (plan §10.6 point 4: the identity exists after
/// `ensure_device_identity`). A store without one holds no link records at
/// all, so the pre-cluster sync rules stand there.
pub(super) fn own_device_id(store: &SqliteStore) -> Option<String> {
    use sb_ports::ClusterTrustStorePort;
    ClusterTrustStorePort::self_identity(store)
        .ok()
        .flatten()
        .map(|device| device.id)
}

/// Whether this device holds `destination`'s link (plan §10.6 point 3,
/// §10.7): the stored link record names this device **and** the credential
/// record exists. Read-only; a store with no cluster identity keeps the
/// pre-cluster rule and reads `true`.
pub(super) fn holds_link(store: &SqliteStore, destination: SyncDestination) -> bool {
    let own = own_device_id(store);
    sb_app::link_owner_or_refuse(destination, own.as_deref(), store, store).unwrap_or(false)
}

impl SyncState {
    fn destination_base_url(&self, destination: SyncDestination) -> String {
        crate::wire::destination_base_url(&self.upload_base_url, destination)
    }

    fn uploads(&self) -> SyncUploads {
        SyncUploads::for_base(&self.upload_base_url)
    }

    fn data_dir(&self) -> Result<PathBuf, ErrorDto> {
        self.log
            .data_dir()
            .map(Path::to_path_buf)
            .ok_or_else(|| message_error("the open store has no data directory"))
    }

    /// The one-shot upload seam (BE-57, SYNC-01, SYNC-03), on the sync engine
    /// (issue 518): build the upload client at the upload base URL, render the
    /// stored ride's FIT through the export adapter and call BE-56's
    /// `upload_finalised_ride` use case — switches, ride gate, `external_id`,
    /// bytes and outcome mapping all live in that use case. The store is the
    /// ride log, the history and the switch port at once. One call is one
    /// attempt: no queue, no state, no retry. A switch-off refusal is the
    /// non-retryable `ErrorDto` and makes zero requests.
    pub(super) fn upload_ride_once(
        &mut self,
        ride_id: &str,
        api_key: &Secret,
    ) -> Result<UploadReport, ErrorDto> {
        let uploads = self.uploads();
        let files = sb_adapter_export::RideFiles::new();
        // BE-75, PLT-05: the injected port double when the shell carries one.
        let Some(intervals) = uploads.port(SYNC_DESTINATION) else {
            return Err(to_error(&AppError::Port(sb_ports::PortError::Unavailable(
                "the intervals destination has an upload client",
            ))));
        };
        let SyncState { log, upload, .. } = self;
        upload
            .with(true, intervals, |port| {
                upload_finalised_ride(
                    SYNC_DESTINATION,
                    &*log,
                    &*log,
                    &*log,
                    &*log,
                    &files,
                    port,
                    ride_id,
                    api_key,
                )
            })
            .map_err(|error| to_error(&error))
    }

    /// `delete_ride` with a requested remote delete (SYNC-13, Q48 = c, issue
    /// 417): runs on the sync engine thread (issue 518) because the delete
    /// call is blocking HTTP. One `RemoteDeletePort` call per requested
    /// destination (Intervals.icu only, the port is wired at the runtime's
    /// upload base URL), one audit row each, and the local tombstone delete
    /// only when every remote delete succeeded. An empty `remote` list never
    /// reaches this path — the lane's `delete_ride` makes zero remote calls.
    pub(super) fn delete_ride_with_remote(
        &mut self,
        ride_id: &str,
        confirmed: bool,
        remote: &[String],
    ) -> Result<sb_app::RideWithRemoteDeletion, ErrorDto> {
        let client = sb_adapter_sync::IntervalsUpload::new(
            self.destination_base_url(SyncDestination::Intervals),
        );
        let Self {
            log,
            sync_store,
            secrets,
            clock,
            ..
        } = self;
        let ports = sb_app::RemoteDeletePorts {
            store: &mut *sync_store,
            switches: &*log,
            records: &*log,
            secrets: &*secrets,
            remote_delete: &client,
        };
        sb_app::delete_ride_with_remote(ports, clock.as_ref(), ride_id, confirmed, remote)
            .map_err(|error| to_error(&error))
    }

    /// `delete_rides { rideIds, confirmed, remote? }` (DATA-09, SYNC-13, issue
    /// 419), on the sync engine thread (issue 518): the confirmed batch delete
    /// over the same store, switches, credential record, keystore and
    /// Intervals.icu client (the runtime's upload base URL) as
    /// [`SyncState::delete_ride_with_remote`]. One failing ride is a `failed`
    /// entry of the answer and never aborts the other rides.
    pub(super) fn delete_rides(
        &mut self,
        ride_ids: &[String],
        confirmed: bool,
        remote: &[String],
    ) -> Result<sb_app::BatchDeleteOutcome, ErrorDto> {
        let client = sb_adapter_sync::IntervalsUpload::new(
            self.destination_base_url(SyncDestination::Intervals),
        );
        let Self {
            log,
            sync_store,
            secrets,
            clock,
            ..
        } = self;
        let ports = sb_app::RemoteDeletePorts {
            store: &mut *sync_store,
            switches: &*log,
            records: &*log,
            secrets: &*secrets,
            remote_delete: &client,
        };
        sb_app::delete_rides(ports, clock.as_ref(), ride_ids, confirmed, remote)
            .map_err(|error| to_error(&error))
    }

    /// The Garmin Connect import run (BE-83, SYNC-10) over the engine's own
    /// store connections, keystore and the `GarminConnect` client pointed at
    /// the Garmin destination's base URL: one run of `sb_app::run_import`
    /// against the pull-only destination, on the sync engine (issue 518).
    pub(super) fn import_now(&mut self) -> Result<ImportRunReport, ErrorDto> {
        let now_ms = self.clock.epoch_millis() as i64;
        // Plan §10.6 point 3: the gate before the request (a device that does
        // not hold the link releases the displacement and reads no credential).
        self.link_owner_or_refuse(SyncDestination::Garmin)?;
        let source =
            sb_adapter_sync::GarminConnect::new(self.destination_base_url(SyncDestination::Garmin));
        let mut records = self.sync_store.reopen().map_err(port_error)?;
        let mut audit = self.sync_store.reopen().map_err(port_error)?;
        let mut log = self.log.reopen().map_err(port_error)?;
        let mut ports = sb_app::ImportRunPorts {
            switches: &self.log,
            records: &mut records,
            secrets: &self.secrets,
            source: &source,
            audit: &mut audit,
            log: &mut log,
        };
        sb_app::run_import(&mut ports, now_ms).map_err(|error| to_error(&error))
    }

    /// The Intervals.icu structured-workout import run (BE-86, SYNC-17) over
    /// the engine's store connections, keystore, the template folder
    /// (`<data-dir>/workouts/`, which carries the import provenance in each
    /// imported template's file) and the `IntervalsUpload` client pointed at
    /// the intervals destination's base URL. The library reload that shows
    /// the imported templates stays on the session lane (`import_workouts_now`).
    pub(super) fn import_workouts_now(&mut self) -> Result<sb_app::WorkoutImportRun, ErrorDto> {
        let now_ms = self.clock.epoch_millis() as i64;
        // Plan §10.6 point 3: the gate before the request (a device that does
        // not hold the link releases the displacement and reads no credential).
        self.link_owner_or_refuse(SyncDestination::Intervals)?;
        let data_dir = self.data_dir()?;
        let source = sb_adapter_sync::IntervalsUpload::new(
            self.destination_base_url(SyncDestination::Intervals),
        );
        let folder = TemplateFolder::open_in_data_dir(&data_dir, &self.log).map_err(port_error)?;
        let mut records = self.sync_store.reopen().map_err(port_error)?;
        let mut audit = self.sync_store.reopen().map_err(port_error)?;
        let mut ports = sb_app::WorkoutImportPorts {
            switches: &self.log,
            records: &mut records,
            secrets: &self.secrets,
            source: &source,
            library: &folder,
            audit: &mut audit,
        };
        sb_app::run_workout_import(&mut ports, now_ms).map_err(|error| to_error(&error))
    }

    /// The athlete-value sync (BE-84, SYNC-15, NFR-45), on the sync engine
    /// (issue 518): one run of `sb_app::sync_athlete_values` over the engine's
    /// stores, keystore and the `IntervalsUpload` client pointed at the
    /// intervals destination's base URL. The run reads the direction and the
    /// destination's `metadata` switch first (off or switch off → zero
    /// requests), then the credential record and the keystore key. A remote
    /// value only ever arrives as a proposal: the stored FTP is read and never
    /// written by this call.
    pub(super) fn sync_athlete_values(&mut self) -> Result<sb_app::ValueSyncReport, ErrorDto> {
        let now_ms = self.clock.epoch_millis() as i64;
        // Plan §10.6 point 3: the gate before the request. A device that does
        // not hold the link releases the displacement here (key first, then
        // the credential row, then the queue rows), so the run below reads no
        // credential and answers its own no-credential stop with zero
        // requests.
        self.link_owner_or_refuse(sb_app::ATHLETE_VALUE_DESTINATION)?;
        let client = sb_adapter_sync::IntervalsUpload::new(
            self.destination_base_url(SyncDestination::Intervals),
        );
        let mut values_store = self.sync_store.reopen().map_err(port_error)?;
        let mut ports = sb_app::ValueSyncPorts {
            switches: &self.log,
            records: &mut self.sync_store,
            values: &mut values_store,
            settings: &self.log,
            secrets: &self.secrets,
            client: &client,
        };
        sb_app::sync_athlete_values(&mut ports, sb_app::ATHLETE_VALUE_DESTINATION, now_ms)
            .map_err(|error| to_error(&error))
    }

    fn athlete_value_state(&mut self) -> Result<sb_app::AthleteValueState, ErrorDto> {
        athlete_value_state_of(&self.log, &self.sync_store)
    }

    fn garmin_import_state(&mut self) -> Result<sb_app::GarminImportView, ErrorDto> {
        garmin_import_state_of(&self.sync_store, &self.secrets)
    }

    pub(super) fn sync_status(&mut self) -> Result<SyncStatusDto, ErrorDto> {
        sync_status_of(&self.log, &mut self.sync_store, &self.secrets)
    }

    /// `probe_credential { destination }` (Operator finding V17-3,
    /// 2026-12-25; #455), on the sync engine (issue 518): one lightweight
    /// authenticated read of `destination` with its stored key — Intervals.icu's
    /// athlete read, Strava's `GET /api/v3/athlete` bearer check, Garmin
    /// Connect's Personal API key token exchange. No ride is uploaded and no
    /// state is written except `destination`'s `rejected` credential word on a
    /// 401/403 (`sb_app::probe_credential_for`). Answers the status read right
    /// after the probe, the outcome word (`accepted`, `rejected`, `failed`),
    /// the HTTP status and the redacted reason — never the key.
    pub(super) fn probe_credential(&mut self, destination: &str) -> Result<SyncProbeDto, ErrorDto> {
        let destination = parse_sync_destination(destination)?;
        let view = {
            let base_url = self.destination_base_url(destination);
            match destination {
                SyncDestination::Intervals => {
                    let probe = sb_adapter_sync::IntervalsUpload::new(base_url);
                    let ports = sb_app::CredentialProbePorts {
                        records: &mut self.sync_store,
                        secrets: &self.secrets,
                        probe: &probe,
                    };
                    sb_app::probe_credential_for(destination, ports)
                        .map_err(|error| to_error(&error))?
                }
                SyncDestination::Strava => {
                    let probe = sb_adapter_sync::StravaUpload::new(base_url);
                    let ports = sb_app::CredentialProbePorts {
                        records: &mut self.sync_store,
                        secrets: &self.secrets,
                        probe: &probe,
                    };
                    sb_app::probe_credential_for(destination, ports)
                        .map_err(|error| to_error(&error))?
                }
                SyncDestination::Garmin => {
                    let probe = sb_adapter_sync::GarminConnect::new(base_url);
                    let ports = sb_app::CredentialProbePorts {
                        records: &mut self.sync_store,
                        secrets: &self.secrets,
                        probe: &probe,
                    };
                    sb_app::probe_credential_for(destination, ports)
                        .map_err(|error| to_error(&error))?
                }
            }
        };
        let mapping = field_mapping_of_store(&mut self.sync_store, SyncDestination::Strava)?;
        let values = self.athlete_value_state()?;
        let garmin = self.garmin_import_state()?;
        let status = sb_app::sync_status(sync_status_ports(
            &self.log,
            &self.sync_store,
            &self.secrets,
        ))
        .map_err(|error| to_error(&error))?;
        let extras = StatusExtras {
            field_mapping: Some(&mapping),
            athlete_values: Some(&values),
            garmin_import: Some(&garmin),
        };
        Ok(sync_probe_dto(&view, &status, &extras))
    }

    /// `sync_now {}` (BE-62, SYNC-06, SYNC-07), on the sync engine (issue
    /// 518): attempt every queued ride of the destination at once regardless
    /// of its wait, with actor `manual` on the audit rows. The switch (Q51 =
    /// a) and the credential rules still hold. A 401/403 persists the rejected
    /// credential word. Answers the status after the run.
    pub(super) fn sync_now(&mut self) -> Result<SyncStatusDto, ErrorDto> {
        let now_ms = self.clock.epoch_millis() as i64;
        self.run_sync(now_ms, SyncRunKind::All)?;
        self.sync_status()
    }

    /// `repair_ride { rideId }` (BE-64, SYNC-08), on the sync engine (issue
    /// 518): the manual re-sync and repair of one ride at the destination.
    /// `sb_app::repair` gates the ride (an unknown, unfinished or tombstoned
    /// ride is the non-retryable `RideNotFound`; a merged duplicate
    /// `RideMerged`), resets the backoff (`attempts = 0`, no wait), queues a
    /// never-uploaded finalised ride, appends one audit row with actor
    /// `manual` and attempts the upload at once from the stored record — the
    /// same `external_id` on every repair, so a repeat answers all-dups and
    /// leaves one remote activity, and a ride after a `remoteMissing` conflict
    /// records its new remote id. Answers the status after.
    pub(super) fn repair_ride(&mut self, ride_id: &str) -> Result<SyncStatusDto, ErrorDto> {
        let now_ms = self.clock.epoch_millis() as i64;
        self.run_sync(now_ms, SyncRunKind::Repair(ride_id))?;
        self.sync_signal.wake();
        self.sync_status()
    }

    /// The credential for one run of `destination` (BE-60's [`RunCredential`]):
    /// the stored state word checked against the keystore (BE-61's
    /// `credential_state_for`), so a restored record without its key reads
    /// `none` (D-V4-12).
    fn sync_credential_for_run(
        &self,
        destination: SyncDestination,
    ) -> Result<RunCredential, AppError> {
        let view = sb_app::credential_state_for(destination, &self.sync_store, &self.secrets)?;
        Ok(RunCredential::new(view.state))
    }

    /// The gate before every request to `destination` (plan §10.6 points 3
    /// and 4, §10.7): `true` answers that this device holds the destination's
    /// link — the record names it and the credential record exists — and the
    /// request paths may run.
    ///
    /// A refused gate heals the displacement first: the start-up reconcile
    /// runs again (keystore key first, then the credential row, then the
    /// queue rows; idempotent), so no later read can find a key or a queue
    /// row of a link that names another device — and a runner that asks again
    /// reads no credential and sends nothing.
    fn link_owner_or_refuse(&mut self, destination: SyncDestination) -> Result<bool, ErrorDto> {
        if holds_link(&self.sync_store, destination) {
            return Ok(true);
        }
        if let Some(own) = own_device_id(&self.sync_store) {
            let mut store = self.sync_store.reopen().map_err(port_error)?;
            sb_app::reconcile_link_ownership(&own, &mut store, &mut self.secrets)
                .map_err(|error| to_error(&error))?;
        }
        Ok(false)
    }

    /// One sync run over the destinations' ports (BE-62, BE-80), on the sync
    /// engine (issue 518): the switch and credential prelude and the outcome
    /// mapping are BE-60's use cases; this wires the ports the engine holds
    /// (the store connections, the keystore, the ride log, the FIT renderer
    /// and the per-destination upload client, [`SyncUploads`]: one
    /// `UploadPort` per destination) and persists the rejected credential word
    /// of the destination that answered 401/403 (BE-61).
    ///
    /// The automatic due run and `sync_now` run every destination of
    /// [`SyncDestination::ALL`] (SYNC-11): each destination reads its own
    /// switches row and its own credential under `statsbiker.sync.<destination>`
    /// and uploads through its own adapter; a destination whose `ride upload`
    /// switch is off makes no request. `repair_ride` is the Intervals.icu
    /// command of the RC-11 contract and repairs that one destination's ride.
    ///
    /// After the automatic due run and on `sync_now` — and only there, never
    /// after a ride's repair — the destination's remote-check cadence runs
    /// ([`Self::run_remote_check_if_due`], BE-65 follow-up).
    pub(super) fn run_sync(&mut self, now_ms: i64, kind: SyncRunKind<'_>) -> Result<(), ErrorDto> {
        let runs_cadence = !matches!(kind, SyncRunKind::Repair(_));
        let destinations: &[SyncDestination] = match kind {
            SyncRunKind::Repair(_) => &[SYNC_DESTINATION],
            SyncRunKind::Due | SyncRunKind::All => &SyncDestination::ALL,
        };
        for &destination in destinations {
            // CLU-20/CLU-21, plan §10.6 point 3, §10.7: only the device that
            // holds the destination's link and its credential record sends a
            // request; a displaced device releases its key, credential row and
            // queue rows here and skips the destination.
            if !self.link_owner_or_refuse(destination)? {
                continue;
            }
            let mut credential = self
                .sync_credential_for_run(destination)
                .map_err(|error| to_error(&error))?;
            let report = {
                let uploads = self.uploads();
                let port: &dyn UploadPort = match destination {
                    // BE-83: the pull-only Garmin source uploads nothing and
                    // has no upload client — the upload run skips it.
                    SyncDestination::Garmin => continue,
                    destination => {
                        let Some(port) = uploads.port(destination) else {
                            continue;
                        };
                        port
                    }
                };
                let files = sb_adapter_export::RideFiles::new();
                let SyncState {
                    log,
                    sync_store,
                    secrets,
                    upload,
                    ..
                } = self;
                upload
                    .with(destination == SyncDestination::Intervals, port, |port| {
                        let ports = SyncRunPorts {
                            destination,
                            switches: &*log,
                            field_mapping: &*log,
                            queue: &mut *sync_store,
                            secrets: &*secrets,
                            log: &*log,
                            history: &*log,
                            file: &files,
                            upload: port,
                        };
                        match kind {
                            SyncRunKind::Due => sb_app::run_due(ports, &mut credential, now_ms),
                            SyncRunKind::All => sb_app::run_now(ports, &mut credential, now_ms),
                            SyncRunKind::Repair(ride) => {
                                sb_app::repair(ports, &mut credential, ride, now_ms)
                            }
                        }
                    })
                    .map_err(|error| to_error(&error))?
            };
            if report.stop == Some(RunStop::AuthRejected) {
                sb_app::mark_rejected_for(destination, &mut self.sync_store)
                    .map_err(|error| to_error(&error))?;
            }
        }
        if runs_cadence {
            self.run_remote_check_if_due(now_ms)?;
        }
        Ok(())
    }

    /// The remote check on the sync run's cadence (BE-65 follow-up, SYNC-05):
    /// after an automatic due run ([`sb_app::run_due`]) and on `sync_now`, the
    /// destination's `synced` rides are checked through
    /// [`sb_app::check_remote_rides`] when BE-65's cadence is due
    /// ([`remote_check_due`], `REMOTE_CHECK_INTERVAL_MS` = 1 h). The pass runs
    /// on the sync engine (issue 518): one GET per synced ride is exactly the
    /// blocking work that held the session lane at start.
    ///
    /// The last-checked instant is the destination's row of migration 25
    /// ([`SyncRemoteCheckPort`]); `None` — no pass yet — is due, so the first
    /// run checks. A pass the switch and credential prelude stopped (`ride
    /// upload` off, no usable credential, a rejected credential, an
    /// unavailable keystore) makes no request and records no instant, so the
    /// pass runs as soon as the destination is usable again; a due run with
    /// `ride upload` off makes no request at all. The pass itself writes one
    /// audit row per detected conflict with actor `automatic` and never
    /// rewrites a local record (BE-65). No wall clock is read: `now_ms` is the
    /// runtime clock's instant (a `ManualClock` in the tests).
    fn run_remote_check_if_due(&mut self, now_ms: i64) -> Result<(), ErrorDto> {
        let last_checked_at_ms = self
            .sync_store
            .remote_check_last_checked_at(SYNC_DESTINATION)
            .map_err(port_error)?;
        if !remote_check_due(last_checked_at_ms, now_ms) {
            return Ok(());
        }
        // Plan §10.6 point 3: the gate before the request — a device that
        // does not hold the link checks nothing and records no instant.
        if !self.link_owner_or_refuse(SYNC_DESTINATION)? {
            return Ok(());
        }
        let credential = self
            .sync_credential_for_run(SYNC_DESTINATION)
            .map_err(|error| to_error(&error))?;
        let report = {
            let upload = sb_adapter_sync::IntervalsUpload::new(
                self.destination_base_url(SyncDestination::Intervals),
            );
            let ports = RemoteCheckPorts {
                switches: &self.log,
                queue: &mut self.sync_store,
                secrets: &self.secrets,
                log: &self.log,
                remote: &upload,
            };
            check_remote_rides(ports, &credential, now_ms).map_err(|error| to_error(&error))?
        };
        if report.stop.is_none() {
            self.sync_store
                .record_remote_check(SYNC_DESTINATION, now_ms)
                .map_err(port_error)?;
        }
        Ok(())
    }

    /// The runner's wait until the next due attempt (BE-62, BE-80): zero when
    /// a row of any destination is due now, `min(instant − now,
    /// SYNC_WAIT_CAP)` for the earliest scheduled row, and the cap when
    /// nothing can run (every destination's switch off or without a usable
    /// credential, empty queues). A destination is runnable only with its own
    /// `ride upload` on and its own saved credential. Every instant comes from
    /// the runtime clock, so a `ManualClock` test sees the same arithmetic
    /// (NFR-14 shape). It runs on the sync engine thread (issue 518): the wait
    /// is a store read, never a request.
    fn sync_runner_wait(&mut self) -> Duration {
        let now_ms = self.clock.epoch_millis() as i64;
        let mut next: Option<i64> = None;
        for destination in SyncDestination::ALL {
            let Ok(switches) = self.sync_store.sync_switches(destination) else {
                continue;
            };
            if !switches.is_on(SyncSwitchKind::RideUpload) {
                continue;
            }
            let Ok(view) =
                sb_app::credential_state_for(destination, &self.sync_store, &self.secrets)
            else {
                continue;
            };
            if view.state != sb_domain::SyncCredentialState::Saved {
                continue;
            }
            let Ok(rows) = self.sync_store.queue_rows(destination) else {
                continue;
            };
            for row in rows {
                let instant = match row.state {
                    sb_domain::SyncState::Failed => row.next_attempt_at_ms,
                    _ => Some(row.next_attempt_at_ms.unwrap_or(now_ms)),
                };
                if let Some(instant) = instant {
                    next = Some(next.map_or(instant, |current| current.min(instant)));
                }
            }
        }
        let Some(next) = next else {
            return SYNC_WAIT_CAP;
        };
        let wait_ms = next.saturating_sub(now_ms).max(0);
        let wait = Duration::from_millis(u64::try_from(wait_ms).unwrap_or(u64::MAX));
        wait.min(SYNC_WAIT_CAP)
    }

    /// One automatic pass of the `sb-sync` runner thread at the runtime
    /// clock's instant (BE-62), on the sync engine; a failure is not carried
    /// into a command answer (the queue rows and the audit log hold the facts).
    fn sync_runner_tick(&mut self) {
        let now_ms = self.clock.epoch_millis() as i64;
        let _ = self.run_sync(now_ms, SyncRunKind::Due);
    }
}

type SyncJob = Box<dyn FnOnce(&mut SyncState) + Send>;

enum SyncMsg {
    Job(SyncJob),
    Shutdown,
}

/// The sync engine thread (issue 518, the F1 start hang): one thread owns the
/// [`SyncState`] and runs every sync, upload, import and credential-probe pass.
/// Those passes call the blocking HTTP clients (`ureq`, a 30 s whole-request
/// timeout each, one request per queued or synced ride) and ran on the session
/// lane before this: a due pass at start held every boot read behind it, and
/// `Retry` landed in the same wait. Here the lane never runs a request, so the
/// commands and the boot stay answerable while a pass waits on the network.
///
/// The `sb-sync` runner thread ([`SyncRunner`]) and the sync commands post a
/// job and wait for its answer on their own thread; the engine runs one job at
/// a time in arrival order.
pub(super) struct SyncEngine {
    tx: Mutex<Option<Sender<SyncMsg>>>,
    join: Mutex<Option<JoinHandle<()>>>,
    done: Mutex<Option<Receiver<()>>>,
}

impl SyncEngine {
    pub(super) fn start(state: SyncState) -> Self {
        let (tx, rx) = mpsc::channel::<SyncMsg>();
        let (done_tx, done_rx) = mpsc::channel();
        let join = std::thread::Builder::new()
            .name("sb-sync-work".into())
            .spawn(move || sync_engine_loop(rx, state, done_tx))
            .expect("the shell spawns its sync engine thread");
        Self {
            tx: Mutex::new(Some(tx)),
            join: Mutex::new(Some(join)),
            done: Mutex::new(Some(done_rx)),
        }
    }

    /// Post one job to the engine thread and wait for its answer (the caller
    /// is a command thread or the `sb-sync` runner, never the session lane).
    pub(super) fn call<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut SyncState) -> T + Send + 'static,
    ) -> Result<T, ErrorDto> {
        let (reply_tx, reply_rx) = mpsc::channel();
        let sent = {
            let guard = self.tx.lock().unwrap_or_else(poisoned);
            match guard.as_ref() {
                Some(tx) => tx
                    .send(SyncMsg::Job(Box::new(move |state| {
                        let _ = reply_tx.send(job(state));
                    })))
                    .is_ok(),
                None => false,
            }
        };
        if !sent {
            return Err(message_error("the sync engine is not running"));
        }
        reply_rx
            .recv()
            .map_err(|_| message_error("the sync engine stopped before it answered"))
    }

    pub(super) fn shutdown(&self) {
        let sender = self.tx.lock().unwrap_or_else(poisoned).take();
        if let Some(tx) = sender {
            let _ = tx.send(SyncMsg::Shutdown);
        }
        finish_thread(
            &self.join,
            &self.done,
            Duration::from_millis(1_000),
            "sb-sync-work",
        );
    }
}

impl Drop for SyncEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn sync_engine_loop(rx: Receiver<SyncMsg>, mut state: SyncState, done_tx: Sender<()>) {
    while let Ok(msg) = rx.recv() {
        match msg {
            SyncMsg::Job(job) => job(&mut state),
            SyncMsg::Shutdown => break,
        }
    }
    let _ = done_tx.send(());
}
