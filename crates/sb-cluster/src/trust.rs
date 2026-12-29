//! Pairing-code derivation, the 120 s / 30 s roll session, certificate
//! fingerprints, hex/base64 helpers and the SPAKE2 key confirmation
//! (CLU-02, plan §5.3.5).
//!
//! Nothing here is a hand-written cryptographic construction: the code KDF is
//! HKDF-SHA256 (`hkdf` + `sha2`), the fingerprint is SHA-256, the randomness is
//! the OS CSPRNG (`getrandom`). Only the PEM/base64 text encoding is local.

use hkdf::Hkdf;
use sb_ports::{
    PAIRING_CODE_VALID_MS, PAIRING_MAX_ATTEMPTS, PAIRING_ROLL_MS, PAIRING_VALID_ROLLS, PortError,
};
use sha2::{Digest, Sha256};

/// Lowercase hex of `bytes`.
pub fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Decode lowercase or uppercase hex; `None` for an odd length or a non-hex
/// character.
pub fn hex_decode(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    let mut index = 0;
    while index + 1 < bytes.len() {
        let high = (bytes[index] as char).to_digit(16)?;
        let low = (bytes[index + 1] as char).to_digit(16)?;
        out.push(((high << 4) | low) as u8);
        index += 2;
    }
    Some(out)
}

/// SHA-256 of `bytes` as lowercase hex — the certificate pin is
/// `sha256_hex(cert_der)`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex_encode(&hasher.finalize())
}

/// `len` bytes from the OS CSPRNG.
pub fn random_bytes(len: usize) -> Result<Vec<u8>, PortError> {
    let mut buffer = vec![0u8; len];
    getrandom::getrandom(&mut buffer)
        .map_err(|error| PortError::Cluster(format!("os random: {error}")))?;
    Ok(buffer)
}

/// Derive the six-digit code of roll `roll_index` from the session's 16-byte
/// secret (plan §5.3.5): `HKDF-SHA256(secret, "sb-cluster-code" || roll_index)
/// mod 10^6`, six digits with leading zeros.
pub fn derive_code(secret: &[u8; 16], roll_index: u32) -> String {
    let hkdf = Hkdf::<Sha256>::new(Some(b"sb-cluster"), secret);
    let mut info = Vec::with_capacity(16 + 4);
    info.extend_from_slice(b"sb-cluster-code");
    info.extend_from_slice(&roll_index.to_be_bytes());
    let mut okm = [0u8; 8];
    hkdf.expand(&info, &mut okm)
        .expect("8 bytes is a valid HKDF-SHA256 output length");
    let value = u64::from_be_bytes(okm) % 1_000_000;
    format!("{value:06}")
}

/// A running pairing session: the 16-byte secret, the instant the session
/// started (`start_pairing`) and the wrong-attempt counter (CLU-02).
///
/// The window is 120 s from `issued_at_ms`; the shown code rolls every 30 s
/// and the currently shown code plus the three previous roll codes are the
/// valid codes (at most four). The tenth wrong code invalidates the session.
#[derive(Debug, Clone)]
pub struct PairingSession {
    secret: [u8; 16],
    issued_at_ms: i64,
    attempts: u8,
}

impl PairingSession {
    /// Start a session at `issued_at_ms` with a fresh 16-byte CSPRNG secret.
    pub fn start(issued_at_ms: i64) -> Result<Self, PortError> {
        let bytes = random_bytes(16)?;
        let mut secret = [0u8; 16];
        secret.copy_from_slice(&bytes);
        Ok(Self {
            secret,
            issued_at_ms,
            attempts: 0,
        })
    }

    /// The instant the session started.
    pub fn issued_at_ms(&self) -> i64 {
        self.issued_at_ms
    }

    /// Milliseconds since the session started (can be negative for a clock
    /// that moved back).
    pub fn elapsed_ms(&self, now_ms: i64) -> i64 {
        now_ms - self.issued_at_ms
    }

    /// Whether the 120 s window has closed at `now_ms`.
    pub fn is_expired(&self, now_ms: i64) -> bool {
        self.elapsed_ms(now_ms) >= PAIRING_CODE_VALID_MS
    }

    /// The current roll index: `floor(elapsed / 30 s)`, never negative.
    pub fn current_roll(&self, now_ms: i64) -> u32 {
        let elapsed = self.elapsed_ms(now_ms).max(0) as u64;
        (elapsed / PAIRING_ROLL_MS as u64) as u32
    }

    /// The six digits shown at `now_ms`.
    pub fn shown_code(&self, now_ms: i64) -> String {
        derive_code(&self.secret, self.current_roll(now_ms))
    }

    /// The valid codes at `now_ms`: the currently shown roll and up to three
    /// previous rolls, newest first; empty once the session is expired.
    pub fn valid_codes(&self, now_ms: i64) -> Vec<String> {
        if self.is_expired(now_ms) {
            return Vec::new();
        }
        let current = self.current_roll(now_ms);
        let first = current.saturating_sub(PAIRING_VALID_ROLLS - 1);
        (first..=current)
            .rev()
            .map(|roll| derive_code(&self.secret, roll))
            .collect()
    }

    /// Wrong attempts still allowed.
    pub fn attempts_left(&self) -> u8 {
        PAIRING_MAX_ATTEMPTS.saturating_sub(self.attempts)
    }

    /// Count one wrong attempt and answer the remaining budget; `0` means the
    /// session is invalidated.
    pub fn record_wrong_attempt(&mut self) -> u8 {
        self.attempts = self.attempts.saturating_add(1);
        self.attempts_left()
    }
}

/// The values the SPAKE2 key confirmation binds (plan §5.3.3): both device
/// ids, both certificate fingerprints (SHA-256 hex of the DER) and both
/// versions, plus the role (`host` = A, `joiner` = B) so a reflected
/// confirmation never verifies.
pub struct Confirmation<'a> {
    pub host_id: &'a str,
    pub joiner_id: &'a str,
    pub host_fingerprint: &'a str,
    pub joiner_fingerprint: &'a str,
    pub proto_version: u16,
    pub data_version: u32,
}

/// The key confirmation of `role` (`host` or `joiner`) over the SPAKE2 key
/// and the TLS transcript values (lowercase hex).
pub fn confirm_hash(key: &[u8], confirmation: &Confirmation<'_>, role: &str) -> String {
    let mut hasher = Sha256::new();
    let fields: [&[u8]; 9] = [
        b"sb-cluster-confirm",
        key,
        confirmation.host_id.as_bytes(),
        confirmation.joiner_id.as_bytes(),
        confirmation.host_fingerprint.as_bytes(),
        confirmation.joiner_fingerprint.as_bytes(),
        &confirmation.proto_version.to_be_bytes(),
        &confirmation.data_version.to_be_bytes(),
        role.as_bytes(),
    ];
    for field in fields {
        hasher.update((field.len() as u32).to_be_bytes());
        hasher.update(field);
    }
    hex_encode(&hasher.finalize())
}

/// Encode DER bytes as a PEM certificate block (no external base64 crate).
pub fn der_to_pem(der: &[u8]) -> String {
    let body = base64_encode(der);
    let mut out = String::from("-----BEGIN CERTIFICATE-----\n");
    for line in body.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(line).expect("base64 is ASCII"));
        out.push('\n');
    }
    out.push_str("-----END CERTIFICATE-----\n");
    out
}

/// Decode a single PEM certificate block back to DER.
pub fn pem_to_der(pem: &str) -> Result<Vec<u8>, PortError> {
    let mut body = String::new();
    let mut inside = false;
    for line in pem.lines() {
        let line = line.trim();
        if line.starts_with("-----BEGIN") {
            inside = true;
            continue;
        }
        if line.starts_with("-----END") {
            break;
        }
        if inside {
            body.push_str(line);
        }
    }
    if body.is_empty() {
        return Err(PortError::Cluster(
            "certificate PEM has no body".to_string(),
        ));
    }
    base64_decode(&body)
        .ok_or_else(|| PortError::Cluster("certificate PEM is not valid base64".to_string()))
}

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(BASE64_ALPHABET[((triple >> 18) & 0x3f) as usize] as char);
        out.push(BASE64_ALPHABET[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(BASE64_ALPHABET[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(BASE64_ALPHABET[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut offset = 0;
    while offset < bytes.len() {
        let chunk = &bytes[offset..offset + 4];
        offset += 4;
        let mut values = [0u32; 4];
        let mut padding = 0;
        for (index, byte) in chunk.iter().enumerate() {
            if *byte == b'=' {
                padding += 1;
                values[index] = 0;
                continue;
            }
            if padding > 0 {
                return None;
            }
            let value = match *byte {
                b'A'..=b'Z' => *byte - b'A',
                b'a'..=b'z' => *byte - b'a' + 26,
                b'0'..=b'9' => *byte - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            values[index] = u32::from(value);
        }
        let triple = (values[0] << 18) | (values[1] << 12) | (values[2] << 6) | values[3];
        out.push(((triple >> 16) & 0xff) as u8);
        if padding < 2 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if padding < 1 {
            out.push((triple & 0xff) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::{PAIRING_CODE_LEN, PAIRING_ROLL_MS};

    fn secret(seed: u8) -> [u8; 16] {
        [seed; 16]
    }

    #[test]
    fn the_code_derivation_is_deterministic_six_digits_and_rolls_per_index() {
        for roll in 0..8u32 {
            let code = derive_code(&secret(7), roll);
            assert_eq!(code.len(), PAIRING_CODE_LEN);
            assert!(code.bytes().all(|b| b.is_ascii_digit()), "{code}");
            assert_eq!(code, derive_code(&secret(7), roll));
        }
        let codes: Vec<String> = (0..8u32).map(|r| derive_code(&secret(7), r)).collect();
        let unique: std::collections::BTreeSet<&String> = codes.iter().collect();
        assert_eq!(unique.len(), codes.len(), "rolls differ: {codes:?}");
        assert_ne!(derive_code(&secret(7), 0), derive_code(&secret(8), 0));
    }

    #[test]
    fn the_session_shows_roll_zero_at_start_and_rolls_every_30_seconds() {
        let session = PairingSession::start(1_000_000).unwrap();
        assert_eq!(session.shown_code(1_000_000), derive_code_of(&session, 0));
        assert_eq!(
            session.shown_code(1_000_000 + PAIRING_ROLL_MS - 1),
            derive_code_of(&session, 0)
        );
        assert_eq!(
            session.shown_code(1_000_000 + PAIRING_ROLL_MS),
            derive_code_of(&session, 1)
        );
        assert_eq!(session.current_roll(1_000_000 + 2 * PAIRING_ROLL_MS), 2);
    }

    fn derive_code_of(session: &PairingSession, roll: u32) -> String {
        derive_code(&session.secret, roll)
    }

    #[test]
    fn the_valid_codes_are_the_current_roll_and_the_three_previous_ones() {
        let session = PairingSession::start(0).unwrap();
        let codes = session.valid_codes(0);
        assert_eq!(codes.len(), 1);
        assert_eq!(codes[0], derive_code(&session.secret, 0));
        let codes = session.valid_codes(95_000);
        assert_eq!(codes.len(), 4);
        assert_eq!(
            codes,
            vec![
                derive_code(&session.secret, 3),
                derive_code(&session.secret, 2),
                derive_code(&session.secret, 1),
                derive_code(&session.secret, 0),
            ]
        );
    }

    #[test]
    fn the_session_expires_after_120_seconds() {
        let session = PairingSession::start(0).unwrap();
        assert!(!session.is_expired(PAIRING_CODE_VALID_MS - 1));
        assert!(session.is_expired(PAIRING_CODE_VALID_MS));
        assert!(session.valid_codes(PAIRING_CODE_VALID_MS).is_empty());
    }

    #[test]
    fn ten_wrong_attempts_invalidate_the_session() {
        let mut session = PairingSession::start(0).unwrap();
        assert_eq!(session.attempts_left(), PAIRING_MAX_ATTEMPTS);
        assert_eq!(
            PAIRING_MAX_ATTEMPTS, 10,
            "CLU-02: ten wrong attempts per code"
        );
        for expected in (0..PAIRING_MAX_ATTEMPTS).rev() {
            assert_eq!(session.record_wrong_attempt(), expected);
        }
        assert_eq!(session.attempts_left(), 0);
    }

    #[test]
    fn the_confirmation_binds_both_roles_and_both_fingerprints() {
        let confirmation = Confirmation {
            host_id: "aa",
            joiner_id: "bb",
            host_fingerprint: "11",
            joiner_fingerprint: "22",
            proto_version: 1,
            data_version: 35,
        };
        let host = confirm_hash(b"key", &confirmation, "host");
        let joiner = confirm_hash(b"key", &confirmation, "joiner");
        assert_ne!(host, joiner);
        assert_eq!(host.len(), 64);
        let other = Confirmation {
            data_version: 34,
            ..confirmation
        };
        assert_ne!(host, confirm_hash(b"key", &other, "host"));
    }

    #[test]
    fn hex_and_base64_round_trip() {
        let bytes: Vec<u8> = (0..=255u8).collect();
        assert_eq!(hex_decode(&hex_encode(&bytes)).unwrap(), bytes);
        assert!(hex_decode("abc").is_none());
        assert!(hex_decode("zz").is_none());
        let pem = der_to_pem(&bytes);
        assert!(pem.starts_with("-----BEGIN CERTIFICATE-----\n"));
        assert_eq!(pem_to_der(&pem).unwrap(), bytes);
        assert!(pem_to_der("not a pem").is_err());
        // A body whose length is not a multiple of four is not base64.
        assert!(
            pem_to_der("-----BEGIN CERTIFICATE-----\nAAAAA\n-----END CERTIFICATE-----\n").is_err()
        );
        // An invalid character and data after padding are both refused.
        assert!(
            pem_to_der("-----BEGIN CERTIFICATE-----\n!!!!\n-----END CERTIFICATE-----\n").is_err()
        );
        assert!(
            pem_to_der("-----BEGIN CERTIFICATE-----\nQ=AB\n-----END CERTIFICATE-----\n").is_err()
        );
    }

    #[test]
    fn sha256_of_known_input_matches_the_standard_vectors() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
