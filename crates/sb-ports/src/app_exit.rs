//! The app-exit port (issue 437).
//!
//! The Android system back press (hardware key, gesture) on the root route
//! `home` has no route edge to walk (`ui/src/app.ts` `handleBack()` answers
//! `false` there), so the shell leaves the app: `leave_app` asks the platform,
//! and on the phone the running activity finishes — Android's own root back —
//! through the Kotlin `Probe` object of the phone's `gen/android`.
//!
//! The press belongs to the shell in one place: the Kotlin `AppPlugin` triggers
//! its `back-button` event as soon as a JS listener exists and then neither
//! navigates nor finishes anything itself (`AppPlugin.kt:28-46`), so the route
//! table, the origin fields and the mid-ride leave guard (PLT-16) stay in
//! `ui/src/app.ts` instead of being duplicated natively.
//!
//! On the laptop there is no Android system back: the port changes nothing and
//! answers `false`. Like the screen-awake port the answer is only "did the
//! platform accept the request" — a refusal leaves the press a no-op and the
//! next press asks again.

/// The platform's way out of the app (issue 437).
pub trait AppExitPort {
    /// Leave the app: finish the running activity so Android returns to the
    /// launcher the way its own root back does. `true` when the platform
    /// accepted the request; a platform with no Android system back (the
    /// laptop) changes nothing and answers `false`.
    fn leave_app(&self) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A platform with no Android system back — the laptop — changes nothing
    /// and answers false.
    struct NoSystemBack;

    impl AppExitPort for NoSystemBack {
        fn leave_app(&self) -> bool {
            false
        }
    }

    #[test]
    fn a_platform_without_a_system_back_refuses_to_leave() {
        let port = NoSystemBack;
        assert!(!port.leave_app());
    }
}
