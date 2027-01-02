//! The composition root.
//!
//! One function, one place, and the only place in the product that names a
//! concrete adapter. Everything downstream takes a port, so this file is the
//! whole of "what is plugged in" and the checker's layer table is the reason it
//! cannot move elsewhere.
//!
//! Cargo features choose the trainer adapter, and exactly one is compiled in:
//!
//! * `sim` — `sb_adapter_sim::SimTrainer` (NFR-26, Q9 = a): the graph then
//!   carries neither `sb-adapter-ble` nor `btleplug`;
//! * `ble` — `sb_adapter_ble::BleTrainer`, the radio, carried into the adapter;
//! * neither — `NoTrainer`, which answers every call with `Unavailable`
//!   (PLT-12).

#[cfg(all(feature = "ble", feature = "sim"))]
compile_error!(
    "features `ble` and `sim` are mutually exclusive: the shell wires exactly one trainer adapter"
);

use std::path::Path;
use std::sync::Arc;

use sb_adapter_store::{SqliteStore, TemplateFolder};
use sb_app::{AppError, SessionSettings, WorkoutFlow, WorkoutLibrary};
use sb_ports::{
    AppExitPort, ClockPort, ClusterKeepAlivePort, DocumentWritePort, HostCapabilitiesPort,
    LiveNotificationPort, PortError, RideRecordingPort, ScreenAwakePort, SecretPort,
    SyncDestination, TrainerPort, UploadPort,
};
#[cfg(not(target_os = "android"))]
use sb_ports::{NotificationRole, RideNotification};

use crate::clock::SystemClock;
use crate::cluster::ClusterRuntime;

/// The production base URL of the upload destination (BE-57, D-V4-4): the
/// `Runtime::upload_base_url` default. Tests override the runtime field with
/// the loopback `sb_testkit::FakeIntervalsServer::base_url()`.
pub const DEFAULT_UPLOAD_BASE_URL: &str = sb_adapter_sync::upload::DEFAULT_BASE_URL;

/// The production base URL of the Strava upload destination (BE-80, SYNC-11):
/// [`Runtime::destination_base_url`] answers it for the `strava` destination
/// while `Runtime::upload_base_url` still carries the production Intervals.icu
/// default. A test overrides `upload_base_url` with the loopback fake server,
/// which answers both destinations' paths on its one port.
pub const DEFAULT_STRAVA_BASE_URL: &str = sb_adapter_sync::strava::DEFAULT_BASE_URL;

/// The production base URL of the pull-only Garmin Connect source (BE-83,
/// SYNC-10): [`Runtime::destination_base_url`] answers it for the `garmin`
/// destination. The Garmin client itself is wired by the import's own card
/// follow-up; this constant keeps the destination list complete.
pub const DEFAULT_GARMIN_BASE_URL: &str = sb_adapter_sync::garmin::DEFAULT_BASE_URL;

/// One upload port per destination, wired in the shell (BE-80, SYNC-11): the
/// Intervals.icu client and the Strava client, each pointed at its own base
/// URL ([`Runtime::destination_base_url`]). The sync run takes the port of the
/// destination it runs for; the composition root is still the only place that
/// names a concrete adapter.
pub struct SyncUploads {
    intervals: sb_adapter_sync::IntervalsUpload,
    strava: sb_adapter_sync::StravaUpload,
}

impl SyncUploads {
    /// Build the per-destination upload clients over the runtime's base URLs.
    pub fn for_runtime(runtime: &Runtime) -> Self {
        Self::for_base(&runtime.upload_base_url)
    }

    /// Build the clients over one upload base URL override (issue 518): the
    /// sync engine holds the URL, not the whole runtime, so it does not need
    /// the session state to build its clients.
    pub fn for_base(upload_base_url: &str) -> Self {
        Self {
            intervals: sb_adapter_sync::IntervalsUpload::new(destination_base_url(
                upload_base_url,
                SyncDestination::Intervals,
            )),
            strava: sb_adapter_sync::StravaUpload::new(destination_base_url(
                upload_base_url,
                SyncDestination::Strava,
            )),
        }
    }

    /// The upload client of `destination` (one `UploadPort` per outbound
    /// destination); `None` for the pull-only Garmin source (BE-83), which
    /// uploads nothing and has no upload client.
    pub fn port(&self, destination: SyncDestination) -> Option<&dyn UploadPort> {
        match destination {
            SyncDestination::Intervals => Some(&self.intervals),
            SyncDestination::Strava => Some(&self.strava),
            SyncDestination::Garmin => None,
        }
    }
}

/// The base URL of `destination` for one `upload_base_url` override: the
/// shared rule of [`Runtime::destination_base_url`] and the sync engine's own
/// clients (issue 518). The `intervals` destination posts to the override
/// itself; `strava` and the pull-only `garmin` source answer their production
/// hosts unless the override points at a test's loopback fake server (one
/// server answers every destination's paths on its port, as it does for
/// Strava).
pub(crate) fn destination_base_url(upload_base_url: &str, destination: SyncDestination) -> String {
    match destination {
        SyncDestination::Intervals => upload_base_url.to_owned(),
        SyncDestination::Strava => {
            if upload_base_url == DEFAULT_UPLOAD_BASE_URL {
                DEFAULT_STRAVA_BASE_URL.to_owned()
            } else {
                upload_base_url.to_owned()
            }
        }
        SyncDestination::Garmin => {
            if upload_base_url == DEFAULT_UPLOAD_BASE_URL {
                DEFAULT_GARMIN_BASE_URL.to_owned()
            } else {
                upload_base_url.to_owned()
            }
        }
    }
}

/// Everything a running shell needs. Deliberately owned, not borrowed: the
/// session borrows these for its lifetime and the shell lives longer.
///
/// The clock is an `Arc` behind the port so a test can keep a handle on an
/// advance-by-hand clock while the shell owns the same instance (BE-06, BE-08:
/// no wall clock in the flow tests).
pub struct Runtime {
    pub clock: Arc<dyn ClockPort + Send + Sync>,
    pub log: SqliteStore,
    pub trainer: Box<dyn TrainerPort + Send>,
    /// The host capability probe chosen beside the trainer (BE-47, PLT-12):
    /// `BleProbe` under `ble`, `SimProbe` under `sim`, `NoProbe` otherwise —
    /// on Android the Android probe (BE-94). The shell reads it per call;
    /// nothing is cached at boot.
    pub probe: Box<dyn HostCapabilitiesPort + Send>,
    /// The workout library the three-tap flow lists and chooses from. It is
    /// owned here so the shell is the one composition root that decides where
    /// templates come from: the folder `<data-dir>/workouts/`, loaded at
    /// [`wire`] time (WKT-01, WKT-24, BE-23).
    pub library: WorkoutLibrary,
    /// The base URL the upload client posts to (BE-57, D-V4-4): production
    /// [`DEFAULT_UPLOAD_BASE_URL`] (`https://intervals.icu`), a test overrides
    /// this field with the fake server's loopback URL before building the
    /// shell.
    pub upload_base_url: String,
    /// The OS keystore behind `SecretPort` (BE-62, BE-59, D-V4-5, BE-96,
    /// Q57 = b): the production `wire()` builds `KeyringSecrets` (the `sim`
    /// build `NoKeystore`, Android `AndroidSecrets`) and tests replace it with
    /// `sb_testkit::InMemorySecrets` (or an unavailable double) before
    /// building the shell.
    pub secrets: Box<dyn SecretPort + Send>,
}

impl Runtime {
    /// The base URL the upload client of `destination` posts to (BE-80,
    /// SYNC-11): the `intervals` destination posts to
    /// [`Runtime::upload_base_url`]; the `strava` destination posts to
    /// [`DEFAULT_STRAVA_BASE_URL`] in production and to the same loopback URL
    /// when a test points `upload_base_url` at the fake server (one fake
    /// server answers both paths on its port). No separate runtime field
    /// exists, so a test's one override wires every destination's client.
    pub fn destination_base_url(&self, destination: SyncDestination) -> String {
        destination_base_url(&self.upload_base_url, destination)
    }

    /// Borrow the runtime for one three-tap flow: list → choose → GO
    /// (PLT-15). The flow keeps its selection and running session on the
    /// caller's stack, so the shell can hold one per window/session without
    /// any adapter type crossing the application boundary.
    pub fn flow(&mut self, settings: SessionSettings) -> WorkoutFlow<'_> {
        let library = self.library.clone();
        WorkoutFlow::new(
            self.trainer.as_mut(),
            &mut self.log,
            self.clock.as_ref(),
            library,
            settings,
        )
    }
}

/// Build the graph. `data_dir` is the platform's application-data path; the
/// store adapter opens `<data_dir>/statsbiker.db` and has no opinion beyond it.
pub fn wire(data_dir: impl AsRef<Path>) -> Result<Runtime, PortError> {
    wire_with_stage(data_dir, &|_| {})
}

/// [`wire`] with the start-stage callback (#755): reports `data-dir-resolved`,
/// the store's own stages, `library-load` and `library-opened`. Stage words
/// only — no path, no SQL, no error text.
pub fn wire_with_stage(
    data_dir: impl AsRef<Path>,
    stage: &dyn Fn(&str),
) -> Result<Runtime, PortError> {
    let data_dir = data_dir.as_ref();
    stage("data-dir-resolved");
    // One database under the data dir holds the settings, the ride record and
    // the seeding marker (BE-01, BE-03, BE-23, Q20/ADR-0007).
    let log = SqliteStore::open_in_data_dir_with_stage(data_dir, stage)?;
    // The folder beside it is the library (WKT-01, Q21 = a): it is opened —
    // the five starter files are written once on a fresh store (WKT-24,
    // Q22 = a) — and every valid template file is loaded; invalid files are
    // counted, never shown one by one (WKT-13). v0.1 fixes the folder to
    // `<data-dir>/workouts/`; a stored workouts-folder setting is deferred.
    let source = TemplateFolder::open_in_data_dir(data_dir, &log)?;
    stage("library-load");
    let library = WorkoutLibrary::load(&source).map_err(library_error)?;
    stage("library-opened");
    let (trainer, probe) = select_adapter();
    Ok(Runtime {
        clock: Arc::new(SystemClock::new()),
        log,
        trainer,
        probe,
        library,
        upload_base_url: DEFAULT_UPLOAD_BASE_URL.to_owned(),
        secrets: select_secrets(),
    })
}

/// The one `cfg` that chooses the keystore adapter (BE-62, BE-59, Q41 = a,
/// BE-96, Q57 = b): on Android the phone wires the Android credential store
/// `AndroidSecrets` (keyring-core + android-native-keyring-store) in every
/// feature build; elsewhere the production build (including the `shell`
/// window) wires the OS keystore `KeyringSecrets`, and the `sim` build wires
/// `NoKeystore` so a simulator run never touches the athlete's keychain — the
/// sync tests inject `sb_testkit::InMemorySecrets` through
/// [`Runtime::secrets`].
fn select_secrets() -> Box<dyn SecretPort + Send> {
    // BE-96 (Q57 = b, D-APK-7): the JVM resolves the `Secrets.nativeInit` JNI
    // symbol by name, so on Android the object carrying that export has to
    // stay linked into the app's cdylib. This reference is the one Rust use of
    // the export; it initialises nothing (Kotlin calls it from
    // `MainActivity.onCreate`).
    #[cfg(target_os = "android")]
    {
        sb_adapter_secret::android_secrets::bind_jni();
        Box::new(sb_adapter_secret::AndroidSecrets::new())
    }
    #[cfg(all(not(target_os = "android"), feature = "sim", not(feature = "ble")))]
    {
        Box::new(sb_adapter_secret::NoKeystore::new())
    }
    #[cfg(all(
        not(target_os = "android"),
        not(all(feature = "sim", not(feature = "ble")))
    ))]
    {
        Box::new(sb_adapter_secret::KeyringSecrets::new())
    }
}

/// A library load that failed above the port — a template list the library
/// itself refuses — is a store error: the folder could not become templates.
fn library_error(error: AppError) -> PortError {
    match error {
        AppError::Port(port) => port,
        other => PortError::Store(format!("template library: {other}")),
    }
}

/// The background foreground-service controls (BE-100, PLT-22, CLU-21; issue
/// #694): on the Android phone the one service (`RideRecordingService`, JNI
/// into `gen/android`) carries both the ride role and the cluster role, so
/// one adapter instance answers both ports; on every other target there is
/// no service and the laptop path is untouched.
#[cfg(target_os = "android")]
pub(crate) fn select_background() -> (
    Arc<dyn RideRecordingPort + Send + Sync>,
    Arc<dyn LiveNotificationPort + Send + Sync>,
    Arc<dyn ClusterKeepAlivePort + Send + Sync>,
) {
    // The channel copy is the Rust-rendered Design copy of `sb-app`; the
    // Kotlin layer holds none (issue #699).
    let background = Arc::new(sb_adapter_android::AndroidBackground::new(
        sb_app::notifications::CHANNEL_NAME,
        sb_app::notifications::CHANNEL_DESCRIPTION,
    ));
    let recording: Arc<dyn RideRecordingPort + Send + Sync> = background.clone();
    let live_notification: Arc<dyn LiveNotificationPort + Send + Sync> = background.clone();
    let keep_alive: Arc<dyn ClusterKeepAlivePort + Send + Sync> = background;
    (recording, live_notification, keep_alive)
}

/// No foreground service and no notification surface on this platform (the
/// laptop and the host tests): every ride, cluster and notification call is
/// refused and nothing happens.
#[cfg(not(target_os = "android"))]
pub(crate) fn select_background() -> (
    Arc<dyn RideRecordingPort + Send + Sync>,
    Arc<dyn LiveNotificationPort + Send + Sync>,
    Arc<dyn ClusterKeepAlivePort + Send + Sync>,
) {
    (
        Arc::new(NoRideRecording),
        Arc::new(NoLiveNotification),
        Arc::new(NoClusterKeepAlive),
    )
}

#[cfg(not(target_os = "android"))]
struct NoLiveNotification;

#[cfg(not(target_os = "android"))]
impl LiveNotificationPort for NoLiveNotification {
    fn set_live_notification(
        &self,
        _role: NotificationRole,
        _notification: Option<&RideNotification>,
    ) -> bool {
        false
    }
}

#[cfg(not(target_os = "android"))]
struct NoRideRecording;

#[cfg(not(target_os = "android"))]
impl RideRecordingPort for NoRideRecording {
    fn start_recording(&self) -> bool {
        false
    }

    fn set_recording_paused(&self, _paused: bool) -> bool {
        false
    }

    fn stop_recording(&self) -> bool {
        false
    }
}

#[cfg(not(target_os = "android"))]
struct NoClusterKeepAlive;

#[cfg(not(target_os = "android"))]
impl ClusterKeepAlivePort for NoClusterKeepAlive {
    fn set_cluster_active(&self, _active: bool) -> bool {
        false
    }
}

/// The shell's cluster runtime (Cluster-Sync-MVP, plan §5.6): this is the one
/// place that names the concrete cluster adapter.
///
/// * The window/APK build (`--features shell` → `cluster`, no `sim`) opens the
///   `sb-cluster` service over the store's trust rows (`SqliteStore` is the
///   `ClusterTrustStorePort`, migration 0035), the OS keystore behind
///   `SecretPort` (`cluster-identity-key`, never in the database) and the
///   platform discovery: `mdns-sd` (`sb_cluster::MdnsDiscovery`) on the
///   desktop, the Android NSD bridge (`sb_adapter_android::AndroidClusterDiscovery`)
///   on the phone. A service that cannot start (no listener, no network, a
///   not-yet-granted local-network permission) is a `retryable` runtime: the
///   app still starts and every cluster command answers the reason as a
///   retryable error (plan §5.6, PLT-05) — and the next command tries the open
///   again, so a permission granted after the first start does not leave the
///   cluster dead for the session (issue 492).
/// * The simulator build (`--features sim`) wires the deterministic in-process
///   port (`SimClusterService`): no sockets, no thread (plan §5.6, NFR-26).
/// * Any other build (the default library build the workspace tests and the
///   coverage job compile) wires no cluster at all: `Unavailable`.
#[cfg(all(feature = "cluster", not(feature = "sim")))]
pub(crate) fn open_cluster(
    log: &SqliteStore,
    clock: Arc<dyn ClockPort + Send + Sync>,
    keep_alive: Arc<dyn ClusterKeepAlivePort + Send + Sync>,
) -> ClusterRuntime {
    // The replication stamping context belongs to the store, not to a
    // successful cluster start: local writes carry the HLC tick as soon as
    // the shell runs, whatever the first cluster open answers.
    let tick: std::sync::Arc<dyn Fn() -> i64 + Send + Sync> = {
        let clock = std::sync::Arc::clone(&clock);
        std::sync::Arc::new(move || clock.epoch_millis() as i64)
    };
    log.set_replication_clock(std::sync::Arc::clone(&tick));
    // One kept second connection to the one database for the reopen factory
    // (like the sync queue's `sync_store`): every open attempt takes fresh
    // trust and replication connections from it.
    let store = match log.reopen() {
        Ok(store) => std::sync::Arc::new(std::sync::Mutex::new(store)),
        Err(error) => {
            return ClusterRuntime::unavailable(
                crate::cluster::start_failure(&error.to_string()),
                clock,
                keep_alive,
            );
        }
    };
    let opener = cluster_opener(store, Arc::clone(&clock));
    ClusterRuntime::retryable(opener, clock, keep_alive)
}

/// The reopen factory of the cluster runtime (issue 492): every attempt opens
/// a fresh keystore handle (the adapters hold no secret state over the one OS
/// keystore — the same second-handle rule as the store's `reopen`) and a fresh
/// `sb-cluster` service over the store's trust rows and the platform
/// discovery. The factory keeps what the first open needed for the whole
/// session, so the cause of a failed attempt (the permission, a listener or
/// network error) can be tried again.
#[cfg(all(feature = "cluster", not(feature = "sim")))]
fn cluster_opener(
    store: std::sync::Arc<std::sync::Mutex<SqliteStore>>,
    clock: Arc<dyn ClockPort + Send + Sync>,
) -> crate::cluster::ClusterOpener {
    Box::new(move || {
        let store = store
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let secrets = select_secrets();
        build_cluster_service(&store, secrets, Arc::clone(&clock))
            .map(|service| Arc::new(service) as Arc<dyn sb_ports::ClusterServicePort + Send + Sync>)
    })
}

/// Open the `sb-cluster` service: identity from the store (created on first
/// start), listener on the preferred port (47820, else an OS port) and the
/// discovery advert with the real port.
///
/// The keystore moves into the service: the identity key is used at start-up
/// and the credential key of a displaced link record is deleted the moment the
/// record is applied (plan §10.6 point 2).
#[cfg(all(feature = "cluster", not(feature = "sim")))]
fn build_cluster_service(
    log: &SqliteStore,
    secrets: Box<dyn SecretPort + Send>,
    clock: Arc<dyn ClockPort + Send + Sync>,
) -> Result<sb_cluster::ClusterService, String> {
    // The trust store writes through `&mut`: a second connection to the one
    // database, as the sync queue does (WAL).
    let trust = log.reopen().map_err(|error| error.to_string())?;
    // The replication store works on its own connection to the same file: the
    // link reader applies foreign records and reads the change chain while
    // the shell's own handle keeps stamping local writes. Both carry the same
    // injected clock — the HLC tick never reads the wall clock itself.
    let replication = log.reopen().map_err(|error| error.to_string())?;
    let replication_clock: std::sync::Arc<dyn Fn() -> i64 + Send + Sync> = {
        let clock = std::sync::Arc::clone(&clock);
        std::sync::Arc::new(move || clock.epoch_millis() as i64)
    };
    log.set_replication_clock(std::sync::Arc::clone(&replication_clock));
    replication.set_replication_clock(replication_clock);
    let (name, platform, transport) = cluster_seed();
    let mut config =
        sb_cluster::ClusterConfig::new(&name, platform, sb_adapter_store::CURRENT_SCHEMA_VERSION);
    if let Some(transport) = transport {
        config = config.with_transport(transport);
    }
    let discovery = select_cluster_discovery(&clock);
    sb_cluster::ClusterService::open(
        config,
        Box::new(trust),
        secrets,
        discovery,
        Box::new(replication),
        clock,
    )
    .map_err(|error| error.to_string())
}

/// The platform discovery behind `ClusterDiscoveryPort`: the Android NSD
/// bridge on the phone (PLT-20: the platform NSD, no mDNS parser), `mdns-sd`
/// on the desktop.
#[cfg(all(feature = "cluster", not(feature = "sim"), target_os = "android"))]
fn select_cluster_discovery(
    clock: &Arc<dyn ClockPort + Send + Sync>,
) -> Box<dyn sb_ports::ClusterDiscoveryPort + Send> {
    Box::new(sb_adapter_android::AndroidClusterDiscovery::new(
        Arc::clone(clock),
    ))
}

/// Desktop discovery: `mdns-sd` from `sb-cluster` (PLT-20).
#[cfg(all(feature = "cluster", not(feature = "sim"), not(target_os = "android")))]
fn select_cluster_discovery(
    clock: &Arc<dyn ClockPort + Send + Sync>,
) -> Box<dyn sb_ports::ClusterDiscoveryPort + Send> {
    Box::new(sb_cluster::discovery::MdnsDiscovery::new(Arc::clone(clock)))
}

/// The identity seed of the phone: the device model as the name and the link
/// class from `ConnectivityManager` (never a guess: an unreadable link class
/// stays `unknown`). `sb-cluster` then keeps the stored identity.
#[cfg(all(feature = "cluster", not(feature = "sim"), target_os = "android"))]
fn cluster_seed() -> (
    String,
    sb_ports::ClusterPlatform,
    Option<sb_ports::ClusterTransportKind>,
) {
    let (name, transport) = sb_adapter_android::cluster_identity_seed();
    let transport = transport
        .as_deref()
        .and_then(sb_ports::ClusterTransportKind::parse);
    (
        name.unwrap_or_else(|| "Android phone".to_string()),
        sb_ports::ClusterPlatform::Phone,
        transport,
    )
}

/// The identity seed of the laptop: the host name as the device name; the
/// link class is detected by `sb-cluster` itself (`/proc/net/route`).
#[cfg(all(feature = "cluster", not(feature = "sim"), not(target_os = "android")))]
fn cluster_seed() -> (
    String,
    sb_ports::ClusterPlatform,
    Option<sb_ports::ClusterTransportKind>,
) {
    (local_device_name(), sb_ports::ClusterPlatform::Laptop, None)
}

/// The host name as the initial device name (the stored name wins after the
/// first start): `HOSTNAME`, then `/etc/hostname`, else `StatsBiker`.
#[cfg(all(feature = "cluster", not(feature = "sim"), not(target_os = "android")))]
fn local_device_name() -> String {
    if let Ok(name) = std::env::var("HOSTNAME")
        && !name.trim().is_empty()
    {
        return name.trim().to_string();
    }
    if let Ok(name) = std::fs::read_to_string("/etc/hostname")
        && !name.trim().is_empty()
    {
        return name.trim().to_string();
    }
    "StatsBiker".to_string()
}

/// The simulator build (`--features sim`, with or without `shell`): the
/// deterministic in-process cluster port — no sockets, no thread (plan §5.6,
/// NFR-26). The `sim` feature wins over the LAN wiring; the shipped APKs build
/// `shell,ble`, never `sim`.
#[cfg(feature = "sim")]
pub(crate) fn open_cluster(
    _log: &SqliteStore,
    clock: Arc<dyn ClockPort + Send + Sync>,
    keep_alive: Arc<dyn ClusterKeepAlivePort + Send + Sync>,
) -> ClusterRuntime {
    ClusterRuntime::new(
        Arc::new(crate::cluster::SimClusterService::new(Arc::clone(&clock))),
        clock,
        keep_alive,
    )
}

/// A build without the cluster feature or `sim` (the default library build):
/// no cluster service is wired and every cluster command answers the reason.
#[cfg(not(any(feature = "cluster", feature = "sim")))]
pub(crate) fn open_cluster(
    _log: &SqliteStore,
    clock: Arc<dyn ClockPort + Send + Sync>,
    keep_alive: Arc<dyn ClusterKeepAlivePort + Send + Sync>,
) -> ClusterRuntime {
    ClusterRuntime::unavailable(crate::cluster::CLUSTER_NOT_WIRED, clock, keep_alive)
}

/// Keeps the exported JNI entry point of the OS radio signals
/// (`Java_de_xy8000_statsbiker_Radio_nativeSignal`, BE-104) linked into the
/// app's cdylib: the JVM resolves the symbol by name. Kotlin calls it from
/// `Radio.kt` in `gen/android`; this reference initialises nothing.
#[cfg(target_os = "android")]
pub(crate) fn bind_android_radio() {
    sb_adapter_android::bind_jni();
}

/// The screen-awake control (BE-101, PLT-22, D-APK-12 (4), issue 659): on the
/// Android phone the running activity's window carries
/// `FLAG_KEEP_SCREEN_ON` while the workout screen is visible
/// (`Probe.setScreenAwake` over JNI into `gen/android`); on the Linux laptop
/// the desktop session's D-Bus inhibition service holds the display awake
/// (`org.freedesktop.ScreenSaver`, then `org.gnome.SessionManager` —
/// `crate::screen_awake::DesktopScreenAwake`).
#[cfg(target_os = "android")]
pub(crate) fn select_screen_awake() -> Arc<dyn ScreenAwakePort + Send + Sync> {
    Arc::new(sb_adapter_android::AndroidScreenAwake::new())
}

/// The Linux laptop's screen-awake control (issue 659): the session-bus
/// inhibition of the running desktop session.
#[cfg(target_os = "linux")]
pub(crate) fn select_screen_awake() -> Arc<dyn ScreenAwakePort + Send + Sync> {
    Arc::new(crate::screen_awake::DesktopScreenAwake::linux_session())
}

/// No screen-awake bridge on this platform (the Windows and macOS desktops —
/// not shipped laptop builds — and the host tests on them): the request
/// changes nothing and answers `false`.
#[cfg(not(any(target_os = "android", target_os = "linux")))]
pub(crate) fn select_screen_awake() -> Arc<dyn ScreenAwakePort + Send + Sync> {
    Arc::new(NoScreenAwake)
}

#[cfg(not(any(target_os = "android", target_os = "linux")))]
struct NoScreenAwake;

#[cfg(not(any(target_os = "android", target_os = "linux")))]
impl ScreenAwakePort for NoScreenAwake {
    fn set_screen_awake(&self, _awake: bool) -> bool {
        false
    }
}

/// The Android SAF document write (issue 671): on the phone the JNI bridge
/// into `Documents.writeDocument` (`gen/android/.../Documents.kt`), which
/// writes the export bytes with `ContentResolver.openOutputStream(uri)` — the
/// `ContentResolver` route `tauri-plugin-fs` takes for a `content://`
/// destination too. It is asked only when the save dialog answered a
/// `content://…` document URI; the desktop path write never touches it.
#[cfg(target_os = "android")]
pub(crate) fn select_document_write() -> Arc<dyn DocumentWritePort + Send + Sync> {
    Arc::new(sb_adapter_android::AndroidDocumentWrite::new())
}

/// No document provider on this platform (the laptop and the host tests):
/// there is no Storage Access Framework, so no command can produce a
/// `content://` destination; handed one anyway, the port refuses it instead of
/// treating the URI as a filesystem path.
#[cfg(not(target_os = "android"))]
pub(crate) fn select_document_write() -> Arc<dyn DocumentWritePort + Send + Sync> {
    Arc::new(NoDocumentWrite)
}

#[cfg(not(target_os = "android"))]
struct NoDocumentWrite;

#[cfg(not(target_os = "android"))]
impl DocumentWritePort for NoDocumentWrite {
    fn write_document(&self, uri: &str, _bytes: &[u8]) -> Result<String, PortError> {
        Err(PortError::ExportWrite(format!(
            "{uri} is an Android document URI; this build has no document provider"
        )))
    }
}

/// The app exit (issue 437): on the Android phone the system back press on the
/// root route `home` finishes the running activity (`Probe.leaveApp` over JNI
/// into `gen/android` — Android's own root back); on every other target there
/// is no Android system back and the press changes nothing.
#[cfg(target_os = "android")]
pub(crate) fn select_app_exit() -> Arc<dyn AppExitPort + Send + Sync> {
    Arc::new(sb_adapter_android::AndroidAppExit::new())
}

/// No Android system back on this platform (the laptop and the host tests):
/// the request changes nothing and answers `false`.
#[cfg(not(target_os = "android"))]
pub(crate) fn select_app_exit() -> Arc<dyn AppExitPort + Send + Sync> {
    Arc::new(NoAppExit)
}

#[cfg(not(target_os = "android"))]
struct NoAppExit;

#[cfg(not(target_os = "android"))]
impl AppExitPort for NoAppExit {
    fn leave_app(&self) -> bool {
        false
    }
}

/// The one `cfg` in the product that chooses an implementation: the trainer
/// and its host capability probe are chosen together, in one place.
fn select_adapter() -> (
    Box<dyn TrainerPort + Send>,
    Box<dyn HostCapabilitiesPort + Send>,
) {
    (select_trainer(), select_probe())
}

/// The trainer adapter: `ble` → the radio, `sim` → the simulator, neither →
/// `NoTrainer` (PLT-12, Q9 = a).
fn select_trainer() -> Box<dyn TrainerPort + Send> {
    // BE-95 (D-APK-6, Q54 = a): the JVM resolves the `Ble.nativeInit` JNI
    // symbol by name, so on Android the `ble` build has to keep that object
    // linked into the app's cdylib. This reference is the one Rust use of the
    // export; it initialises nothing (Kotlin calls it from `MainActivity`).
    #[cfg(all(feature = "ble", target_os = "android"))]
    sb_adapter_ble::android::bind_jni();
    #[cfg(feature = "ble")]
    {
        Box::new(sb_adapter_ble::BleTrainer::new())
    }
    #[cfg(all(feature = "sim", not(feature = "ble")))]
    {
        Box::new(sb_adapter_sim::SimTrainer::new())
    }
    #[cfg(not(any(feature = "ble", feature = "sim")))]
    {
        Box::new(NoTrainer)
    }
}

/// The host capability probe. On the phone it is the Android probe (BE-94,
/// PLT-21, PLT-12) in every feature build: it owns the OS permission rows the
/// setup screen lists, the one dialog a row raises, the settings route of a
/// denied row and the Android capability answers. On every other target the
/// probe is chosen beside the trainer: `BleProbe` under `ble`, `SimProbe`
/// under `sim`, `NoProbe` otherwise.
#[cfg(target_os = "android")]
fn select_probe() -> Box<dyn HostCapabilitiesPort + Send> {
    Box::new(sb_adapter_android::AndroidProbe::new())
}

/// The host capability probe of the laptop (unchanged since BE-47/BE-78).
#[cfg(not(target_os = "android"))]
fn select_probe() -> Box<dyn HostCapabilitiesPort + Send> {
    #[cfg(feature = "ble")]
    {
        Box::new(sb_adapter_ble::BleProbe::new())
    }
    #[cfg(all(feature = "sim", not(feature = "ble")))]
    {
        Box::new(sb_adapter_sim::SimProbe::new())
    }
    #[cfg(not(any(feature = "ble", feature = "sim")))]
    {
        Box::new(NoProbe)
    }
}

/// A build with neither `ble` nor `sim`: the port still answers, with a reason
/// (PLT-12), so a build without a trainer is a labelled capability rather than
/// a panic. It lives here instead of reusing `sb_adapter_ble::NoRadio` because
/// this build carries no `sb-adapter-ble` at all — that is what keeps the radio
/// crate and its stack out of the default build and out of `--features sim`.
#[cfg(not(any(feature = "ble", feature = "sim")))]
struct NoTrainer;

#[cfg(not(any(feature = "ble", feature = "sim")))]
impl TrainerPort for NoTrainer {
    fn scan(
        &mut self,
        _wait: std::time::Duration,
    ) -> Result<Vec<sb_ports::DiscoveredTrainer>, PortError> {
        Err(no_trainer())
    }

    fn connect(&mut self, _id: &sb_domain::DeviceId) -> Result<sb_ports::Capabilities, PortError> {
        Err(no_trainer())
    }

    fn request_control(&mut self) -> Result<(), PortError> {
        Err(no_trainer())
    }

    fn set_target(&mut self, _target: sb_domain::Watt) -> Result<sb_ports::Ack, PortError> {
        Err(no_trainer())
    }

    fn release(&mut self) -> Result<(), PortError> {
        Err(no_trainer())
    }

    fn set_gear(&mut self, _gear: sb_domain::GearLevel) -> Result<sb_ports::Ack, PortError> {
        Err(no_trainer())
    }

    fn state(&self) -> sb_domain::DeviceState {
        sb_domain::DeviceState::Closed
    }

    fn poll_sample(
        &mut self,
        _wait: std::time::Duration,
    ) -> Result<Option<sb_ports::SampleTick>, PortError> {
        Ok(None)
    }

    fn disconnect(&mut self) -> Result<(), PortError> {
        Ok(())
    }

    fn disconnect_device(&mut self, _device: &sb_domain::DeviceId) -> Result<(), PortError> {
        Ok(())
    }

    fn linked_devices(&mut self) -> Vec<sb_domain::DeviceId> {
        Vec::new()
    }
}

#[cfg(not(any(feature = "ble", feature = "sim")))]
fn no_trainer() -> PortError {
    PortError::Unavailable("this build has no trainer adapter (features `ble` and `sim` are off)")
}

/// The capability probe of a build with neither `ble` nor `sim`: no radio
/// stack is present, so every capability is `false` (PLT-12, BE-47).
#[cfg(not(any(feature = "ble", feature = "sim")))]
struct NoProbe;

#[cfg(not(any(feature = "ble", feature = "sim")))]
impl HostCapabilitiesPort for NoProbe {
    fn host_capabilities(&self) -> sb_ports::HostCapabilities {
        sb_ports::HostCapabilities {
            ble: false,
            ant: false,
            background_recording: false,
            notifications: false,
            local_network: sb_ports::LocalNetworkAccess::NotAsked,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::{HostCapabilities, LocalNetworkAccess};

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("sb-wire-{tag}-{}", std::process::id()))
    }

    #[test]
    fn the_graph_wires_without_a_radio_and_without_a_webview() {
        let dir = temp_dir("default");
        let mut runtime = wire(&dir).expect("the store opens on an empty directory");
        assert!(dir.join("statsbiker.db").is_file());
        let scanned = runtime.trainer.scan(std::time::Duration::from_millis(1));

        // What the trainer port answers is the build's feature, not the machine's:
        // the simulator advertises its one device, a radio build may find nothing
        // on a runner with no device, and a build with neither says so.
        #[cfg(feature = "ble")]
        let _ = scanned;

        #[cfg(all(feature = "sim", not(feature = "ble")))]
        {
            let found = scanned.expect("the simulated trainer answers a scan");
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].id.as_str(), sb_adapter_sim::DEFAULT_DEVICE_ID);
            assert_eq!(found[0].name, sb_adapter_sim::DEFAULT_NAME);
        }

        #[cfg(not(any(feature = "ble", feature = "sim")))]
        {
            let err = scanned.expect_err("a build with no trainer adapter says so");
            assert!(matches!(err, PortError::Unavailable(_)));
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A build with neither feature names no radio stack and answers
    /// `ble: false` from its probe (BE-47, PLT-12).
    #[cfg(all(not(any(feature = "ble", feature = "sim")), not(target_os = "android")))]
    #[test]
    fn a_build_with_neither_feature_answers_no_ble() {
        let dir = temp_dir("no-probe");
        let runtime = wire(&dir).expect("the store opens on an empty directory");
        assert_eq!(
            runtime.probe.host_capabilities(),
            HostCapabilities {
                ble: false,
                ant: false,
                background_recording: false,
                notifications: false,
                local_network: LocalNetworkAccess::NotAsked,
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The `sim` build wires the simulator's probe: BLE available, ANT+ not,
    /// background recording not (PLT-22 out of v0.4), notifications allowed
    /// (BE-47, BE-78, A-BLE-2).
    #[cfg(all(feature = "sim", not(feature = "ble"), not(target_os = "android")))]
    #[test]
    fn the_sim_build_reports_ble_and_no_ant() {
        let dir = temp_dir("sim-probe");
        let runtime = wire(&dir).expect("the store opens on an empty directory");
        assert_eq!(
            runtime.probe.host_capabilities(),
            HostCapabilities {
                ble: true,
                ant: false,
                background_recording: false,
                notifications: true,
                local_network: LocalNetworkAccess::Allowed,
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The folder `<data-dir>/workouts/` is the library: a fresh data dir gets
    /// the five starter files written once, they load as ordinary templates
    /// equal to the built-in set, and a deleted seed stays deleted on the
    /// next open (WKT-01, WKT-24, Q22 = a, BE-23).
    #[test]
    fn the_folder_is_the_library_and_the_five_starters_are_seeded_once() {
        let dir = temp_dir("library");
        let _ = std::fs::remove_dir_all(&dir);

        let runtime = wire(&dir).expect("a fresh data dir wires");
        assert_eq!(runtime.library.loaded_count(), 5, "WKT-24: five starters");
        assert_eq!(runtime.library.failed_count(), 0);
        assert_eq!(
            runtime.library.templates(),
            sb_domain::starter_templates().as_slice(),
            "the seeded files are the built-in set, field for field"
        );
        for template in runtime.library.templates() {
            let path = dir
                .join(sb_adapter_store::WORKOUTS_DIR_NAME)
                .join(format!("{}.json", template.id));
            assert!(
                path.is_file(),
                "{} is a native file in the folder",
                path.display()
            );
        }
        drop(runtime);

        // Removing a file removes its template from the library (WKT-01) and
        // it does not come back on the next start: the seed ran once.
        let removed = dir
            .join(sb_adapter_store::WORKOUTS_DIR_NAME)
            .join("starter-the-long-ride.json");
        std::fs::remove_file(&removed).unwrap();
        let reopened = wire(&dir).expect("an existing store reopens");
        assert_eq!(reopened.library.loaded_count(), 4);
        assert!(reopened.library.get("starter-the-long-ride").is_none());
        assert!(
            !removed.exists(),
            "a deleted starter stays deleted until Restore starter workouts (v0.4)"
        );
        drop(reopened);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The `sim` build wires the simulator through the same composition root a
    /// window uses, with no webview and no radio (NFR-26, NFR-64).
    #[cfg(all(feature = "sim", not(feature = "ble")))]
    #[test]
    fn the_sim_build_pairs_against_the_simulated_trainer() {
        let dir = temp_dir("sim");
        let mut runtime = wire(&dir).expect("the store opens on an empty directory");

        let found = runtime
            .trainer
            .scan(std::time::Duration::from_millis(1))
            .expect("the simulator answers a scan");
        drive_pair_calls(&mut runtime.trainer, &found[0].id);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Connect, take control and accept one target — the port calls pairing makes,
    /// without a use case in between, so a broken wiring shows up here first.
    #[cfg(all(feature = "sim", not(feature = "ble")))]
    fn drive_pair_calls(trainer: &mut Box<dyn TrainerPort + Send>, id: &sb_domain::DeviceId) {
        let capabilities = trainer.connect(id).expect("the simulator connects");
        assert!(capabilities.power);
        trainer
            .request_control()
            .expect("the simulator takes control");
        let target = sb_domain::Watt::new(200).expect("200 W is in range");
        let ack = trainer
            .set_target(target)
            .expect("the simulator accepts a target");
        assert_eq!(ack.at.as_millis(), 0);
    }

    /// BE-80 (SYNC-11): the per-destination base URL — production answers each
    /// destination's own documented base (`https://intervals.icu`,
    /// `https://www.strava.com`), and a test's one override of
    /// `upload_base_url` (the loopback fake server) points every destination's
    /// client at it. `SyncUploads` hands out one port per destination.
    #[test]
    fn each_destination_has_its_own_base_url_and_one_test_override_wires_both() {
        let dir = temp_dir("destinations");
        let mut runtime = wire(&dir).expect("the store opens on an empty directory");
        assert_eq!(
            runtime.destination_base_url(SyncDestination::Intervals),
            DEFAULT_UPLOAD_BASE_URL
        );
        assert_eq!(
            runtime.destination_base_url(SyncDestination::Strava),
            DEFAULT_STRAVA_BASE_URL
        );
        assert_eq!(DEFAULT_UPLOAD_BASE_URL, "https://intervals.icu");
        assert_eq!(DEFAULT_STRAVA_BASE_URL, "https://www.strava.com");

        runtime.upload_base_url = "http://127.0.0.1:9".to_string();
        assert_eq!(
            runtime.destination_base_url(SyncDestination::Intervals),
            "http://127.0.0.1:9"
        );
        assert_eq!(
            runtime.destination_base_url(SyncDestination::Strava),
            "http://127.0.0.1:9",
            "a test override points both destinations' clients at the fake server"
        );
        let uploads = SyncUploads::for_runtime(&runtime);
        let _intervals = uploads.port(SyncDestination::Intervals);
        let _strava = uploads.port(SyncDestination::Strava);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
