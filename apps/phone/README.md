# `apps/phone/` — `sb-shell-phone` (Android shell)

The phone (Android) client (PLT-01; iOS deferred). The app root lives at
`apps/phone/src-tauri`, package `sb-shell-phone`, **layer 5** in the
architecture table (`apps/README.md`, `docs/architecture/README.md`).

## What the crate is

- `Cargo.toml` — `version.workspace = true` (the one version source,
  D-APK-5); `[lib] name = "sb_shell_phone_lib"`, `crate-type = ["staticlib",
  "cdylib", "rlib"]` because Tauri's mobile build loads the app crate as a
  native library; features `shell` (the window, forwarded to
  `sb-shell-core/shell`), `sim` and `ble` (forwarded to the shared shell
  library — the `sim` build is the first APK, the `ble` build follows with
  BE-95, D-APK-4/D-APK-6), `custom-protocol` mirroring the laptop's; `tauri`
  itself is per target — `wry` on `cfg(target_os = "android")`, `wry`, `x11`,
  `dbus` for a desktop preview build.
- `tests/tauri_conf.rs` — pins `tauri.conf.json` in the workspace test job
  (identifier, no `version`, `frontendDist` → `ui/dist`, the `ui/` hooks,
  `withGlobalTauri`, the window, `bundle.active: false`, `minSdkVersion: 24`,
  the committed icons).
- `src/lib.rs` — `#[cfg(feature = "shell")] #[cfg_attr(mobile,
  tauri::mobile_entry_point)] pub fn run()` handing this crate's own
  `tauri::generate_context!()` to the shared `sb_shell_core::run(context)`
  (D-APK-2/D-APK-3). The command surface (`commands.rs`), the one
  `generate_handler!`, the window builder and the composition root stay in
  `sb-shell-core` — this app root defines no command of its own (BE-89).
- `src/main.rs` — the desktop-shaped entry for a local `cargo tauri dev`
  preview; no `--version` (Android reports its version through
  `tauri.properties`, D-APK-5).
- `build.rs` — `tauri_build::build()` when `CARGO_FEATURE_SHELL` is set.
- `tauri.conf.json` — `productName` `StatsBiker`, identifier
  **`de.xy8000.statsbiker`** (Q55 = c, permanent once installed),
  `build.frontendDist` `../../../ui/dist`, `devUrl`
  `http://localhost:5173`, the `ui/` `beforeDevCommand`/`beforeBuildCommand`,
  `build.features: ["shell"]`, `app.withGlobalTauri: true`, the window for a
  desktop preview, `bundle.active: false`, `bundle.android.minSdkVersion: 24`,
  `bundle.android.autoIncrementVersionCode: false` and **no `version`**
  (D-APK-5 — one version source, `[workspace.package] version` in the root
  `Cargo.toml`, written into `gen/android/app/tauri.properties` per build).
- `gen/android/` — **the Android project is source, not build output**
  (requirements §15), committed unchanged from the `android-generated-project`
  artifact of the `android (apk, aarch64)` run 51794471013 (PR #384, BE-91) by
  BE-92, plus the BE-93 manifest/keep rules, the BE-94 probe glue and the
  BE-95 btleplug Java part (all tracked files are the source the build uses).
  Tracked: `build.gradle.kts`, `settings.gradle`, `gradle.properties`,
  the gradle wrapper (`gradlew`, `gradlew.bat`, `gradle/wrapper/`),
  `app/build.gradle.kts`, `app/src/main/AndroidManifest.xml`,
  `app/proguard-rules.pro`, `MainActivity.kt`, `Ble.kt`, `Probe.kt`,
  `Secrets.kt`, `RideRecordingService.kt`, `Radio.kt`, `SafeArea.kt`, the
  carried btleplug Java sources (`app/src/main/java/com/nonpolynomial/…`,
  `app/src/main/java/io/github/gedgygedgy/…`), the `res/` resources and
  `buildSrc/`. **Not tracked**
  (`gen/android/.gitignore`, `app/.gitignore`): `build/` (incl.
  `app/build/`, `buildSrc/build/`), `.gradle/` (incl. `buildSrc/.gradle/`),
  `.cxx/`, `jniLibs`, `local.properties`, `keystore.properties`,
  `tauri.properties` (`autoIncrementVersionCode: false`, so no
  `tauri.properties` is ever committed — D-APK-5),
  `tauri.build.gradle.kts`, `tauri.settings.gradle`,
  `assets/tauri.conf.json`, `app/proguard-tauri.pro` and the CLI-generated
  Kotlin glue under `app/src/main/java/de/xy8000/statsbiker/generated/` —
  `tauri android build` writes those itself.
  **Regenerating the identifier (Q55):** the package path inside `gen/android`
  carries the identifier (`app/src/main/java/de/xy8000/statsbiker/`,
  `applicationId`/`namespace` in `app/build.gradle.kts`). When the identifier
  changes, delete `gen/android/`, run `cargo tauri android init --ci` in a job
  with the Android SDK/NDK (the container here cannot: `ensure_sdk` bails),
  take the `android-generated-project` artifact of that run and commit it in
  place of the tree — never hand-edit the generated files. The identifier is
  permanent once installed (Q55 = c), so this is not expected again.
- `icons/` — copied from the laptop shell.

**The manifest and the keep rules (BE-93).** `app/src/main/AndroidManifest.xml`
declares `INTERNET` plus the Bluetooth/location set the ride needs:
`BLUETOOTH_SCAN` and `BLUETOOTH_CONNECT` (API 31+), the legacy
`BLUETOOTH`/`BLUETOOTH_ADMIN` capped at `android:maxSdkVersion="30"`, and
`ACCESS_FINE_LOCATION` **without a cap** — the scan is unfiltered
(`ScanFilter::default()`, `crates/sb-adapter-ble/src/radio.rs`), so
`neverForLocation` cannot be asserted and Android 12+ still expects the
location permission for scan results (§8.11: the app does not record or use a
position; the setup screen says so before any OS dialog). The
`android.hardware.bluetooth_le` feature is `android:required="false"` so the
app stays installable on a device without a radio (PLT-12's capability row
reports it). Only the generated launcher activity is exported.
`app/proguard-rules.pro` carries the two btleplug keep
rules the crate's README names (`com.nonpolynomial.**`,
`io.github.gedgygedgy.**`), so the `ble` build (BE-95) survives minification
(D-APK-6, Q54 = a). Both are asserted by `scripts/check-android-build.py`,
together with the source assertion that no phone source names a location API
(`LocationManager`, `getLastKnownLocation`).

**The recording foreground service's build surface (BE-99, PLT-22, PLT-12;
D-APK-12 (1), (3), (5)).** The manifest adds exactly the four permissions the
foreground service needs — `POST_NOTIFICATIONS` (API 33+ runtime permission,
asked by the Setup screen's notifications row), `FOREGROUND_SERVICE`,
`FOREGROUND_SERVICE_CONNECTED_DEVICE` (the type's permission, API 34+) and
`WAKE_LOCK` (the normal permission for the service's partial wake lock, BE-100)
— beside the BE-93 set and no other permission. It declares the one
`<service android:name=".RideRecordingService"
android:foregroundServiceType="connectedDevice" android:exported="false" />`:
**one type, `connectedDevice`** (D-APK-12 (1) — Android's "interactions with
external devices that require a Bluetooth … connection"; the runtime
prerequisite is the granted `BLUETOOTH_CONNECT`/`BLUETOOTH_SCAN` the setup
screen already asks; `health`, `dataSync` and `location` are rejected there).
No `<receiver>`, no second `<service>`, and the exported-component set stays
the launcher activity only. This card adds no Kotlin class: BE-100 adds
`RideRecordingService.kt`, and until then nothing starts the declared service.
`scripts/check-android-build.py` fixes the manifest contract (the BE-93 set
plus the four permissions and no other, the one service with one type and
`exported="false"`, no other service or receiver) and the `android (apk,
aarch64)` job asserts the four permissions with `aapt2 dump permissions` and
the one `<service>` with `aapt2 dump xmltree --file AndroidManifest.xml`.

**The recording foreground service (BE-100, PLT-22, PLT-21, PLT-12, §8.11;
D-APK-12).** `gen/android/app/src/main/java/de/xy8000/statsbiker/
RideRecordingService.kt` is the `Service` behind the manifest’s one
`connectedDevice` `<service>`. Its `onStartCommand` refuses to promote unless
the `connectedDevice` runtime prerequisite holds — at least one of
`BLUETOOTH_CONNECT` / `BLUETOOTH_SCAN` granted on API 31+, the legacy
`BLUETOOTH` permission below, on API 26+ (API 34+ throws `SecurityException`
otherwise, D-APK-12 (2)) — creates the `IMPORTANCE_LOW` notification channel
(API 26+), promotes itself with `ServiceCompat.startForeground` and
`FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE` on API 30+ (0 below), posts the
persistent (`setOngoing(true)`, `PRIORITY_LOW`) ride-state notification
(recording / paused plus §8.11’s sentence “A ride is running; a trainer drop
is reported with the screen off”) updated on ride-state changes, acquires
`PowerManager.newWakeLock(PARTIAL_WAKE_LOCK, "StatsBiker::ride")` while the
ride records (released on stop, D-APK-12 (3)) and returns **`START_NOT_STICKY`**
(D-APK-12 (6); the system never restarts a phantom service, the app’s own
recovery reopens the ride, BE-103). `POST_NOTIFICATIONS` is not required to
start the service: when notifications are denied the ride still records and
the notification appears only in the Task Manager (`Active apps`), not in
the drawer (§8.11).

**The bridge choice (BE-100):** a **JNI call** into the `@JvmStatic` methods
of the `RideRecordingService` companion object (`startRecording`,
`setRecordingState(paused)`, `stopRecording`), not a Tauri mobile plugin class
— the JNI pattern BE-94 already proved in the `android (apk)` job.
`crates/sb-adapter-android/src/recording.rs` is the Rust side
(`AndroidRecording` behind the new `sb_ports::RideRecordingPort`, over the
same `Probe`-attached activity’s class loader as the probe), unit-tested on
the host over a fake bridge; `sb-shell-core::wire` selects it under
`cfg(target_os = "android")` and no-service elsewhere (the laptop path is
untouched). `sb-shell-core::service.rs` calls it when a ride starts (`go`,
`start_free_ride`, `resume_unfinished_ride`), posts the paused / recording
state on `pause` / `resume` (a paused ride keeps the service) and stops it
when the ride ends (`finish_ride`, `start_fresh`); it starts no service
without a ride. The probe’s answers become real: `notifications` is
`NotificationManagerCompat.areNotificationsEnabled()` (the `Probe.notificationsEnabled`
JNI method, §8.11) and `background_recording` is `true` only when the service
can promote (API 26+ and the Bluetooth runtime prerequisite, D-APK-12 (2)).
`scripts/check-android-build.py` asserts `RideRecordingService.kt` is
committed, the service’s mechanism tokens (channel / `IMPORTANCE_LOW` /
`PRIORITY_LOW` / `PARTIAL_WAKE_LOCK` / `"StatsBiker::ride"` /
`START_NOT_STICKY` / the Bluetooth prerequisite), the `Probe.kt` glue tokens
and the built APK’s dex class
`de/xy8000/statsbiker/RideRecordingService` with `--self-test` plants; the
`sb-shell-core` tests drive the shell over `sb_testkit::FakeRideRecording`.
**The screen-off ride, the drawer / Active-apps notification, the
denied-permission behaviour and the wake-lock release at finish are proven on
the device only** (operator acceptance, BE-105). `apps/phone/README.md` (this
file) names the same facts; `docs/architecture/README.md` records the port.

**The screen awake flag (BE-101, PLT-22, D-APK-12 (4)).** The workout screen
holds the display awake while it is visible: `sb-shell-core` gains the Tauri
command `set_screen_awake { awake }` → `()` (no DTO — `ui/src/ipc.generated.ts`
does not change; the UI wrapper and the workout-screen call are BE-102), the
registry counts **78** commands. `Shell::set_screen_awake(awake)` forwards the
argument to the `sb_ports::ScreenAwakePort`: on Android
`sb-adapter-android::AndroidScreenAwake` calls `Probe.setScreenAwake(awake)`
over the same JNI bridge pattern as BE-94/BE-100, which sets or clears
`WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON` on the running activity's
window on the UI thread (`window.addFlags` / `window.clearFlags`) — "This flag
may only be set in an activity, never in a service", it holds "as long as this
window is visible to the user", and the system lets the screen turn off
normally once the app is in the background, so the shell clears nothing on
background (D-APK-12 (4)). On the laptop there is no window flag: the command
is a no-op success and the laptop path is untouched. The bridge is the existing
Kotlin `Probe` object — one more `@JvmStatic` JNI method, no new class (the
`RideRecordingService` companion is the service bridge and this flag is never a
service's). `scripts/check-android-build.py` asserts the `Probe.kt` screen-awake
tokens (`setScreenAwake`, `FLAG_KEEP_SCREEN_ON`, `WindowManager.LayoutParams`,
`addFlags`, `clearFlags`) with `--self-test` plants; `sb-shell-core` tests drive
the shell over `sb_testkit::FakeScreenAwake` and assert the non-Android path
answers ok. **The screen actually staying on is proven on the device only**
(operator acceptance, BE-105).

**The reopen after a system-initiated kill (BE-103, DATA-01, DEV-06, PLT-22,
CAP-07 AC5; D-APK-12 (6)).** The phone runs the same shared startup as the
laptop — `Startup::open_bounded` → `Shell::open` → `host.recover()` in
`sb-shell-core`, no Android-specific store and no second ride: the last
committed batch (DATA-01 commits at least once per second) is read back,
`sb_app::recover_unfinished_ride` (BE-27) writes one `app_restart` gap per
source from its last committed sample to the restart wall clock, Home offers
`unfinishedRideId` with `Resume` / `Start fresh` (the existing BE-27 + UI-47
banner), `resume_unfinished_ride` continues that ride id at the restart time
(the next sample lands after the gap, never inside it and never interpolated),
`go` / `start_free_ride` refuse while it waits, a second open writes nothing
twice, and `Start fresh` finalises the recovered ride without creating a second
ride. `sb-shell-core` tests cover the shared startup path and the recording
shell path (`Startup::open_bounded`, the phone recording port over
`FakeRideRecording`). The Android-side guard is the service's
`START_NOT_STICKY`: `scripts/check-android-build.py` fails if
`RideRecordingService.kt` ever carries `START_STICKY` (`--self-test` plants
it), so a system-killed service is never recreated — no phantom notification,
no empty ride; the reopen is the app's own recovery read. On the device the
kill is `adb shell am kill de.xy8000.statsbiker` or the Task Manager `Stop`
(no callbacks; `ApplicationExitInfo` `REASON_USER_REQUESTED` is what a later
check would read) during a recording ride, then reopen → Home offers the
unfinished ride → `Resume` → the same ride id with exactly one gap, no second
ride, recording resumes — **that kill and reopen are proven on the device only**
(BE-105's checklist).

**The suspended-radio statement (BE-104, PLT-22, DEV-06, D-APK-12 (7)).** The
core raises one **standing** notice while the OS reports the radio stack
suspended: `NoticeCause::StackSuspended` (standing-only — no announcement, no
8 s cooldown, no action slots, recoverable), title `Radio suspended`, one body
sentence — `Uploads are paused while the radio is off — nothing is dropped and
no samples were invented.` — carried in the existing `LiveReadoutDto.notices`
(no UI change, no new DTO field, no new command); the values stay stale
(LIVE-06) and the gaps read `os_suspended`. The shell side is
`Shell::os_radio_signal(OsRadioSignal)` in `sb-shell-core`: `Suspended` /
`Resumed` forward to the core's `note_os_suspended()` / `note_os_resumed()`,
a sample arriving again resumes the stack, and `onStop` / `onResume` with the
time spent in the background (`Background` / `Foreground { away_ms }`) states
the suspension on the resume when the ride stayed away past twice the 1 Hz
period (`BACKGROUND_SUSPEND_MS`) with no sample in between. The OS signal
arrives over JNI from `Radio.kt` (`BluetoothAdapter.ACTION_STATE_CHANGED` with
`STATE_OFF` / `STATE_TURNING_OFF` → suspended, `STATE_ON` → resumed; the
activity's `onStop` / `onResume` with `SystemClock.elapsedRealtime` →
`awayMs`), registered in `MainActivity.onCreate` (`Radio.attach`) and
forwarded from `MainActivity.onStop` / `onResume`; the receiver is registered
`RECEIVER_EXPORTED` because Bluetooth is a privileged system app that does not
send under the system UID (the action is a protected broadcast).
`sb-adapter-android`'s `radio` bridge (`deliver_word`, `install_sink`, the
one JNI entry `Java_de_xy8000_statsbiker_Radio_nativeSignal`) maps the signal
words onto `sb_ports::OsRadioSignal` and forwards them to the session-lane
sink the shell registers; `scripts/check-android-build.py` asserts `Radio.kt`
is committed, the adapter-state/lifecycle tokens (`ACTION_STATE_CHANGED`,
`EXTRA_STATE`, `STATE_OFF`, `STATE_TURNING_OFF`, `STATE_ON`, `onStop`,
`onResume`, `elapsedRealtime`, `nativeSignal`) and the `MainActivity` hooks
with `--self-test` plants. The diagnostics answers come from the OS state: the
probe's `notifications` is `NotificationManagerCompat.areNotificationsEnabled()`
and `backgroundRecording` needs API 26+, the Bluetooth runtime prerequisite and
both background setup rows (background activity not restricted, battery
optimisation exempt). **The statement on a real suspension is proven on the
device only** (BE-105: Bluetooth off mid-ride, a locked screen with the service
running).

**The edge-to-edge safe-area bridge (issue 430, card t_395e53df).** The shell
runs `enableEdgeToEdge()` and targetSdk 37 draws every page under the status
bar and the gesture bar; the UI half (#430 part 1, `ui/README.md` "Android
edge-to-edge safe area") reserves the two bands in `.sb-app-shell` from the
CSS variables `--sb-inset-top` / `--sb-inset-bottom` (fallback
`env(safe-area-inset-*)`). Android WebView below 140 reports `env()` as 0 px
even with `viewport-fit=cover` (Chromium issue 441253216; ionic-team/
capacitor#8651, tauri-apps/tauri#14240), so the insets come from Android:
`SafeArea.kt` installs `ViewCompat.setOnApplyWindowInsetsListener` on the
activity's root content view (`android.R.id.content`), reads
`WindowInsetsCompat.Type.systemBars() or Type.displayCutout()` and writes
`document.documentElement.style.setProperty('--sb-inset-top', '<N>px')` /
`'--sb-inset-bottom'` through `WebView.evaluateJavascript` on every inset
change (physical px divided by `displayMetrics.density` — the variables are
CSS px). The listener returns the insets **unchanged**: it never consumes
them, so the WebView keeps its own Chromium handling and the shell applies the
variables once. `MainActivity` calls `SafeArea.attach(this)` in `onCreate`
(after `super.onCreate`), overrides the wry hook `onWebViewCreate(webView:
WebView)` (called from `setWebView` before `setContentView`/`loadUrl`,
`wry/src/android/main_pipe.rs`) to hand the WebView to
`SafeArea.onWebViewCreate`, and calls `SafeArea.detach()` in `onDestroy`.
Because the first insets arrive before the page loads, the bridge also keeps
one `WebViewCompat.addDocumentStartJavaScript` registration armed with the
latest values for the next page load (the same androidx.webkit feature wry's
own `RustWebView` uses) and `evaluateJavascript` covers the current document.
`scripts/check-android-build.py` asserts `SafeArea.kt` is committed, its
mechanism tokens (`setOnApplyWindowInsetsListener`, `systemBars()`,
`displayCutout()`, the two CSS variable names,
`document.documentElement.style.setProperty`, `evaluateJavascript`,
`addDocumentStartJavaScript`) and the `MainActivity` hooks, with
`--self-test` plants. **On a device the Setup heading below the status bar and
the bottom action bar above the gesture bar are proven on the Android build
only** (the CI `android (apk, aarch64)` job compiles the Kotlin; the container
has no Android toolchain).

**The radio build (BE-95, D-APK-6, Q54 = a).** btleplug's own Android Java part
at the pinned version (`btleplug 0.13.5`, the version in `Cargo.lock`) is
carried verbatim under `gen/android/app/src/main/java/`:
`com/nonpolynomial.btleplug.android.impl.*` (the Rust adapter's JNI classes)
and the vendored `io.github.gedgygedgy.rust.*` jni-utils classes. Gradle
compiles them from the app module's existing `src/main/java` source set — no
second gradle module, no hand-edited gradle (`btleplug`'s `LICENSE.md` is
carried beside them as `LICENSE-btleplug.md`). `Ble.kt` is the Kotlin side of
`btleplug::platform::init`; `MainActivity.onCreate` calls `Ble.init()` after
`super.onCreate` (the generated `Rust` object loads the app's native library
there) on the Java main thread, sets the thread's context class loader to the
app's class loader (btleplug looks its Java classes up by name through it) and
calls the exported `Java_de_xy8000_statsbiker_Ble_nativeInit` in
`crates/sb-adapter-ble/src/android.rs`, which calls
`btleplug::platform::init(&mut Env)` there. The `sim` build links no btleplug,
so `Ble.init()` answers `false` there (`UnsatisfiedLinkError` caught); on
`ble` the call is idempotent across activity recreations. `sb-shell-core::wire`
references `sb_adapter_ble::android::bind_jni()` on Android in the `ble` build
so the once-exported JNI symbol stays linked into the app's `cdylib`. The
`ble` feature of this crate forwards to `sb-shell-core/ble`; the `android (apk)`
job builds `--features shell,ble`. `btleplug`'s Java classes are in the dex
because the release build keeps them (the BE-93 ProGuard rules
`-keep class com.nonpolynomial.** { *; }` / `-keep class io.github.gedgygedgy.** { *; }`),
and the job asserts both the classes in the dex bytes and
`lib/arm64-v8a/libsb_shell_phone_lib.so` in the APK. What the radio actually
does — scan, pair and control of the Kickr, the Assioma pedals and a Garmin
strap — is proven only on the device (operator acceptance, PLT-01).

**The release signing config (BE-97, D-APK-8, Q53 = a).**
`gen/android/app/build.gradle.kts` creates the `release` signing config
(`signingConfigs { create("release") { … } }`, Tauri "Android Code Signing")
from `rootProject.file("keystore.properties")` with its `keyAlias`,
`keyPassword`, `storeFile` and `storePassword` keys, and assigns it to the
`release` buildType — **only when the file exists**: without it a PR/main run
builds an unsigned `…-release-unsigned.apk`. The `android (apk, aarch64)` job
writes `gen/android/keystore.properties` (`keyAlias`, `password`, `storeFile`
→ `$RUNNER_TEMP/keystore.jks`) and decodes the keystore **from GitHub Secrets
only** (`ANDROID_KEY_BASE64`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`);
with all three set the APK is signed and `apksigner verify --print-certs
--verbose` must report `Verifies` and print a certificate SHA-256 equal to
the repository variable `ANDROID_CERT_SHA256`; without them a PR/main run
builds unsigned and says so in the log, and a **tag** run fails loudly. The
step removes `keystore.properties` and the decoded keystore at the end; the
root `.gitignore` ignores `keystore.properties`, `*.jks`, `*.keystore` and
`*.idsig`, and `scripts/check-android-build.py` fails if any of them is
tracked or if the workflow references any secret beyond the three. **The
signing key is created once by the operator and never changes** (Android's
update model; a new key needs an uninstall, which deletes the local rides) —
the one-time `keytool` command and the secret/variable names are in
[`docs/planning/android-apk-plan.md`](../../docs/planning/android-apk-plan.md) §7 step 5.

**The release asset (BE-98, PLT-01, CAP-07 AC1, D-APK-8, NFR-64).**
`release.yml` gains an `android` job beside `build`: for a pushed `v*` tag or a
`rebuild_tag` dispatch (the run condition of `build`, `needs: version`) it
checks out the tag, asserts it with `scripts/release-version.py check --tag` +
`scripts/export-version.py --check`, sets up JDK 17 + the Android SDK + NDK
r27d + the `aarch64-linux-android` target + node 24 (`ui/dist`), installs
`tauri-cli`, asserts the committed `gen/android` tree, writes
`gen/android/app/tauri.properties` (`scripts/android-version.py --write`),
**requires** the release keystore from the three GitHub Secrets (a release
build is never unsigned — the step refuses without them), builds
`cargo tauri android build --apk --target aarch64 --features shell,ble --ci`,
and asserts the built APK **before** packaging: `aapt2 dump badging`
(`package: name='de.xy8000.statsbiker'`, the tag's `versionName`, the derived
`versionCode`, `minSdkVersion 24`), `aapt2 dump permissions` (the BE-93
permissions), the dex/native assertions (BE-95), `apksigner verify
--print-certs --verbose` against `ANDROID_CERT_SHA256`. It packages
`dist/statsbiker-<v>-android-arm64-v8a.apk` and
`dist/statsbiker-<v>-android-arm64-v8a.apk.sha256` (`sha256sum`), uploads them
as `release-assets-android` (upload-artifact@v4 keeps artifact names unique
per run), and the `release` job — now `needs: [version, build, android]` —
downloads both asset sets into `dist/`, re-checks the APK's `.sha256` and
publishes `dist/*.apk` beside the tarball and the AppImage. A red `android`
job blocks the release. The laptop's release path is untouched;
`scripts/check-android-build.py` asserts the release job's steps, the asset
naming pattern, the verification before upload, that laptop path and the plan's
§7 step 6 device-acceptance checklist. **The install, start, three-taps,
one-ride and BLE pass on the phone is the operator's device acceptance at the
stop point after order 66** (recorded on BE-98's card; checklist in
[`docs/planning/android-apk-plan.md`](../../docs/planning/android-apk-plan.md) §7 step 6).

The **PLT-22 device acceptance checklist** (BE-105) is
[`docs/planning/android-apk-plan.md`](../../docs/planning/android-apk-plan.md)
§7 step 6 item 7: the screen-off ride (the clock and samples carry on, no
second ride, the drawer notification and the service in `Active apps`, the
awake workout screen), the notification permission (the ride still records,
the drawer empty, `Active apps` only), the reopen after a system-initiated kill
(`adb shell am kill de.xy8000.statsbiker` or the Task Manager `Stop`), the
suspended radio (Bluetooth off mid-ride), the Diagnostics `Background recording`
/ `Notifications` rows against the OS grants and the report line — executed on
the signed release APK `statsbiker-<v>-android-arm64-v8a.apk`
(`de.xy8000.statsbiker`) and recorded on BE-105's card. **The pass itself is
not claimed here:** the phone APK is built by `android (apk, aarch64)` on every
PR (BE-91/BE-95/BE-97/BE-99/BE-100/BE-104) and shipped as a release asset by
BE-98.

## Toolchain and checks

The Android toolchain (JDK 17, Android SDK, NDK r27d, `tauri-cli`, Gradle) is
CI-only: this machine has no SDK/NDK/JDK and does not build an APK. The
GitHub Actions jobs are the gate:

- `platforms.yml` `android (check, aarch64-linux-android)` — NDK r27d,
  `ANDROID_API 24`, the workspace cross-check plus
  `cargo check -p sb-shell-phone --features shell --target aarch64-linux-android --locked`,
  `--features shell,sim` and `--features ble` (BE-95; it builds `ui/dist`
  first: `generate_context!` reads `frontendDist` at compile time);
- `architecture.yml` `shell` matrix — the phone shell on Linux with
  `webkit2gtk` (`--features shell` and `--features shell,sim`), like the
  laptop;
- `android (apk, aarch64)` (BE-91/BE-92/BE-93/BE-95/BE-97/BE-99/BE-100) asserts the
  committed `gen/android` tree (it does **not** call `tauri android init`),
  writes `gen/android/app/tauri.properties` from `Cargo.toml`, reads the
  release keystore from the three GitHub Secrets into
  `gen/android/keystore.properties` (or builds unsigned and says so when they
  are absent on a PR/main run; a tag run fails loudly), builds the `shell,ble`
  (radio) APK and asserts its package name, versionName, versionCode and
  minSdk with `aapt2 dump badging`, the Bluetooth/location and the four
  recording foreground-service permissions (`POST_NOTIFICATIONS`,
  `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_CONNECTED_DEVICE`, `WAKE_LOCK`) with
  `aapt2 dump permissions`, the one `<service>` (`.RideRecordingService`,
  `foregroundServiceType="connectedDevice"`, `exported="false"`) with
  `aapt2 dump xmltree --file AndroidManifest.xml`, the optional `bluetooth_le`
  feature (`uses-feature-not-required`, never `uses-feature`), the btleplug Java
  classes in the dex string pool (`com.nonpolynomial.**`,
  `io.github.gedgygedgy.**`), the recording foreground service class
  `de/xy8000/statsbiker/RideRecordingService` in the dex and the native library
  `lib/arm64-v8a/libsb_shell_phone_lib.so` with `unzip`/`strings`, and — when
  the signing secrets are set — asserts the signer with `apksigner verify
  --print-certs --verbose` against the repository variable
  `ANDROID_CERT_SHA256`;
- `release.yml` `android` (BE-98) — the same toolchain and steps for a tag or
  `rebuild_tag`, with the release keystore **required**, the `aapt2`/`apksigner`
  assertions before packaging and `statsbiker-<v>-android-arm64-v8a.apk` +
  `.sha256` published as release assets beside the tarball and AppImage;
- `ci.yml` `design` job — `scripts/android-version.py --self-test` and
  `scripts/check-android-build.py` (+ `--self-test`): `tauri.conf.json`, the
  apk job's steps (radio variant, dex/native assertions, release signing and
  the `secrets.` allowlist of the three signing secrets), `release.yml`'s
  android job and release wiring, `gen/android` tracked with no build outputs,
  the release signing config in `app/build.gradle.kts` (conditional on
  `keystore.properties`), the root `.gitignore` not shadowing `gen/android`
  and ignoring signing key material, the BE-93 manifest, the BE-99 recording
  foreground-service manifest contract (the four permissions and the one
  `connectedDevice` service, no other service or receiver), the BE-100
  `RideRecordingService.kt` source contract (channel, `IMPORTANCE_LOW`,
  `PRIORITY_LOW`, `PARTIAL_WAKE_LOCK`, `START_NOT_STICKY`, the Bluetooth
  prerequisite), the BE-103 non-sticky guard (never `START_STICKY`) and the
  `Probe.kt` glue tokens, the ProGuard keep
  rules, the carried btleplug Java sources and `Ble.kt`/`Ble.init()` (BE-95),
  no location API in the phone sources and no tracked keystore.

**16 KB page size.** The APK must be 16 KB page-size aligned: `lib/arm64-v8a/libsb_shell_phone_lib.so` ships uncompressed with `extractNativeLibs=false`, so bionic mmaps the `.so` straight out of the APK and refuses a library whose ELF program headers are only 4 KB aligned (`program alignment (4096) cannot be smaller than system page size (16384)`) — the v0.1.18 release APK died in `dlopen` before the first frame on Android 15 QPR+/16. NDK r27d (pinned in both Android jobs) does not default to 16 KB, so `.cargo/config.toml` passes `-Wl,-z,max-page-size=16384` and `-Wl,-z,common-page-size=16384` for `aarch64-linux-android` (lld pads the `GNU_RELRO` end to the common page size, not the max page size — without the second flag T3 passes only by layout luck); `scripts/apk_launch_test.py` is the gate (run by `platforms.yml` `android (apk, aarch64)` and `release.yml` `android` on the packaged APK before the artifact upload, and `--self-test` in the `ci.yml` `design` job) — it asserts the stored + 16 KB-aligned `.so`, `p_align >= 0x4000` on every `PT_LOAD`, the 16 KB-aligned `GNU_RELRO` end, the JNI symbol of every Kotlin `external fun`, the embedded frontend and the APK Signing Block. A real launch is still only proven on a device (§7 step 6 of the plan).

Locally: `cargo check -p sb-shell-phone`, `cargo fmt --all --check`,
`cargo clippy -p sb-shell-phone --all-targets -- -D warnings` (default
features need no system libraries); `--features shell` needs webkit2gtk.

## Error reports — what to do when the app dies at launch (PLT-25, DSN-09)

The APK writes what killed it to its own storage and shows it on the next start:
`<filesDir>/errors/` (`launch.log` breadcrumbs one line per process start;
`android-<epoch>-<thread>.txt` for an uncaught exception; `kotlin-init-<epoch>.txt`
when `MainActivity.onCreate` dies before the first frame — written by the
`SbApplication` `Application` subclass, declared `android:name=".SbApplication"`
in the manifest, and the `try/catch` around `super.onCreate`), plus
`rust-panic-<epoch>.txt` (the panic hook in `sb_shell_core::run`) and
`start-error-<epoch>.txt` (the `run()` error path before `exit(1)`). The folder
keeps at most 10 files and 256 KB, oldest deleted first; nothing is uploaded and
no report carries a secret, credential or ride data. **Next time the app dies:**
start it again → **Settings → Diagnostics → `Error reports · <count>`** (or the
`Error reports` button on the failed-start screen) → tap the newest report to
read it → **`Export`** (or **`Export all`**) and send us the `.txt`; the same
reports ride in **`Export diagnostics`** under `errors`. With a cable and adb
the system crash buffer has the same death: `adb logcat -b crash` (a release
APK is not `debuggable`, so `adb run-as` cannot read the app's files).

## The questions this round carries

Answers of 2026-12-25 (see
[`docs/planning/android-apk-plan.md`](../../docs/planning/android-apk-plan.md)
and [`android-apk-questions.md`](../../docs/planning/android-apk-questions.md)):

- **Q55 = c** — identifier `de.xy8000.statsbiker`, display name `StatsBiker`
  (the plan's recommended `de.lpeters3.statsbiker` is the laptop's
  identifier and stays untouched there; the phone identifier is permanent once
  installed).
- **Q53 = a** — the operator's own release keystore in GitHub Secrets
  (`ANDROID_KEY_BASE64`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`) plus the
  repository variable `ANDROID_CERT_SHA256`; the release signing config and
  the signer assertion land with BE-97, the release asset with BE-98.
- **Q54 = a** — btleplug's own Java/JNI at the pinned version (BE-95).
- **Q56 = c** — PLT-22 whole is in scope of this round (foreground service,
  notification, wake/screen state, reopen-into-the-same-ride after a system
  kill, the suspended-radio statement; BE-94 and the plan amendment after
  order 60). BE-99 declares the four foreground-service permissions and the one
  `connectedDevice` `<service>` in the manifest; BE-100 implements the service
  (`RideRecordingService.kt`), the ride-state notification, the partial wake
  lock, the JNI bridge and the probe’s real `background_recording` /
  `notifications` answers. The screen-off ride is the operator’s device
  acceptance (BE-105).
- **Q57 = b** — the Android keystore (`keyring-core` +
  `android-native-keyring-store`) goes into `sb-adapter-secret`, so the phone
  can upload (BE-96).
- **D-APK-4** — one ABI, `aarch64`, and the first APK is the `sim` build.
- **D-APK-5** — no `version` in `tauri.conf.json`; the Android version fields
  are derived from `Cargo.toml` in the build job (`scripts/android-version.py`,
  BE-91).

No app may depend on another app (architecture rule R2); the shared shell
lives in `crates/sb-shell-core` at layer 4 and this root only adds the
context, the entry point and the configuration.
