//! The sync vocabulary the core owns (SYNC-01, SYNC-03, BE-56, D-V4-7).
//!
//! One rule lives here because two layers need the same answer and cannot be
//! allowed to disagree: the **stable `external_id`** a destination sees for a
//! ride, `statsbiker:<ride id>`. It is derived from the ride id alone, so a
//! retry, a restart and a second trigger all send the same id and the
//! destination answers "already synced" instead of creating a second activity
//! (SYNC-01, SYNC-03). The upload use case builds it from this function and
//! `sb-adapter-sync::external_id` re-exports it — one definition, no copy.
//!
//! The rule is pure: no I/O, no clock, no host name. Two clients uploading the
//! same stored ride name it the same way.

use crate::ride::RideId;

/// The namespace every uploaded ride's external id starts with. The colon is
/// part of the prefix: `statsbiker:<ride id>` never collides with another
/// client's plain ride ids.
pub const EXTERNAL_ID_PREFIX: &str = "statsbiker:";

/// The stable external id a destination sees for `ride` (SYNC-01, SYNC-03,
/// D-V4-7): `statsbiker:<ride id>`.
///
/// Derived from the ride id alone — the same ride answers the same id across
/// retries, restarts and a second upload trigger, which is what makes an
/// upload idempotent at the destination.
pub fn external_id(ride: &RideId) -> String {
    format!("{EXTERNAL_ID_PREFIX}{}", ride.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_id_is_the_namespaced_ride_id_and_stable_across_calls() {
        let ride = RideId::new("ride-0001").unwrap();
        assert_eq!(external_id(&ride), "statsbiker:ride-0001");
        assert!(external_id(&ride).starts_with(EXTERNAL_ID_PREFIX));
        assert_eq!(external_id(&ride), external_id(&ride.clone()));
    }

    #[test]
    fn two_rides_never_share_an_external_id() {
        let a = RideId::new("ride-1797444000000").unwrap();
        let b = RideId::new("ride-1797444000001").unwrap();
        assert_eq!(external_id(&a), "statsbiker:ride-1797444000000");
        assert_eq!(external_id(&b), "statsbiker:ride-1797444000001");
        assert_ne!(external_id(&a), external_id(&b));
    }
}
