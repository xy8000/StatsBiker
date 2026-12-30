//! The laptop's screen-awake control (BE-101, PLT-22, issue 659).
//!
//! On the phone `sb_ports::ScreenAwakePort` is the activity window's
//! `FLAG_KEEP_SCREEN_ON` (`sb-adapter-android::AndroidScreenAwake`). The Linux
//! laptop has no window flag: its display is blanked by the desktop session
//! when the session goes idle, and a program asks the session not to over
//! D-Bus. This module is that control: it holds the session's inhibition while
//! the workout screen is visible (`set_screen_awake(true)`), releases it when
//! the screen is left (`false`) and when the control is dropped (the window
//! closed while riding).
//!
//! The services asked, in this order — the first one that grants an inhibition
//! holds the screen for us:
//!
//! 1. `org.freedesktop.ScreenSaver` at `/org/freedesktop/ScreenSaver`:
//!    `Inhibit(application_name, reason_for_inhibit) -> cookie` and
//!    `UnInhibit(cookie)` — the freedesktop idle-inhibition interface
//!    (`people.freedesktop.org/~hadess/idle-inhibition-spec/re01.html`),
//!    answered by KDE Plasma, Xfce, Cinnamon and MATE.
//! 2. `org.gnome.SessionManager` at `/org/gnome/SessionManager`:
//!    `Inhibit(app_id, toplevel_xid, reason, flags) -> cookie` and
//!    `UnInhibit(cookie)` with `flags = 8` (`INHIBIT_MARK_SESSION_IDLE`: the
//!    bit that keeps the session from being marked idle, the transition that
//!    blanks the screen; 1 is logout, 2 user switch, 4 suspend). GNOME is
//!    Ubuntu's default desktop and does not serve the freedesktop interface;
//!    Chromium's `PowerSaveBlocker` asks the same two interfaces with the same
//!    flag (`content/browser/power_save_blocker_linux.cc`).
//!
//! The calls go through `zbus`, the workspace's one D-Bus client: it is
//! already in the Linux graph as `keyring`'s Secret Service store (5.19), so
//! the shipped Linux laptop build gains no crate and no wire format is written
//! by hand here (PLT-20, NFR-60). They are part of the laptop shell build
//! (`--features shell`, the build that ships): the default library build (the
//! workspace tests, the `sim` harness) wires no session bridge and answers
//! `false`, as `wire`'s `NoScreenAwake` does. `org.freedesktop.PowerManagement`
//! is not asked: it is the superseded interface the two above replaced. The
//! Windows (`SetThreadExecutionState`) and macOS (`IOPMAssertionCreateWithName`)
//! desktops are not shipped laptop builds: `wire::select_screen_awake` keeps
//! `NoScreenAwake` there, which changes nothing and answers `false`.
//!
//! Whether the display really stays on is the operator's device acceptance.
//! Over the fake bridges below the tests prove the state machine — one
//! inhibition per request, released once — that a missing or refusing session
//! answers `false` and never panics, and that dropping the control releases the
//! hold.

use std::sync::{Mutex, MutexGuard, PoisonError};

use sb_ports::ScreenAwakePort;

/// The application the session shows next to the inhibition: both interfaces
/// take the application's identity (`org.freedesktop.ScreenSaver` asks for a
/// reverse-domain name; GNOME's `app_id` is the app id the bundle carries).
pub(crate) const APP_NAME: &str = "de.xy8000.statsbiker";

/// The reason the desktop's inhibitor list shows while the workout screen is
/// visible (`reason_for_inhibit` / `reason`).
pub(crate) const REASON: &str = "StatsBiker workout screen is visible";

/// What the control asks of the desktop session: private to the crate, so the
/// D-Bus bridge (Linux) and the fake bridges (tests) implement one trait.
pub(crate) trait ScreenAwakeBridge: Send + Sync {
    /// Hold the display awake and answer the guard that releases the hold when
    /// it is dropped. `None` when the service is not on the bus, refused or
    /// answered no cookie.
    fn hold(&self, app: &str, reason: &str) -> Option<Box<dyn ScreenAwakeHold>>;
}

/// One held inhibition. Dropping the guard releases it: the port's
/// `set_screen_awake(false)` drops it, and so does dropping the control.
pub(crate) trait ScreenAwakeHold: Send + Sync {}

/// The laptop's [`ScreenAwakePort`] (BE-101, PLT-22, issue 659): one
/// inhibition at a time over the session's services, asked in order.
pub(crate) struct DesktopScreenAwake {
    bridges: Vec<Box<dyn ScreenAwakeBridge>>,
    held: Mutex<Option<Box<dyn ScreenAwakeHold>>>,
}

impl DesktopScreenAwake {
    /// The Linux desktop control: the freedesktop idle-inhibition interface
    /// first, GNOME's session manager second (see [`session_bridges`]).
    pub(crate) fn linux_session() -> Self {
        Self::with_bridges(session_bridges())
    }

    /// A control over the given services, asked in order: the tests drive the
    /// state machine over their own bridge with no session bus.
    fn with_bridges(bridges: Vec<Box<dyn ScreenAwakeBridge>>) -> Self {
        Self {
            bridges,
            held: Mutex::new(None),
        }
    }

    fn locked(&self) -> MutexGuard<'_, Option<Box<dyn ScreenAwakeHold>>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ScreenAwakePort for DesktopScreenAwake {
    /// `true` when this control holds the display awake after the call — the
    /// inhibition taken now, or already held (never a second one) — and
    /// `false` when no service granted one. `awake = false` drops the one
    /// inhibition, answering `true` when there was one to release and `false`
    /// when nothing was held.
    fn set_screen_awake(&self, awake: bool) -> bool {
        let mut held = self.locked();
        if awake {
            if held.is_some() {
                return true;
            }
            for bridge in &self.bridges {
                if let Some(guard) = bridge.hold(APP_NAME, REASON) {
                    *held = Some(guard);
                    return true;
                }
            }
            return false;
        }
        held.take().is_some()
    }
}

impl Drop for DesktopScreenAwake {
    /// The shell dropped the control with the workout screen still visible
    /// (the window closed while riding): drop the guard so the session lets
    /// the display turn off normally again.
    fn drop(&mut self) {
        let _ = self.set_screen_awake(false);
    }
}

/// `org.gnome.SessionManager.Inhibit` flag bit 8 (`INHIBIT_MARK_SESSION_IDLE`):
/// the session may not be marked idle, the transition that blanks the screen
/// (1 logout, 2 user switch, 4 suspend).
#[cfg(any(feature = "shell", test))]
const INHIBIT_IDLE: u32 = 8;

/// One session-bus inhibition service: its bus name, object path and
/// interface, and whether `Inhibit` is GNOME's four-argument shape.
#[cfg(any(feature = "shell", test))]
#[derive(Clone, Copy)]
struct Service {
    name: &'static str,
    path: &'static str,
    interface: &'static str,
    gnome: bool,
}

/// The freedesktop idle-inhibition interface (KDE Plasma, Xfce, Cinnamon,
/// MATE): `Inhibit(app_name, reason) -> cookie`.
#[cfg(any(feature = "shell", test))]
const SCREEN_SAVER: Service = Service {
    name: "org.freedesktop.ScreenSaver",
    path: "/org/freedesktop/ScreenSaver",
    interface: "org.freedesktop.ScreenSaver",
    gnome: false,
};

/// GNOME's session manager (Ubuntu's default desktop):
/// `Inhibit(app_id, toplevel_xid, reason, flags) -> cookie`.
#[cfg(any(feature = "shell", test))]
const SESSION_MANAGER: Service = Service {
    name: "org.gnome.SessionManager",
    path: "/org/gnome/SessionManager",
    interface: "org.gnome.SessionManager",
    gnome: true,
};

/// The session-bus inhibition on the Linux laptop (`zbus`).
#[cfg(feature = "shell")]
mod bus {
    use std::time::Duration;

    use zbus::blocking::connection::Builder;
    use zbus::blocking::{Connection, Proxy};

    use super::{INHIBIT_IDLE, ScreenAwakeBridge, ScreenAwakeHold, Service};

    /// How long one `Inhibit`/`UnInhibit` call may wait: the command runs on a
    /// blocking thread of the shell, and a session service that never answers
    /// must not hold that thread.
    const CALL_TIMEOUT: Duration = Duration::from_secs(5);

    /// The bridge over one session service.
    pub(super) struct SessionBus {
        service: Service,
    }

    impl SessionBus {
        pub(super) const fn over(service: Service) -> Self {
            Self { service }
        }

        /// The cookie the service granted, `None` when the service is not on
        /// the bus, refused the inhibition or answered no cookie.
        fn inhibit(&self, connection: &Connection, app: &str, reason: &str) -> Option<u32> {
            let proxy = Proxy::new(
                connection,
                self.service.name,
                self.service.path,
                self.service.interface,
            )
            .ok()?;
            let cookie: u32 = if self.service.gnome {
                proxy
                    .call("Inhibit", &(app, 0u32, reason, INHIBIT_IDLE))
                    .ok()?
            } else {
                proxy.call("Inhibit", &(app, reason)).ok()?
            };
            Some(cookie)
        }
    }

    impl ScreenAwakeBridge for SessionBus {
        fn hold(&self, app: &str, reason: &str) -> Option<Box<dyn ScreenAwakeHold>> {
            let connection = Builder::session().ok()?.method_timeout(CALL_TIMEOUT);
            let connection = connection.build().ok()?;
            let cookie = self.inhibit(&connection, app, reason)?;
            Some(Box::new(Held {
                connection,
                service: self.service,
                cookie,
            }))
        }
    }

    /// One inhibition the session granted: `UnInhibit(cookie)` on drop closes
    /// the session connection afterwards, so the session also lets go of an
    /// inhibition whose release call fails.
    struct Held {
        connection: Connection,
        service: Service,
        cookie: u32,
    }

    impl ScreenAwakeHold for Held {}

    impl Drop for Held {
        fn drop(&mut self) {
            let Ok(proxy) = Proxy::new(
                &self.connection,
                self.service.name,
                self.service.path,
                self.service.interface,
            ) else {
                return;
            };
            let _ = proxy.call_method("UnInhibit", &(self.cookie,));
        }
    }
}

/// The session bridges the laptop shell build asks, in order: the freedesktop
/// idle-inhibition interface, then GNOME's session manager.
#[cfg(feature = "shell")]
fn session_bridges() -> Vec<Box<dyn ScreenAwakeBridge>> {
    vec![
        Box::new(bus::SessionBus::over(SCREEN_SAVER)),
        Box::new(bus::SessionBus::over(SESSION_MANAGER)),
    ]
}

/// A build without the `shell` feature is no shipped laptop app (the workspace
/// tests, the `sim` harness): it wires no session bridge and answers `false`,
/// as `NoScreenAwake` does.
#[cfg(not(feature = "shell"))]
fn session_bridges() -> Vec<Box<dyn ScreenAwakeBridge>> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex as StdMutex, MutexGuard as StdMutexGuard};

    use super::*;

    /// One call a fake bridge saw, in order.
    #[derive(Debug, PartialEq)]
    enum Call {
        Hold { app: String, reason: String },
        Release { cookie: u32 },
    }

    struct FakeState {
        calls: Vec<Call>,
        /// Whether this service grants an inhibition (`false` = it refuses).
        grants: bool,
        next_cookie: u32,
    }

    /// A session service double: records every call and grants or refuses.
    #[derive(Clone)]
    struct FakeBridge {
        state: Arc<StdMutex<FakeState>>,
    }

    impl FakeBridge {
        fn granting() -> Self {
            Self {
                state: Arc::new(StdMutex::new(FakeState {
                    calls: Vec::new(),
                    grants: true,
                    next_cookie: 41,
                })),
            }
        }

        fn refusing() -> Self {
            let bridge = Self::granting();
            bridge.locked().grants = false;
            bridge
        }

        fn locked(&self) -> StdMutexGuard<'_, FakeState> {
            self.state.lock().unwrap_or_else(PoisonError::into_inner)
        }

        fn calls(&self) -> Vec<Call> {
            std::mem::take(&mut self.locked().calls)
        }
    }

    impl ScreenAwakeBridge for FakeBridge {
        fn hold(&self, app: &str, reason: &str) -> Option<Box<dyn ScreenAwakeHold>> {
            let mut state = self.locked();
            state.calls.push(Call::Hold {
                app: app.to_owned(),
                reason: reason.to_owned(),
            });
            if !state.grants {
                return None;
            }
            let cookie = state.next_cookie;
            state.next_cookie += 1;
            drop(state);
            Some(Box::new(FakeHold {
                state: Arc::clone(&self.state),
                cookie,
            }))
        }
    }

    /// The guard a granting fake bridge answers: its drop is the release.
    struct FakeHold {
        state: Arc<StdMutex<FakeState>>,
        cookie: u32,
    }

    impl ScreenAwakeHold for FakeHold {}

    impl Drop for FakeHold {
        fn drop(&mut self) {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.calls.push(Call::Release {
                cookie: self.cookie,
            });
        }
    }

    fn control(bridges: &[FakeBridge]) -> DesktopScreenAwake {
        DesktopScreenAwake::with_bridges(
            bridges
                .iter()
                .map(|bridge| Box::new(bridge.clone()) as Box<dyn ScreenAwakeBridge>)
                .collect(),
        )
    }

    /// BE-101: `sb-shell-core` shares the control across its command threads
    /// (`Arc<dyn ScreenAwakePort + Send + Sync>`), so the type must be
    /// `Send + Sync`; this fails to compile otherwise.
    #[test]
    fn the_desktop_screen_awake_control_is_send_sync_for_the_shell() {
        fn assert_send_sync<T: Send + Sync + 'static>() {}
        assert_send_sync::<DesktopScreenAwake>();
    }

    /// Issue 659: the two Linux services are the researched interfaces — the
    /// freedesktop idle-inhibition one, then GNOME's session manager with the
    /// idle flag bit 8.
    #[test]
    fn the_linux_services_are_the_freedesktop_and_gnome_ones() {
        assert_eq!(SCREEN_SAVER.name, "org.freedesktop.ScreenSaver");
        assert_eq!(SCREEN_SAVER.path, "/org/freedesktop/ScreenSaver");
        assert_eq!(SCREEN_SAVER.interface, "org.freedesktop.ScreenSaver");
        const {
            assert!(!SCREEN_SAVER.gnome);
        }
        assert_eq!(SESSION_MANAGER.name, "org.gnome.SessionManager");
        assert_eq!(SESSION_MANAGER.path, "/org/gnome/SessionManager");
        assert_eq!(SESSION_MANAGER.interface, "org.gnome.SessionManager");
        const {
            assert!(SESSION_MANAGER.gnome);
        }
        assert_eq!(INHIBIT_IDLE, 8, "INHIBIT_MARK_SESSION_IDLE");
        assert_eq!(APP_NAME, "de.xy8000.statsbiker");
        assert!(!REASON.is_empty());
    }

    /// Issue 659: the first service that grants an inhibition holds the
    /// screen; a service that refuses is asked once and never again while the
    /// hold lasts.
    #[test]
    fn the_first_service_that_grants_holds_the_display_awake() {
        let refusing = FakeBridge::refusing();
        let granting = FakeBridge::granting();
        let control = control(&[refusing.clone(), granting.clone()]);

        assert!(control.set_screen_awake(true));
        assert_eq!(
            refusing.calls(),
            [Call::Hold {
                app: APP_NAME.to_owned(),
                reason: REASON.to_owned(),
            }],
            "the freedesktop service is asked first and refuses"
        );
        assert_eq!(
            granting.calls(),
            [Call::Hold {
                app: APP_NAME.to_owned(),
                reason: REASON.to_owned(),
            }],
            "GNOME's session manager then grants the inhibition"
        );

        assert!(control.set_screen_awake(false));
        assert!(
            refusing.calls().is_empty(),
            "the refusing service is not asked again"
        );
        assert_eq!(
            granting.calls(),
            [Call::Release { cookie: 41 }],
            "the granted cookie is released once"
        );
    }

    /// Issue 659: a second `true` keeps the one inhibition — the workout
    /// screen mounting again does not stack inhibitors on the session.
    #[test]
    fn a_second_awake_request_holds_no_second_inhibition() {
        let granting = FakeBridge::granting();
        let control = control(std::slice::from_ref(&granting));

        assert!(control.set_screen_awake(true));
        assert!(control.set_screen_awake(true));
        assert_eq!(
            granting.calls(),
            [Call::Hold {
                app: APP_NAME.to_owned(),
                reason: REASON.to_owned(),
            }],
            "one hold, answered true both times"
        );

        assert!(control.set_screen_awake(false));
        assert_eq!(granting.calls(), [Call::Release { cookie: 41 }]);
    }

    /// Issue 659: `false` releases the one hold and answers `true`; a second
    /// `false` has nothing to release and answers `false`.
    #[test]
    fn leaving_the_screen_releases_the_one_hold() {
        let granting = FakeBridge::granting();
        let control = control(std::slice::from_ref(&granting));

        assert!(!control.set_screen_awake(false), "nothing is held yet");
        assert!(
            granting.calls().is_empty(),
            "no service is asked to release nothing"
        );

        assert!(control.set_screen_awake(true));
        assert!(control.set_screen_awake(false));
        assert!(
            !control.set_screen_awake(false),
            "the second false has nothing left to release"
        );
        assert_eq!(
            granting.calls(),
            [
                Call::Hold {
                    app: APP_NAME.to_owned(),
                    reason: REASON.to_owned(),
                },
                Call::Release { cookie: 41 },
            ],
            "one hold and one release for the whole ride screen visit"
        );
    }

    /// Issue 659: a session that grants nothing (no bus, no service, a
    /// refusal) answers `false` for both requests and never panics.
    #[test]
    fn a_session_with_no_granting_service_answers_false_and_never_panics() {
        let first = FakeBridge::refusing();
        let second = FakeBridge::refusing();
        let control = control(&[first.clone(), second.clone()]);

        assert!(!control.set_screen_awake(true));
        assert!(!control.set_screen_awake(false));
        assert_eq!(
            first.locked().calls.len(),
            1,
            "each service was asked exactly once"
        );
        assert_eq!(second.locked().calls.len(), 1);
        assert!(
            !control.set_screen_awake(true),
            "a later request asks the services again"
        );
    }

    /// Issue 659: dropping the control with the screen held awake (the window
    /// closed while riding) releases the inhibition.
    #[test]
    fn dropping_the_control_releases_a_held_inhibition() {
        let granting = FakeBridge::granting();
        let control = control(std::slice::from_ref(&granting));

        assert!(control.set_screen_awake(true));
        let _ = granting.calls();
        drop(control);
        assert_eq!(
            granting.calls(),
            [Call::Release { cookie: 41 }],
            "the drop of the control releases the session's hold"
        );
    }

    /// Issue 659: dropping a control that holds nothing asks no service.
    #[test]
    fn dropping_an_idle_control_asks_no_service() {
        let granting = FakeBridge::granting();
        let control = control(std::slice::from_ref(&granting));
        drop(control);
        assert!(granting.calls().is_empty());
    }

    /// Issue 659: the wired Linux control answers `false` when nothing is
    /// held, and a `true`/`false` pair releases what the `true` took — with
    /// or without a session bus on this machine.
    #[test]
    fn the_wired_linux_control_answers_consistently() {
        let control = DesktopScreenAwake::linux_session();
        assert!(
            !control.set_screen_awake(false),
            "a fresh control holds nothing"
        );
        let held = control.set_screen_awake(true);
        assert_eq!(
            control.set_screen_awake(false),
            held,
            "the release answers the hold the true request took"
        );
    }

    /// Issue 659: the two session services come with the laptop shell build
    /// (`--features shell`, the build that ships); the default library build
    /// (the workspace tests, the `sim` harness) wires none and answers `false`
    /// for both requests, as `NoScreenAwake` does.
    #[test]
    fn only_the_shell_build_wires_the_two_linux_session_services() {
        let control = DesktopScreenAwake::linux_session();
        #[cfg(feature = "shell")]
        assert_eq!(
            control.bridges.len(),
            2,
            "the freedesktop service first, GNOME's session manager second"
        );
        #[cfg(not(feature = "shell"))]
        {
            assert!(
                control.bridges.is_empty(),
                "no app shell, no session bridge"
            );
            assert!(
                !control.set_screen_awake(true),
                "the library build holds nothing"
            );
        }
    }
}
