//! The JNI side of the Android probe (BE-94): the calls into the Kotlin
//! `Probe` object of the phone's `gen/android`
//! (`app/src/main/java/de/xy8000/statsbiker/Probe.kt`).
//!
//! Exercised on the device only — the mapping logic is unit-tested over the
//! fake bridge in `probe.rs`. `Probe.attach(activity)` in
//! `MainActivity.onCreate` calls
//! [`Java_de_xy8000_statsbiker_Probe_nativeAttach`], which captures the
//! JavaVM and the running activity. The `Probe` class is then looked up
//! through the activity's class loader: `FindClass` on a Rust-spawned thread
//! only sees the system class loader and cannot find application classes
//! (Android JNI tips). A call that fails answers the careful default — never
//! a granted permission.

use std::sync::{Arc, Mutex, OnceLock};

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{Global, JClass, JObject, JObjectArray, JString};
use jni::refs::LoaderContext;
use jni::{Env, EnvUnowned, JValue, JavaVM, jni_sig, jni_str};
use sb_ports::SetupPermissionRow;

use crate::app_exit::AppExitBridge;
use crate::background::BackgroundBridge;
use crate::bridge::{AndroidBridge, OsState};
use crate::cluster::ClusterBridge;
use crate::document_write::DocumentWriteBridge;
use crate::screen_awake::ScreenAwakeBridge;

/// The JavaVM of the app process: captured once, when Kotlin first attaches
/// the running activity.
static VM: OnceLock<JavaVM> = OnceLock::new();

/// The running activity: replaced whenever Kotlin attaches a new one (an
/// activity recreation) and gone once it is destroyed. The `Arc` is cloned
/// out of the lock before a call, so the Android main thread is never held
/// up by a permission dialog on another thread (a dialog waits for the
/// athlete, and `attach` runs on the main thread).
static ACTIVITY: Mutex<Option<Arc<Global<JObject<'static>>>>> = Mutex::new(None);

/// `Probe.nativeAttach(activity)` — Kotlin hands the running activity to the
/// probe when `MainActivity.onCreate` runs. The `JObject` is the `Probe`
/// singleton the instance method is called on.
// The one place this crate touches `unsafe`: an exported JNI symbol needs
// `no_mangle` (the JVM resolves the name), and the crate denies unsafe code
// everywhere else.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_de_xy8000_statsbiker_Probe_nativeAttach<'caller>(
    mut unowned_env: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    activity: JObject<'caller>,
) {
    unowned_env
        .with_env(|env| -> jni::errors::Result<()> {
            if VM.get().is_none() {
                let _ = VM.set(env.get_java_vm()?);
            }
            let global = env.new_global_ref(&activity)?;
            *ACTIVITY
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Arc::new(global));
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>();
}

/// The production bridge: every call attaches the current thread and calls
/// the Kotlin `Probe` object of the running activity.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct JniBridge;

/// Attach this thread and run `call` against the `Probe` class of the running
/// activity. `None` when no activity was attached yet or the call failed.
fn with_probe<T>(
    call: impl FnOnce(&mut Env<'_>, &JClass<'_>) -> jni::errors::Result<T>,
) -> Option<T> {
    let vm = VM.get()?;
    // Clone the handle out of the lock: the call below may wait for the
    // athlete's answer on the permission dialog and must not block `attach`
    // on the Android main thread.
    let activity = ACTIVITY.lock().ok()?.as_ref()?.clone();
    vm.attach_current_thread(|env: &mut Env<'_>| -> jni::errors::Result<Option<T>> {
        let class = LoaderContext::FromObject(activity.as_obj()).load_class(
            env,
            jni_str!("de.xy8000.statsbiker.Probe"),
            true,
        )?;
        Ok(Some(call(env, &class)?))
    })
    .ok()
    .flatten()
}

/// Attach this thread and run `call` against the `Probe` class of the running
/// activity, the failure as the reason the caller reports (#434). Unlike
/// [`with_probe`] this keeps the three failure modes apart: no activity
/// attached yet, the class or the method missing (R8 renamed it), and a JNI
/// call that failed with an exception.
fn with_probe_result<T>(
    call: impl FnOnce(&mut Env<'_>, &JClass<'_>) -> jni::errors::Result<T>,
) -> Result<T, String> {
    let vm = VM
        .get()
        .ok_or_else(|| "the Android probe is not attached to an activity yet".to_owned())?;
    // Clone the handle out of the lock: the call below may wait for the
    // athlete's answer and must not block `attach` on the Android main thread.
    let activity = ACTIVITY
        .lock()
        .ok()
        .and_then(|attached| attached.as_ref().cloned())
        .ok_or_else(|| "there is no running activity".to_owned())?;
    let answer = vm
        .attach_current_thread(|env: &mut Env<'_>| -> jni::errors::Result<Option<T>> {
            let class = LoaderContext::FromObject(activity.as_obj()).load_class(
                env,
                jni_str!("de.xy8000.statsbiker.Probe"),
                true,
            )?;
            Ok(Some(call(env, &class)?))
        })
        .map_err(|error| format!("the Kotlin probe could not be called: {error}"))?;
    answer.ok_or_else(|| "the Kotlin probe answered no result".to_owned())
}

/// Attach this thread and run `call` against the Kotlin
/// `RideRecordingService` class (its companion object's `@JvmStatic` method)
/// through the running activity's class loader (BE-100, issue #694). `None`
/// when no activity was attached yet or the call failed.
fn with_background_service<T>(
    call: impl FnOnce(&mut Env<'_>, &JClass<'_>) -> jni::errors::Result<T>,
) -> Option<T> {
    let vm = VM.get()?;
    let activity = ACTIVITY.lock().ok()?.as_ref()?.clone();
    vm.attach_current_thread(|env: &mut Env<'_>| -> jni::errors::Result<Option<T>> {
        let class = LoaderContext::FromObject(activity.as_obj()).load_class(
            env,
            jni_str!("de.xy8000.statsbiker.RideRecordingService"),
            true,
        )?;
        Ok(Some(call(env, &class)?))
    })
    .ok()
    .flatten()
}

/// The production background control: calls the one static entry
/// `RideRecordingService.applyState(rideState, clusterActive)` of
/// `RideRecordingService.kt` over JNI (issue #694). A failed call answers
/// `false` — never a panic and never a phantom service.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct JniBackground;

impl BackgroundBridge for JniBackground {
    fn apply(&self, ride_state: i32, cluster_active: bool) -> bool {
        with_background_service(|env, class| {
            let answer = env.call_static_method(
                class,
                jni_str!("applyState"),
                jni_sig!("(IZ)Z"),
                &[JValue::Int(ride_state), JValue::Bool(cluster_active)],
            )?;
            answer.z()
        })
        .unwrap_or(false)
    }
}

/// The production live-notification bridge (PLT-22, CLU-10; issue #699):
/// calls the static companion methods of `RideRecordingService.kt` over JNI —
/// `configureChannel(name, description)`, `showLive(payload)` and
/// `clearLive(role)`. A failed call answers `false` — never a panic and never
/// a phantom notification.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct JniNotifications;

impl crate::notifications::NotificationBridge for JniNotifications {
    fn configure_channel(&self, name: &str, description: &str) -> bool {
        with_background_service(|env, class| -> jni::errors::Result<bool> {
            let name = JString::from_str(env, name)?;
            let description = JString::from_str(env, description)?;
            let answer = env.call_static_method(
                class,
                jni_str!("configureChannel"),
                jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Z"),
                &[JValue::Object(&name), JValue::Object(&description)],
            )?;
            answer.z()
        })
        .unwrap_or(false)
    }

    fn show(
        &self,
        role: sb_ports::NotificationRole,
        notification: &sb_ports::RideNotification,
    ) -> bool {
        let payload = crate::notifications::payload(role, notification);
        with_background_service(|env, class| -> jni::errors::Result<bool> {
            let text = JString::from_str(env, payload.as_str())?;
            let answer = env.call_static_method(
                class,
                jni_str!("showLive"),
                jni_sig!("(Ljava/lang/String;)Z"),
                &[JValue::Object(&text)],
            )?;
            answer.z()
        })
        .unwrap_or(false)
    }

    fn clear(&self, role: sb_ports::NotificationRole) -> bool {
        with_background_service(|env, class| -> jni::errors::Result<bool> {
            let word = JString::from_str(env, role.word())?;
            let answer = env.call_static_method(
                class,
                jni_str!("clearLive"),
                jni_sig!("(Ljava/lang/String;)Z"),
                &[JValue::Object(&word)],
            )?;
            answer.z()
        })
        .unwrap_or(false)
    }
}

/// `RideActionReceiver.nativeAction(action)` — the non-exported receiver
/// reports a pressed notification action over JNI (issue #699): 0 = pause,
/// 1 = resume. The word is mapped and forwarded to the shell's sink; an
/// unknown word or no registered sink is a no-op, and the answer is `true`
/// only for a known word — the Kotlin thread never sees a crash.
// The one place this crate touches `unsafe` for the receiver: an exported
// JNI symbol needs `no_mangle` (the JVM resolves the name), and the crate
// denies unsafe code everywhere else.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_de_xy8000_statsbiker_RideActionReceiver_nativeAction<'caller>(
    _unowned_env: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    action: jni::sys::jint,
) -> jni::sys::jboolean {
    crate::notifications::deliver_word(action)
}

/// The production screen-awake control (BE-101, PLT-22): calls
/// `Probe.setScreenAwake(awake)`, which sets or clears
/// `FLAG_KEEP_SCREEN_ON` on the running activity's window over JNI. A failed
/// call answers `false` — never a panic and never a phantom flag.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct JniScreenAwake;

impl ScreenAwakeBridge for JniScreenAwake {
    fn set_awake(&self, awake: bool) -> bool {
        with_probe(|env, class| {
            let answer = env.call_static_method(
                class,
                jni_str!("setScreenAwake"),
                jni_sig!("(Z)Z"),
                &[JValue::Bool(awake)],
            )?;
            answer.z()
        })
        .unwrap_or(false)
    }
}

/// The production app-exit control (issue 437): calls `Probe.leaveApp()`,
/// which posts `activity.finish()` on the Android main thread over JNI — the
/// system's own root back. A failed call answers `false` — never a panic.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct JniAppExit;

impl AppExitBridge for JniAppExit {
    fn leave(&self) -> bool {
        with_probe(|env, class| {
            let answer =
                env.call_static_method(class, jni_str!("leaveApp"), jni_sig!("()Z"), &[])?;
            answer.z()
        })
        .unwrap_or(false)
    }
}

/// Attach this thread and run `call` against the Kotlin `ClusterDiscovery`
/// object (its `@JvmStatic` methods) through the running activity's class
/// loader (Cluster-Sync-MVP, CLU-01, PLT-20). `None` when no activity was
/// attached yet or the call failed.
fn with_cluster_discovery<T>(
    call: impl FnOnce(&mut Env<'_>, &JClass<'_>) -> jni::errors::Result<T>,
) -> Option<T> {
    let vm = VM.get()?;
    let activity = ACTIVITY.lock().ok()?.as_ref()?.clone();
    vm.attach_current_thread(|env: &mut Env<'_>| -> jni::errors::Result<Option<T>> {
        let class = LoaderContext::FromObject(activity.as_obj()).load_class(
            env,
            jni_str!("de.xy8000.statsbiker.ClusterDiscovery"),
            true,
        )?;
        Ok(Some(call(env, &class)?))
    })
    .ok()
    .flatten()
}

/// Read a `-> String` answer of `ClusterDiscovery` (the TXT-attribute lines
/// of `peers()`, a words of `transportWord()` / `deviceName()`) as text.
fn cluster_text(
    call: impl FnOnce(&mut Env<'_>, &JClass<'_>) -> jni::errors::Result<String>,
) -> Option<String> {
    with_cluster_discovery(call)
}

/// The production Android NSD discovery: calls the static methods of
/// `ClusterDiscovery` (`gen/android/.../ClusterDiscovery.kt`) over JNI — the
/// platform `NsdManager` behind `sb_ports::ClusterDiscoveryPort`. A failed
/// call answers the careful default: a refused registration is `Err` (never a
/// phantom advert) and an unreadable peer list is empty.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct JniClusterDiscovery;

impl ClusterBridge for JniClusterDiscovery {
    /// `ClusterDiscovery.startService` answers `ok` or an answer line
    /// `err:<step>:<code>:<detail>` (issue 459); the answer line travels to
    /// [`crate::cluster::describe_start_failure`] unchanged.
    fn start(&self, instance: &str, port: u16, txt: &[(String, String)]) -> Result<(), String> {
        let answer = with_cluster_discovery(|env, class| -> jni::errors::Result<String> {
            let name = JString::from_str(env, instance)?;
            let empty = JString::from_str(env, "")?;
            let keys = JObjectArray::<JString>::new(env, txt.len(), &empty)?;
            let values = JObjectArray::<JString>::new(env, txt.len(), &empty)?;
            for (index, (key, value)) in txt.iter().enumerate() {
                let key_text = JString::from_str(env, key.as_str())?;
                let value_text = JString::from_str(env, value.as_str())?;
                keys.set_element(env, index, &key_text)?;
                values.set_element(env, index, &value_text)?;
            }
            let answer = env.call_static_method(
                class,
                jni_str!("startService"),
                jni_sig!(
                    "(Ljava/lang/String;I[Ljava/lang/String;[Ljava/lang/String;)Ljava/lang/String;"
                ),
                &[
                    JValue::Object(&name),
                    JValue::Int(i32::from(port)),
                    JValue::Object(&keys),
                    JValue::Object(&values),
                ],
            )?;
            let object = answer.l()?;
            let text: JString = env.cast_local::<JString>(object)?;
            text.try_to_string(env)
        });
        match answer {
            Some(text) if text.trim() == crate::cluster::START_OK => Ok(()),
            Some(text) => Err(text),
            None => Err("the Android NSD bridge is not attached to an activity yet".to_string()),
        }
    }

    fn stop(&self) {
        with_cluster_discovery(|env, class| {
            env.call_static_method(class, jni_str!("stopService"), jni_sig!("()V"), &[])
                .map(|_| ())
        });
    }

    fn refresh(&self) {
        with_cluster_discovery(|env, class| {
            env.call_static_method(class, jni_str!("refresh"), jni_sig!("()V"), &[])
                .map(|_| ())
        });
    }

    fn peers_text(&self) -> String {
        cluster_text(|env, class| {
            let answer = env.call_static_method(
                class,
                jni_str!("peers"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?;
            let object = answer.l()?;
            let text: JString = env.cast_local::<JString>(object)?;
            text.try_to_string(env)
        })
        .unwrap_or_default()
    }

    fn transport_word(&self) -> Option<String> {
        cluster_text(|env, class| {
            let answer = env.call_static_method(
                class,
                jni_str!("transportWord"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?;
            let object = answer.l()?;
            let text: JString = env.cast_local::<JString>(object)?;
            text.try_to_string(env)
        })
    }

    fn device_name(&self) -> Option<String> {
        cluster_text(|env, class| {
            let answer = env.call_static_method(
                class,
                jni_str!("deviceName"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?;
            let object = answer.l()?;
            let text: JString = env.cast_local::<JString>(object)?;
            text.try_to_string(env)
        })
    }
}

/// Attach this thread and run `call` against the Kotlin `Documents` object
/// (issue 671) through the running activity's class loader. `None` when no
/// activity was attached yet or the call failed.
fn with_documents<T>(
    call: impl FnOnce(&mut Env<'_>, &JClass<'_>) -> jni::errors::Result<T>,
) -> Option<T> {
    let vm = VM.get()?;
    let activity = ACTIVITY.lock().ok()?.as_ref()?.clone();
    vm.attach_current_thread(|env: &mut Env<'_>| -> jni::errors::Result<Option<T>> {
        let class = LoaderContext::FromObject(activity.as_obj()).load_class(
            env,
            jni_str!("de.xy8000.statsbiker.Documents"),
            true,
        )?;
        Ok(Some(call(env, &class)?))
    })
    .ok()
    .flatten()
}

/// The production SAF document write (issue 671): calls
/// `Documents.writeDocument(uri, bytes)` over JNI — the Kotlin object writes
/// the bytes through `ContentResolver.openOutputStream(uri)` and answers the
/// status line `ok:<display name>` or `err:<detail>`. No attached activity
/// answers an `err:` line too, never a phantom success.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct JniDocumentWrite;

impl DocumentWriteBridge for JniDocumentWrite {
    fn write_document(&self, uri: &str, bytes: &[u8]) -> String {
        let answer = with_documents(|env, class| -> jni::errors::Result<String> {
            let target = JString::from_str(env, uri)?;
            let payload = env.byte_array_from_slice(bytes)?;
            let answer = env.call_static_method(
                class,
                jni_str!("writeDocument"),
                jni_sig!("(Ljava/lang/String;[B)Ljava/lang/String;"),
                &[JValue::Object(&target), JValue::Object(&payload)],
            )?;
            let object = answer.l()?;
            let text: JString = env.cast_local::<JString>(object)?;
            text.try_to_string(env)
        });
        answer.unwrap_or_else(|| {
            "err:the Android document bridge is not attached to an activity yet".to_owned()
        })
    }
}

/// `Radio.nativeSignal(signal, awayMs)` — `Radio.kt` reports one OS signal
/// over JNI (BE-104): Bluetooth state changes and the activity's
/// stop/resume. The signal is mapped and forwarded to the shell's sink; an
/// unknown word or no registered sink is a no-op.
// The one place this crate touches `unsafe` for the radio signals: an
// exported JNI symbol needs `no_mangle` (the JVM resolves the name), and the
// crate denies unsafe code everywhere else.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_de_xy8000_statsbiker_Radio_nativeSignal<'caller>(
    _unowned_env: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    signal: jni::sys::jint,
    away_ms: jni::sys::jlong,
) {
    crate::radio::deliver_word(signal, away_ms);
}

/// Read a `-> String` answer of `Probe` as the OS state word it carries. A
/// failed call is a denial, never a granted permission.
fn state_of(
    call: impl FnOnce(&mut Env<'_>, &JClass<'_>) -> jni::errors::Result<String>,
) -> OsState {
    with_probe(call)
        .as_deref()
        .map_or(OsState::Denied, OsState::from_word)
}

/// Read a no-argument `-> String` static method of `Probe` (issue 756: the OS
/// release and the device model); a failed call is the empty string.
fn string_answer(
    call: impl FnOnce(&mut Env<'_>, &JClass<'_>) -> jni::errors::Result<String>,
) -> String {
    with_probe(call).unwrap_or_default()
}

impl AndroidBridge for JniBridge {
    fn api_level(&self) -> u32 {
        let level = with_probe(|env, class| {
            env.call_static_method(class, jni_str!("apiLevel"), jni_sig!("()I"), &[])?
                .i()
        })
        .unwrap_or(0);
        u32::try_from(level).unwrap_or(0)
    }

    fn os_release(&self) -> String {
        string_answer(|env, class| {
            let answer = env.call_static_method(
                class,
                jni_str!("osRelease"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?;
            let object = answer.l()?;
            let text: JString = env.cast_local::<JString>(object)?;
            text.try_to_string(env)
        })
    }

    fn device_model(&self) -> String {
        string_answer(|env, class| {
            let answer = env.call_static_method(
                class,
                jni_str!("deviceModel"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?;
            let object = answer.l()?;
            let text: JString = env.cast_local::<JString>(object)?;
            text.try_to_string(env)
        })
    }

    fn permission_state(&self, permission: &str) -> OsState {
        state_of(|env, class| {
            let name = JString::from_str(env, permission)?;
            let answer = env.call_static_method(
                class,
                jni_str!("permissionState"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&name)],
            )?;
            let object = answer.l()?;
            let text: JString = env.cast_local::<JString>(object)?;
            text.try_to_string(env)
        })
    }

    fn battery_exemption(&self) -> OsState {
        state_of(|env, class| {
            let answer = env.call_static_method(
                class,
                jni_str!("batteryExemption"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?;
            let object = answer.l()?;
            let text: JString = env.cast_local::<JString>(object)?;
            text.try_to_string(env)
        })
    }

    fn background_activity(&self) -> OsState {
        state_of(|env, class| {
            let answer = env.call_static_method(
                class,
                jni_str!("backgroundActivity"),
                jni_sig!("()Ljava/lang/String;"),
                &[],
            )?;
            let object = answer.l()?;
            let text: JString = env.cast_local::<JString>(object)?;
            text.try_to_string(env)
        })
    }

    fn notifications_enabled(&self) -> bool {
        with_probe(|env, class| {
            let answer = env.call_static_method(
                class,
                jni_str!("notificationsEnabled"),
                jni_sig!("()Z"),
                &[],
            )?;
            answer.z()
        })
        .unwrap_or(false)
    }

    fn request_permissions(&mut self, permissions: &[&str]) -> bool {
        with_probe(|env, class| {
            let initial = JString::from_str(env, "")?;
            let array = JObjectArray::<JString>::new(env, permissions.len(), &initial)?;
            for (index, permission) in permissions.iter().enumerate() {
                let name = JString::from_str(env, *permission)?;
                array.set_element(env, index, &name)?;
            }
            let answer = env.call_static_method(
                class,
                jni_str!("requestPermissions"),
                jni_sig!("([Ljava/lang/String;)Z"),
                &[JValue::Object(&array)],
            )?;
            answer.z()
        })
        .unwrap_or(false)
    }

    fn open_settings(&mut self, row: SetupPermissionRow) -> Result<(), String> {
        // #434: three ways to fail are told apart — no activity attached, the
        // Kotlin `Probe` class or its `openSettings` method missing (R8 renamed
        // it in the release APK of v0.1.20), and Kotlin answering the reason a
        // settings screen could not be started. `""` is the success answer.
        let reason = with_probe_result(|env, class| {
            let word = JString::from_str(env, row.word())?;
            let answer = env.call_static_method(
                class,
                jni_str!("openSettings"),
                jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&word)],
            )?;
            let object = answer.l()?;
            let text: JString = env.cast_local::<JString>(object)?;
            text.try_to_string(env)
        })?;
        if reason.is_empty() {
            Ok(())
        } else {
            Err(reason)
        }
    }
}
