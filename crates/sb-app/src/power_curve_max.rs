//! The all-workouts Max power-curve use case (DATA-15, issue 788).
//!
//! The finished-ride page shows the ride's own best-effort curve next to the
//! all-workouts **Max** across every counted ride of this device's store. The
//! Max is recomputed on read from the stored power rows — never stored
//! (DATA-06): every counted ride's curve is derived with the same
//! [`sb_domain::power_curve`] and the result is their pointwise maximum
//! ([`sb_domain::max_power_curve`]). One narrow port read supplies the input.

use sb_domain::{PowerCurvePoint, max_power_curve, power_curve};
use sb_ports::RideLogPort;

use crate::error::AppError;

/// The all-workouts Max curve over every counted ride of the store (DATA-15,
/// issue 788): per duration the highest best-effort power any counted ride
/// sustained for it.
///
/// Counted rides are the port's `finalised_power_series` set — finalised, no
/// tombstone, not a merged duplicate, origin-independent — so the ride being
/// viewed is included and a ride without power, or shorter than a duration,
/// contributes nothing. Empty when no counted ride holds power; ascending
/// ladder order, never past 6 h.
pub fn power_curve_max(log: &dyn RideLogPort) -> Result<Vec<PowerCurvePoint>, AppError> {
    let series = log.finalised_power_series().map_err(AppError::Port)?;
    let curves: Vec<Vec<PowerCurvePoint>> = series
        .iter()
        .map(|ride| power_curve(&ride.samples, ride.duration_ms))
        .collect();
    Ok(max_power_curve(&curves))
}
