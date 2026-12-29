//! The cluster wire protocol (plan §5.3, replication plan §4.4, wire protocol
//! version 2).
//!
//! One frame is a two-byte big-endian length followed by a JSON object with a
//! `frame` discriminator. JSON over the mutually authenticated TLS stream;
//! every frame is at most [`CLUSTER_MAX_FRAME_BYTES`] (4 KiB); a longer, empty
//! or unparseable frame closes the connection before anything is written to
//! the store (PLT-08, PLT-13).
//!
//! Protocol 2 adds the five replication frames — `RepHello`, `RepRecord`,
//! `RepChunk`, `RepAck`, `RepDigest` — which travel **only** on a channel on
//! which `Accepted` has flowed (never before trust). The trust handshake
//! (`Hello` / `Accepted` / `Refuse`), the SPAKE2 pairing exchange (`PairOffer` /
//! `PairMsg` / `PairConfirm` / `WrongCode`) and the keepalive (`Ping`) are
//! unchanged. A record larger than one frame travels as `RepChunk` pieces of at
//! most [`REP_CHUNK_RAW_BYTES`](sb_ports::REP_CHUNK_RAW_BYTES) raw bytes (hex).

use std::io::{Read, Write};

use sb_ports::CLUSTER_MAX_FRAME_BYTES;
use serde::{Deserialize, Serialize};

/// Why a dialer connects (`Hello.intent`, plan §5.3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HelloIntent {
    /// A paired device reconnects with its pinned certificate.
    Rejoin,
    /// A joiner presents the six-digit code in the SPAKE2 exchange.
    Pair,
    /// The accepting side's own advert intent (never sent by a joiner).
    Listen,
}

impl HelloIntent {
    /// The wire word.
    pub fn word(self) -> &'static str {
        match self {
            HelloIntent::Rejoin => "rejoin",
            HelloIntent::Pair => "pair",
            HelloIntent::Listen => "listen",
        }
    }

    /// Parse a wire word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "rejoin" => Some(HelloIntent::Rejoin),
            "pair" => Some(HelloIntent::Pair),
            "listen" => Some(HelloIntent::Listen),
            _ => None,
        }
    }
}

/// One SPAKE2 response of the joiner: its message `msg` and its key
/// confirmation `confirm` (both lowercase hex).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairResponse {
    pub msg: String,
    pub confirm: String,
}

/// The hybrid logical clock stamp on the wire (replication plan §4.4: `hlc
/// {phys_ms, logical, device_id}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepHlc {
    pub phys_ms: u64,
    pub logical: u32,
    pub device_id: String,
}

/// Every frame of wire protocol 3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "frame", rename_all = "snake_case")]
pub enum Frame {
    /// The first frame of every connection: versions, identity, name,
    /// platform, the sender's listener port and the intent.
    Hello {
        proto: u16,
        data: u32,
        device_id: String,
        name: String,
        platform: String,
        port: u16,
        intent: HelloIntent,
    },
    /// The accepting side accepts a rejoin.
    Accepted,
    /// The accepting side refuses with one of the five contract words.
    Refuse { reason: String },
    /// The accepting side's SPAKE2 A-messages, one per valid roll code
    /// (hex-encoded, newest roll first).
    PairOffer { msgs: Vec<String> },
    /// The joiner's SPAKE2 B-messages with their key confirmations, one per
    /// offered message in the same order.
    PairMsg { responses: Vec<PairResponse> },
    /// The accepting side's key confirmation after the code matched.
    PairConfirm { confirm: String },
    /// The joiner verified the confirmation and wrote its own trust row
    /// (CLU-02, issue 544): the accepting side keeps its row only after this
    /// ack and answers `Accepted`, on which the joiner keeps its own.
    PairAck,
    /// The code did not match; `attempts_left` is the remaining budget of the
    /// accepting side's session.
    WrongCode { attempts_left: u8 },
    /// The keepalive of an open trust channel (every second).
    Ping,
    /// The first replication frame on an accepted channel: the replication
    /// sub-version `rep` and the highest `local_seq` of the receiver-perspective
    /// peer this sender has applied.
    RepHello { rep: u16, applied_seq: u64 },
    /// The header of one log entry. `byte_len` is 0 for a `delete` (the
    /// tombstone is the record); an `upsert` is followed by `RepChunk`s.
    RepRecord {
        seq: u64,
        kind: String,
        entity_id: String,
        hlc: RepHlc,
        op: String,
        byte_len: u32,
    },
    /// One payload piece; `seq` is the transfer id of the `RepRecord` it
    /// belongs to.
    RepChunk {
        seq: u64,
        index: u32,
        total: u32,
        hex: String,
    },
    /// "Every entry up to `applied_seq` is committed" — sent only after the
    /// store commit, never before.
    RepAck { applied_seq: u64 },
    /// The closing digest of one entity kind: count and newest HLC (meta rows
    /// and tombstones).
    RepDigest {
        kind: String,
        count: u64,
        newest_hlc: Option<RepHlc>,
    },
}

impl Frame {
    /// A short name for the frame log of tests and diagnostics (never carries
    /// a payload).
    pub fn kind(&self) -> &'static str {
        match self {
            Frame::Hello { .. } => "Hello",
            Frame::Accepted => "Accepted",
            Frame::Refuse { .. } => "Refuse",
            Frame::PairOffer { .. } => "PairOffer",
            Frame::PairMsg { .. } => "PairMsg",
            Frame::PairConfirm { .. } => "PairConfirm",
            Frame::PairAck => "PairAck",
            Frame::WrongCode { .. } => "WrongCode",
            Frame::Ping => "Ping",
            Frame::RepHello { .. } => "RepHello",
            Frame::RepRecord { .. } => "RepRecord",
            Frame::RepChunk { .. } => "RepChunk",
            Frame::RepAck { .. } => "RepAck",
            Frame::RepDigest { .. } => "RepDigest",
        }
    }
}

/// Why a frame could not be encoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    /// The JSON payload is larger than the 4 KiB frame limit.
    TooLarge(usize),
    /// The frame could not be serialised.
    Encode,
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProtocolError::TooLarge(size) => {
                write!(f, "frame of {size} bytes exceeds {CLUSTER_MAX_FRAME_BYTES}")
            }
            ProtocolError::Encode => f.write_str("frame could not be encoded"),
        }
    }
}

/// Why a frame could not be read.
#[derive(Debug)]
pub enum ReadFrameError {
    /// The peer sent a frame longer than the 4 KiB limit (connection closed).
    TooLarge(usize),
    /// The frame body was not a known JSON frame.
    Invalid,
    /// The socket failed or timed out.
    Io(std::io::Error),
}

impl ReadFrameError {
    /// Whether the socket read timed out (`WouldBlock` or `TimedOut`).
    pub fn is_timeout(&self) -> bool {
        match self {
            ReadFrameError::Io(error) => {
                error.kind() == std::io::ErrorKind::WouldBlock
                    || error.kind() == std::io::ErrorKind::TimedOut
            }
            _ => false,
        }
    }
}

impl std::fmt::Display for ReadFrameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadFrameError::TooLarge(size) => {
                write!(f, "frame of {size} bytes exceeds {CLUSTER_MAX_FRAME_BYTES}")
            }
            ReadFrameError::Invalid => f.write_str("unparseable frame"),
            ReadFrameError::Io(error) => write!(f, "socket error: {error}"),
        }
    }
}

/// Encode one frame as length prefix + JSON; refuses a payload above 4 KiB.
pub fn encode_frame(frame: &Frame) -> Result<Vec<u8>, ProtocolError> {
    let payload = serde_json::to_vec(frame).map_err(|_| ProtocolError::Encode)?;
    encode_payload(&payload)
}

/// Encode a raw payload with the two-byte length prefix, refusing > 4 KiB.
pub fn encode_payload(payload: &[u8]) -> Result<Vec<u8>, ProtocolError> {
    if payload.len() > CLUSTER_MAX_FRAME_BYTES {
        return Err(ProtocolError::TooLarge(payload.len()));
    }
    let mut out = Vec::with_capacity(2 + payload.len());
    out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

/// Decode a frame payload (without the length prefix); refuses > 4 KiB or
/// unparseable JSON.
pub fn decode_frame(payload: &[u8]) -> Result<Frame, ReadFrameError> {
    if payload.len() > CLUSTER_MAX_FRAME_BYTES {
        return Err(ReadFrameError::TooLarge(payload.len()));
    }
    if payload.is_empty() {
        return Err(ReadFrameError::Invalid);
    }
    serde_json::from_slice(payload).map_err(|_| ReadFrameError::Invalid)
}

/// Write one length-prefixed frame and flush.
pub fn write_frame<W: Write>(writer: &mut W, frame: &Frame) -> Result<(), ReadFrameError> {
    let bytes = encode_frame(frame).map_err(|error| match error {
        ProtocolError::TooLarge(size) => ReadFrameError::TooLarge(size),
        ProtocolError::Encode => ReadFrameError::Invalid,
    })?;
    writer
        .write_all(&bytes)
        .and_then(|()| writer.flush())
        .map_err(ReadFrameError::Io)
}

/// Read one length-prefixed frame. A length above 4 KiB is refused before the
/// body is read.
pub fn read_frame<R: Read>(reader: &mut R) -> Result<Frame, ReadFrameError> {
    let mut length = [0u8; 2];
    read_exact(reader, &mut length)?;
    let length = usize::from(u16::from_be_bytes(length));
    if length > CLUSTER_MAX_FRAME_BYTES {
        return Err(ReadFrameError::TooLarge(length));
    }
    let mut payload = vec![0u8; length];
    read_exact(reader, &mut payload)?;
    decode_frame(&payload)
}

fn read_exact<R: Read>(reader: &mut R, buffer: &mut [u8]) -> Result<(), ReadFrameError> {
    let mut filled = 0;
    while filled < buffer.len() {
        match reader.read(&mut buffer[filled..]) {
            Ok(0) => {
                return Err(ReadFrameError::Io(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "peer closed the connection",
                )));
            }
            Ok(read) => filled += read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(ReadFrameError::Io(error)),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello(name: &str) -> Frame {
        Frame::Hello {
            proto: 2,
            data: 36,
            device_id: "9c1f".to_string(),
            name: name.to_string(),
            platform: "laptop".to_string(),
            port: 47820,
            intent: HelloIntent::Pair,
        }
    }

    fn round_trip(frame: Frame) {
        let mut bytes = Vec::new();
        write_frame(&mut bytes, &frame).unwrap();
        let decoded = read_frame(&mut bytes.as_slice()).unwrap();
        assert_eq!(decoded, frame);
    }

    #[test]
    fn every_frame_round_trips_through_the_length_prefixed_json() {
        round_trip(hello("LP-XPS 15"));
        round_trip(Frame::Accepted);
        round_trip(Frame::PairAck);
        round_trip(Frame::Refuse {
            reason: "data version".to_string(),
        });
        round_trip(Frame::PairOffer {
            msgs: vec!["41".to_string(), "42".to_string()],
        });
        round_trip(Frame::PairMsg {
            responses: vec![PairResponse {
                msg: "aa".to_string(),
                confirm: "bb".to_string(),
            }],
        });
        round_trip(Frame::PairConfirm {
            confirm: "cc".to_string(),
        });
        round_trip(Frame::WrongCode { attempts_left: 3 });
        round_trip(Frame::Ping);
    }

    #[test]
    fn every_replication_frame_round_trips_and_carries_its_wire_word() {
        let hlc = RepHlc {
            phys_ms: 1_798_342_697_318,
            logical: 2,
            device_id: "8f3c".to_string(),
        };
        let frames = [
            Frame::RepHello {
                rep: 1,
                applied_seq: 42,
            },
            Frame::RepRecord {
                seq: 7,
                kind: "ride".to_string(),
                entity_id: "r-1".to_string(),
                hlc: hlc.clone(),
                op: "upsert".to_string(),
                byte_len: 1900,
            },
            Frame::RepChunk {
                seq: 7,
                index: 0,
                total: 1,
                hex: "aabb".to_string(),
            },
            Frame::RepAck { applied_seq: 7 },
            Frame::RepDigest {
                kind: "setting".to_string(),
                count: 10,
                newest_hlc: Some(hlc.clone()),
            },
            Frame::RepDigest {
                kind: "template".to_string(),
                count: 0,
                newest_hlc: None,
            },
        ];
        for frame in frames {
            round_trip(frame);
        }
        let json = serde_json::to_value(Frame::RepHello {
            rep: 1,
            applied_seq: 42,
        })
        .unwrap();
        assert_eq!(json["frame"], "rep_hello");
        assert_eq!(json["applied_seq"], 42);
        let json = serde_json::to_value(Frame::RepDigest {
            kind: "ride".to_string(),
            count: 1,
            newest_hlc: Some(hlc),
        })
        .unwrap();
        assert_eq!(json["frame"], "rep_digest");
        assert_eq!(json["newest_hlc"]["phys_ms"], 1_798_342_697_318u64);
        assert_eq!(Frame::RepAck { applied_seq: 1 }.kind(), "RepAck");
    }

    #[test]
    fn a_full_chunk_of_1900_raw_bytes_stays_under_the_4_kib_frame_limit() {
        let raw = vec![0xab_u8; sb_ports::REP_CHUNK_RAW_BYTES];
        let hex: String = raw.iter().map(|byte| format!("{byte:02x}")).collect();
        assert_eq!(hex.len(), 3800);
        let frame = Frame::RepChunk {
            seq: u64::MAX,
            index: 999,
            total: 1000,
            hex,
        };
        let encoded = encode_frame(&frame).expect("the largest chunk fits the 4 KiB frame");
        assert!(encoded.len() <= CLUSTER_MAX_FRAME_BYTES + 2);
        let decoded = decode_frame(&encoded[2..]).unwrap();
        assert_eq!(decoded, frame);
    }

    #[test]
    fn a_frame_above_4_kib_is_refused_before_it_is_written() {
        let oversized = hello(&"x".repeat(CLUSTER_MAX_FRAME_BYTES));
        let error = encode_frame(&oversized).unwrap_err();
        match error {
            ProtocolError::TooLarge(size) => assert!(size > CLUSTER_MAX_FRAME_BYTES),
            other => panic!("expected TooLarge, got {other:?}"),
        }
    }

    #[test]
    fn a_length_prefix_above_4_kib_is_refused_before_the_body_is_read() {
        let mut wire = Vec::new();
        wire.extend_from_slice(&((CLUSTER_MAX_FRAME_BYTES + 1) as u16).to_be_bytes());
        let error = read_frame(&mut wire.as_slice()).unwrap_err();
        assert!(
            matches!(error, ReadFrameError::TooLarge(size) if size == CLUSTER_MAX_FRAME_BYTES + 1)
        );
    }

    #[test]
    fn an_empty_or_unknown_payload_does_not_parse() {
        assert!(matches!(decode_frame(b""), Err(ReadFrameError::Invalid)));
        assert!(matches!(
            decode_frame(b"{\"frame\":\"nope\"}"),
            Err(ReadFrameError::Invalid)
        ));
        let mut wire = Vec::new();
        wire.extend_from_slice(&3u16.to_be_bytes());
        wire.extend_from_slice(b"{{{");
        assert!(matches!(
            read_frame(&mut wire.as_slice()),
            Err(ReadFrameError::Invalid)
        ));
    }

    #[test]
    fn the_hello_intent_words_are_the_contract_words() {
        assert_eq!(HelloIntent::Rejoin.word(), "rejoin");
        assert_eq!(HelloIntent::Pair.word(), "pair");
        assert_eq!(HelloIntent::Listen.word(), "listen");
        assert_eq!(HelloIntent::parse("rejoin"), Some(HelloIntent::Rejoin));
        assert_eq!(HelloIntent::parse("pair"), Some(HelloIntent::Pair));
        assert_eq!(HelloIntent::parse("listen"), Some(HelloIntent::Listen));
        assert_eq!(HelloIntent::parse("other"), None);
    }

    #[test]
    fn the_error_displays_name_the_limit_the_frame_and_the_socket_reason() {
        assert_eq!(
            ProtocolError::TooLarge(5000).to_string(),
            format!("frame of 5000 bytes exceeds {CLUSTER_MAX_FRAME_BYTES}")
        );
        assert_eq!(
            ProtocolError::Encode.to_string(),
            "frame could not be encoded"
        );
        assert_eq!(
            ReadFrameError::TooLarge(5000).to_string(),
            format!("frame of 5000 bytes exceeds {CLUSTER_MAX_FRAME_BYTES}")
        );
        assert_eq!(ReadFrameError::Invalid.to_string(), "unparseable frame");
        let timed_out = ReadFrameError::Io(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "timed out",
        ));
        assert!(timed_out.to_string().contains("socket error"));
        assert!(timed_out.is_timeout());
        let would_block = ReadFrameError::Io(std::io::Error::new(
            std::io::ErrorKind::WouldBlock,
            "would block",
        ));
        assert!(would_block.is_timeout());
        let other = ReadFrameError::Io(std::io::Error::other("nope"));
        assert!(!other.is_timeout());
        assert!(!ReadFrameError::Invalid.is_timeout());
    }

    #[test]
    fn a_truncated_frame_and_an_oversized_body_or_write_are_refused() {
        // A peer that closes before the two-byte length prefix.
        let empty: &[u8] = &[];
        let error = read_frame(&mut &empty[..]).unwrap_err();
        assert!(matches!(error, ReadFrameError::Io(_)));
        assert!(error.to_string().contains("peer closed the connection"));
        // A body above the limit passed straight to `decode_frame`.
        let huge = vec![0u8; CLUSTER_MAX_FRAME_BYTES + 1];
        assert!(matches!(
            decode_frame(&huge),
            Err(ReadFrameError::TooLarge(size)) if size == CLUSTER_MAX_FRAME_BYTES + 1
        ));
        // Writing an oversized frame fails before a single byte is written.
        let frame = Frame::PairOffer {
            msgs: vec!["0".repeat(CLUSTER_MAX_FRAME_BYTES)],
        };
        let mut out = Vec::new();
        let error = write_frame(&mut out, &frame).unwrap_err();
        assert!(matches!(error, ReadFrameError::TooLarge(_)));
        assert!(out.is_empty());
    }
}
