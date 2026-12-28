//! The adapter's connection limit (DEV-14, device report F4).
//!
//! How many Bluetooth links can be up at once is a property of the
//! controller and its operating system, never a cap of this app: the
//! Bluetooth Core Specification defines the controller error *Connection
//! Limit Exceeded* (0x09, Part F §2.9) for "an attempt to create another
//! connection ... because the Controller is already at its limit of the
//! number of connections it can support", and states that the number is
//! implementation dependent. The app therefore never says "another program"
//! when the adapter refuses a further link: it names the adapter as the
//! limit, the links observed at that moment and — only when the stack names
//! one — the maximum the stack reports ([`ConnectionLimit::max_named_in`]).
//!
//! The rule lives here, once (CORE RULE, core once): the app records the
//! limit on the device line, the error DTO carries the reason word
//! [`crate::DeviceFailure::OutOfSlots`] and the UI prints the sentence the
//! core produced.

/// The adapter's link limit as the athlete reads it (DEV-14, F4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnectionLimit {
    observed: u32,
    max: Option<u32>,
}

impl ConnectionLimit {
    /// The limit refusal of one connect: `observed` links were up when the
    /// adapter refused another, `max` the maximum the stack reported (if
    /// any).
    pub const fn new(observed: u32, max: Option<u32>) -> Self {
        Self { observed, max }
    }

    /// How many links the app observed when the adapter refused another.
    pub const fn observed(&self) -> u32 {
        self.observed
    }

    /// The maximum the stack reported, when it reported one.
    pub const fn max(&self) -> Option<u32> {
        self.max
    }

    /// The maximum a stack refusal names, e.g. `max 2`, `limit of 2`, `at
    /// most 3 connections`; `None` when the refusal names no number — the
    /// specification leaves the number implementation dependent, so a text
    /// like `Connection limit exceeded (0x09)` or `No free connection slot`
    /// says nothing to parse.
    pub fn max_named_in(refusal: &str) -> Option<u32> {
        let lower = refusal.to_ascii_lowercase();
        // Longest marker first, each with its trailing space so a word that
        // merely starts with one of them (`limit` in `limit reached`) does
        // not swallow the rest of the sentence.
        const MARKERS: [&str; 8] = [
            "maximum of ",
            "limit of ",
            "max of ",
            "maximum ",
            "limit ",
            "at most ",
            "up to ",
            "max ",
        ];
        for marker in MARKERS {
            let Some(index) = lower.find(marker) else {
                continue;
            };
            let rest = &lower[index + marker.len()..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if let Ok(max) = digits.parse::<u32>()
                && max > 0
            {
                return Some(max);
            }
        }
        None
    }

    /// The sentence the device line carries (DEV-14, F4): the links observed
    /// and the adapter as the limit — with the maximum when the stack named
    /// one, else "this Bluetooth adapter cannot hold another connection".
    /// Never blames another program (PLT-19).
    pub fn sentence(&self) -> String {
        match self.max {
            Some(max) => format!(
                "This Bluetooth adapter holds at most {max} {} and {} {} in use. \
                 Disconnect a device and try again.",
                if max == 1 {
                    "connection"
                } else {
                    "connections"
                },
                self.observed,
                if self.observed == 1 { "is" } else { "are" },
            ),
            None => format!(
                "{} {} connected and this Bluetooth adapter cannot hold another connection. \
                 Disconnect a device and try again.",
                self.observed,
                if self.observed == 1 {
                    "device is"
                } else {
                    "devices are"
                },
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DEV-14 (F4): a limit refusal names the adapter as the limit and the
    /// links observed at that moment — the operator's point that the hardware
    /// limit is told as a fact, never as "another program".
    #[test]
    fn dev14_a_limit_refusal_states_the_observed_count_and_the_adapter_as_the_limit() {
        let sentence = ConnectionLimit::new(2, None).sentence();
        assert!(sentence.contains("2 devices are connected"), "{sentence}");
        assert!(
            sentence.contains("this Bluetooth adapter cannot hold another connection"),
            "{sentence}"
        );
        assert!(
            sentence.ends_with("Disconnect a device and try again."),
            "{sentence}"
        );
        let one = ConnectionLimit::new(1, None).sentence();
        assert!(one.contains("1 device is connected"), "{one}");
    }

    /// DEV-14 (F4): when the stack reports a maximum, the sentence names it
    /// together with the observed count.
    #[test]
    fn dev14_a_limit_refusal_names_the_maximum_when_the_stack_reports_one() {
        let sentence = ConnectionLimit::new(2, Some(2)).sentence();
        assert!(sentence.contains("at most 2 connections"), "{sentence}");
        assert!(sentence.contains("2 are in use"), "{sentence}");
        assert!(
            sentence.ends_with("Disconnect a device and try again."),
            "{sentence}"
        );
        let one = ConnectionLimit::new(1, Some(1)).sentence();
        assert!(one.contains("at most 1 connection"), "{one}");
        assert!(one.contains("1 is in use"), "{one}");
    }

    /// DEV-14 (F4): the maximum is read only when the refusal names a number
    /// — the specification leaves the controller's number implementation
    /// dependent, so a refusal without one stays without one.
    #[test]
    fn dev14_the_maximum_is_read_only_when_the_refusal_names_a_number() {
        assert_eq!(
            ConnectionLimit::max_named_in("Connection limit exceeded (0x09)"),
            None
        );
        assert_eq!(
            ConnectionLimit::max_named_in("org.bluez.Error.Failed: No free connection slot"),
            None
        );
        assert_eq!(ConnectionLimit::max_named_in("Too many connections"), None);
        assert_eq!(ConnectionLimit::max_named_in(""), None);
        assert_eq!(
            ConnectionLimit::max_named_in("Connection limit exceeded (max 2)"),
            Some(2)
        );
        assert_eq!(
            ConnectionLimit::max_named_in("maximum of 4 connections"),
            Some(4)
        );
        assert_eq!(
            ConnectionLimit::max_named_in("at most 3 connections"),
            Some(3)
        );
        assert_eq!(
            ConnectionLimit::max_named_in("up to 5 connections"),
            Some(5)
        );
    }

    /// DEV-14 / PLT-19 (F4): the limit sentence never blames another program
    /// and never quotes a transport word — for both forms of the sentence.
    #[test]
    fn dev14_the_limit_sentence_blames_no_other_program() {
        for limit in [
            ConnectionLimit::new(2, None),
            ConnectionLimit::new(2, Some(2)),
        ] {
            let sentence = limit.sentence();
            let lower = sentence.to_ascii_lowercase();
            assert!(!lower.contains("another program"), "{sentence}");
            assert!(!lower.contains("busy"), "{sentence}");
            assert!(!lower.contains("d-bus"), "{sentence}");
            assert!(!lower.contains("bluez"), "{sentence}");
            assert!(!lower.contains("0x"), "{sentence}");
        }
    }
}
