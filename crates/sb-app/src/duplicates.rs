//! The duplicate detection and merge use cases (BE-41, DATA-07, Q36 = b).
//!
//! Q36 = b: v0.2 ships the detection, the merge command and their tests only
//! — no duplicate dialog, no `Keep both` action and no shell surface for a
//! merge; the `DSN-06` dialog waits for import/sync in v0.4. These use cases
//! are driven by the tests and by the v0.4 shell, never by a v0.2 screen.
//!
//! The detection rule itself lives in [`sb_ports::detect_duplicate_candidates`]
//! (used by both the SQLite adapter and the in-memory double); the merge is
//! one insert-only `ride_merges` row that never deletes, copies or resamples
//! either raw log. **The use case owns the clock:** the merge instant is read
//! from [`ClockPort`] here and passed to the port as an epoch-millisecond
//! value.

use sb_domain::RideId;
use sb_ports::{ClockPort, DuplicateCandidate, DuplicatesPort, RideMerge};

use crate::error::AppError;

/// The duplicate candidate pairs over the finalised rides (DATA-07, BE-41):
/// the port's query, with the detection rule already applied. No v0.2 screen
/// renders the list (Q36 = b).
pub fn duplicate_candidates(
    duplicates: &dyn DuplicatesPort,
) -> Result<Vec<DuplicateCandidate>, AppError> {
    Ok(duplicates.duplicate_candidates()?)
}

/// Merge `duplicate_ride_id` into `primary_ride_id` (DATA-07, BE-41, Q36 = b):
/// write one insert-only `ride_merges` row at the current [`ClockPort`]
/// instant without deleting, copying or resampling either raw log.
///
/// The same ride named twice is refused with [`AppError::MergeRefused`]; the
/// port refuses an unknown or unfinalised ride and a duplicate that is
/// already part of a merge (a loud, permanent store error).
pub fn merge_rides(
    duplicates: &mut dyn DuplicatesPort,
    clock: &dyn ClockPort,
    primary_ride_id: &str,
    duplicate_ride_id: &str,
) -> Result<RideMerge, AppError> {
    let primary = RideId::new(primary_ride_id)?;
    let duplicate = RideId::new(duplicate_ride_id)?;
    if primary == duplicate {
        return Err(AppError::MergeRefused {
            reason: "a ride cannot be merged into itself",
        });
    }
    Ok(duplicates.merge_rides(&primary, &duplicate, clock.epoch_millis())?)
}
