//! The athlete's own display name (v0.1.6 follow-up, operator request
//! 2026-12-20): the settings option that brings back the athlete line of the
//! laptop navigation rail that the v0.1.6 fix removed in favour of a
//! placeholder. There is **no default** — the empty name means "no name" and
//! nothing is shown.

use crate::error::DomainError;

/// The longest athlete name the settings accept, counted in characters (not
/// bytes): long enough for a full name, short enough for the rail foot.
pub const ATHLETE_NAME_MAX_CHARS: usize = 40;

/// Normalise and validate a typed athlete name: surrounding whitespace is
/// trimmed, the empty result means "no name" (clears the setting), control
/// characters are refused (`\n` would break the one-line rail foot) and more
/// than [`ATHLETE_NAME_MAX_CHARS`] characters are refused loudly instead of
/// being silently cut.
pub fn normalize_athlete_name(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(DomainError::AthleteNameControlChar);
    }
    let length = trimmed.chars().count();
    if length > ATHLETE_NAME_MAX_CHARS {
        return Err(DomainError::AthleteNameTooLong {
            length,
            max: ATHLETE_NAME_MAX_CHARS,
        });
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_name_is_trimmed_and_kept_as_typed() {
        assert_eq!(
            normalize_athlete_name("  Ada Lovelace  ").unwrap(),
            "Ada Lovelace"
        );
        assert_eq!(normalize_athlete_name("Anna").unwrap(), "Anna");
        // Non-ASCII characters count as one character each (bytes would be 3).
        let name = "Änne 李";
        assert_eq!(normalize_athlete_name(name).unwrap(), name);
    }

    #[test]
    fn whitespace_only_and_empty_mean_no_name() {
        assert_eq!(normalize_athlete_name("").unwrap(), "");
        assert_eq!(normalize_athlete_name("   \t ").unwrap(), "");
    }

    #[test]
    fn the_maximum_length_is_accepted_and_one_more_is_refused() {
        let longest = "a".repeat(ATHLETE_NAME_MAX_CHARS);
        assert_eq!(normalize_athlete_name(&longest).unwrap(), longest);
        let too_long = "a".repeat(ATHLETE_NAME_MAX_CHARS + 1);
        assert!(matches!(
            normalize_athlete_name(&too_long),
            Err(DomainError::AthleteNameTooLong { length, max })
                if length == ATHLETE_NAME_MAX_CHARS + 1 && max == ATHLETE_NAME_MAX_CHARS
        ));
        // The limit is characters, not bytes: 40 × 2 bytes is fine.
        let umlauts = "ü".repeat(ATHLETE_NAME_MAX_CHARS);
        assert_eq!(normalize_athlete_name(&umlauts).unwrap(), umlauts);
    }

    #[test]
    fn a_control_character_inside_the_name_is_refused() {
        for raw in ["Ada\nLovelace", "Ada\tLovelace", "Ada\u{0}"] {
            assert!(matches!(
                normalize_athlete_name(raw),
                Err(DomainError::AthleteNameControlChar)
            ));
        }
    }
}
