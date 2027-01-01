//! The cluster wire protocol (plan §5.3, replication plan §4.4, session plan
//! §4.2, wire protocol version 4).
//!
//! One frame is a two-byte big-endian length followed by a JSON object with a
//! `frame` discriminator. JSON over the mutually authenticated TLS stream;
//! every frame is at most [`CLUSTER_MAX_FRAME_BYTES`] (4 KiB); a longer, empty
//! or unparseable frame closes the connection before anything is written to
//! the store (PLT-08, PLT-13).
//!
//! Protocol 2 adds the five replication frames — `RepHello`, `RepRecord`,
//! `RepChunk`, `RepAck`, `RepDigest` — which travel **only** on a channel on
//! which `Accepted` has flowed (never before trust). Protocol 4 adds the two
//! session frames of the Cluster-Session slice, allowed on that same accepted
//! channel only: `SessHello { sess, session_id }` opens the session
//! sub-version (`sess != SESSION_PROTO` is refused with `Refuse { reason:
//! "protocol version" }`, no new refusal word) and `SessMsg { kind, index,
//! total, hex }` carries one chunk of a serialized session message. A message
//! is reassembled from `index 0…total-1` and capped at
//! [`SESSION_MAX_MESSAGE_BYTES`]; each frame keeps the 4 KiB limit with
//! [`SESSION_CHUNK_RAW_BYTES`] raw bytes per chunk (3800 hex characters), the
//! same arithmetic as `RepChunk`. Session sub-version 2 adds the two
//! link-level reach probe frames `LinkProbe { id }` / `LinkProbeReply { id }`
//! (CLU-04, issue 698), answered by the peer's link loop so the round trip
//! measures the link and not the session lane; a peer of sub-version 1 is
//! refused with `protocol version` on its `SessHello` before it can meet an
//! unknown frame. The trust handshake (`Hello` / `Accepted` /
//! `Refuse`), the SPAKE2 pairing exchange (`PairOffer` / `PairMsg` /
//! `PairConfirm` / `WrongCode`) and the keepalive (`Ping`) are unchanged. A
//! record larger than one frame travels as `RepChunk` pieces of at most
//! [`REP_CHUNK_RAW_BYTES`](sb_ports::REP_CHUNK_RAW_BYTES) raw bytes (hex).

use std::collections::BTreeMap;
use std::io::{Read, Write};

use sb_domain::cluster_session::{
    SESSION_CHUNK_RAW_BYTES, SESSION_MAX_MESSAGE_BYTES, SESSION_PROTO,
};
use sb_ports::{CLUSTER_MAX_FRAME_BYTES, RefusalReason};
use serde::{Deserialize, Serialize};

use crate::trust::{hex_decode, hex_encode};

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

/// The kind of one session message (`SessMsg.kind`, session plan §4.2): one of
/// `raft`, `crdt`, `reading`, `command`, `ack`, `sync`. The kind is the wire
/// word; a payload of the same kind from the same peer is reassembled before
/// the next one of that kind starts (the sender writes the chunks of one
/// message back to back).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessKind {
    /// An openraft message (vote, append, snapshot) as JSON.
    Raft,
    /// A loro update of the replicated session document.
    Crdt,
    /// One published reading of the owner.
    Reading,
    /// A routed control command.
    Command,
    /// The acknowledgement of a one-shot action (CLU-10).
    Ack,
    /// A snapshot chunk for the joiner handshake (CS-09).
    Sync,
}

impl SessKind {
    /// Every kind, in the order of the contract table.
    pub const ALL: [SessKind; 6] = [
        SessKind::Raft,
        SessKind::Crdt,
        SessKind::Reading,
        SessKind::Command,
        SessKind::Ack,
        SessKind::Sync,
    ];

    /// The wire word.
    pub fn word(self) -> &'static str {
        match self {
            SessKind::Raft => "raft",
            SessKind::Crdt => "crdt",
            SessKind::Reading => "reading",
            SessKind::Command => "command",
            SessKind::Ack => "ack",
            SessKind::Sync => "sync",
        }
    }

    /// Parse a wire word; an unknown word is `None`.
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "raft" => Some(SessKind::Raft),
            "crdt" => Some(SessKind::Crdt),
            "reading" => Some(SessKind::Reading),
            "command" => Some(SessKind::Command),
            "ack" => Some(SessKind::Ack),
            "sync" => Some(SessKind::Sync),
            _ => None,
        }
    }
}

/// Every frame of wire protocol 4.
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
    /// `reason` is the tombstone's deletion reason (`athlete` or `retention`)
    /// on a `delete` and omitted on an `upsert`; a peer that does not send it
    /// is read as `athlete` and a peer that does not know the field ignores
    /// it (issue 784, additive — no sub-version bump).
    RepRecord {
        seq: u64,
        kind: String,
        entity_id: String,
        hlc: RepHlc,
        op: String,
        byte_len: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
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
    /// The first session frame on an accepted channel: the session sub-version
    /// `sess` (`SESSION_PROTO`) and the `session_id` of the sender (32 hex).
    /// `sess != SESSION_PROTO` is answered with `Refuse { reason: "protocol
    /// version" }` and the channel closes, nothing written (session plan §4.2).
    SessHello { sess: u16, session_id: String },
    /// One chunk of a serialized session message: `total` chunks numbered
    /// `index 0…total-1`, `hex` the hex-encoded raw bytes of the piece.
    SessMsg {
        kind: SessKind,
        index: u32,
        total: u32,
        hex: String,
    },
    /// One link-level echo probe of the reach measurement (CLU-04, issue
    /// 698): sent by the link loop of one end every 250 ms while the session
    /// is open, answered at once by the peer's link loop — never through the
    /// session lane or its outbox, so the round trip measures the link.
    LinkProbe { id: u64 },
    /// The answer to a [`Frame::LinkProbe`] of the same `id`.
    LinkProbeReply { id: u64 },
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
            Frame::SessHello { .. } => "SessHello",
            Frame::SessMsg { .. } => "SessMsg",
            Frame::LinkProbe { .. } => "LinkProbe",
            Frame::LinkProbeReply { .. } => "LinkProbeReply",
        }
    }
}

/// The session sub-version handshake rule (session plan §4.2): a peer whose
/// `SessHello.sess` is not [`SESSION_PROTO`] is refused with the contract word
/// `protocol version` — no new refusal word.
pub fn check_session_version(sess: u16) -> Result<(), RefusalReason> {
    if sess == SESSION_PROTO {
        Ok(())
    } else {
        Err(RefusalReason::ProtocolVersion)
    }
}

/// Split one serialized session message into `SessMsg` chunks of at most
/// [`SESSION_CHUNK_RAW_BYTES`] raw bytes (3800 hex characters) so every frame
/// stays within the 4 KiB limit. A message above [`SESSION_MAX_MESSAGE_BYTES`]
/// is refused before a frame is built.
pub fn session_chunks(kind: SessKind, payload: &[u8]) -> Result<Vec<Frame>, ProtocolError> {
    if payload.len() > SESSION_MAX_MESSAGE_BYTES {
        return Err(ProtocolError::SessionMessageTooLarge(payload.len()));
    }
    let pieces: Vec<&[u8]> = if payload.is_empty() {
        vec![&[][..]]
    } else {
        payload.chunks(SESSION_CHUNK_RAW_BYTES).collect()
    };
    let total = u32::try_from(pieces.len()).map_err(|_| ProtocolError::Encode)?;
    let mut frames = Vec::with_capacity(pieces.len());
    for (index, piece) in pieces.iter().enumerate() {
        let frame = Frame::SessMsg {
            kind,
            index: u32::try_from(index).map_err(|_| ProtocolError::Encode)?,
            total,
            hex: hex_encode(piece),
        };
        // A chunk that cannot fit its frame is a programming error of the
        // chunk size, caught here instead of on the wire.
        encode_frame(&frame)?;
        frames.push(frame);
    }
    Ok(frames)
}

/// Why a `SessMsg` chunk could not be reassembled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionMessageError {
    /// The reassembled message is larger than [`SESSION_MAX_MESSAGE_BYTES`].
    TooLarge(usize),
    /// The chunk was not well formed: `total == 0`, `index >= total` or a body
    /// that is not hex.
    Malformed,
}

impl std::fmt::Display for SessionMessageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SessionMessageError::TooLarge(size) => write!(
                f,
                "session message of {size} bytes exceeds {SESSION_MAX_MESSAGE_BYTES}"
            ),
            SessionMessageError::Malformed => f.write_str("malformed session chunk"),
        }
    }
}

/// The reassembly buffer of one peer: one message per [`SessKind`], complete
/// once every chunk `0…total-1` has arrived. The sender writes the chunks of
/// one message back to back and the trust link is FIFO, so chunks of two
/// messages of the same kind never interleave; a chunk whose `total` differs
/// from the open buffer starts a new message and drops the stale one, and the
/// link going down clears the buffer.
#[derive(Debug, Default)]
pub struct SessionAssembly {
    open: BTreeMap<SessKind, OpenSessionMessage>,
}

#[derive(Debug)]
struct OpenSessionMessage {
    total: u32,
    chunks: BTreeMap<u32, Vec<u8>>,
    bytes: usize,
}

impl SessionAssembly {
    /// An empty assembly buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Drop the incomplete message of one kind (the link went down).
    pub fn discard(&mut self, kind: SessKind) {
        self.open.remove(&kind);
    }

    /// Drop every incomplete message (the link went down).
    pub fn clear(&mut self) {
        self.open.clear();
    }

    /// Feed one `SessMsg` chunk. Answers the complete message bytes once every
    /// chunk of that kind arrived, `None` while chunks are missing.
    pub fn push(
        &mut self,
        kind: SessKind,
        index: u32,
        total: u32,
        hex: &str,
    ) -> Result<Option<Vec<u8>>, SessionMessageError> {
        if total == 0 || index >= total {
            return Err(SessionMessageError::Malformed);
        }
        let raw = hex_decode(hex).ok_or(SessionMessageError::Malformed)?;
        let mut complete = false;
        let mut too_large = None;
        {
            let open = self.open.entry(kind).or_insert_with(|| OpenSessionMessage {
                total,
                chunks: BTreeMap::new(),
                bytes: 0,
            });
            // A chunk of another message of the same kind (another `total`):
            // the stale buffer goes and a fresh one opens.
            if open.total != total {
                *open = OpenSessionMessage {
                    total,
                    chunks: BTreeMap::new(),
                    bytes: 0,
                };
            }
            if !open.chunks.contains_key(&index) {
                open.bytes += raw.len();
                if open.bytes > SESSION_MAX_MESSAGE_BYTES {
                    too_large = Some(open.bytes);
                } else {
                    open.chunks.insert(index, raw);
                    complete = open.chunks.len() as u32 == open.total;
                }
            }
        }
        if let Some(bytes) = too_large {
            self.open.remove(&kind);
            return Err(SessionMessageError::TooLarge(bytes));
        }
        if !complete {
            return Ok(None);
        }
        let done = self.open.remove(&kind).expect("the buffer is open");
        let mut message = Vec::with_capacity(done.bytes);
        for (expected, (stored_index, chunk)) in done.chunks.into_iter().enumerate() {
            if stored_index as usize != expected {
                return Err(SessionMessageError::Malformed);
            }
            message.extend_from_slice(&chunk);
        }
        Ok(Some(message))
    }
}

/// Why a frame could not be encoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    /// The JSON payload is larger than the 4 KiB frame limit.
    TooLarge(usize),
    /// The frame could not be serialised.
    Encode,
    /// A serialized session message is larger than `SESSION_MAX_MESSAGE_BYTES`.
    SessionMessageTooLarge(usize),
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProtocolError::TooLarge(size) => {
                write!(f, "frame of {size} bytes exceeds {CLUSTER_MAX_FRAME_BYTES}")
            }
            ProtocolError::Encode => f.write_str("frame could not be encoded"),
            ProtocolError::SessionMessageTooLarge(size) => write!(
                f,
                "session message of {size} bytes exceeds {SESSION_MAX_MESSAGE_BYTES}"
            ),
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
        ProtocolError::Encode | ProtocolError::SessionMessageTooLarge(_) => ReadFrameError::Invalid,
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

/// A resumable frame reader for a polled link (CS-07): the bytes received so
/// far stay buffered across a read timeout, so a pass that times out in the
/// middle of a frame neither loses the bytes nor desynchronises the stream.
/// One reader frames the bytes of one connection in arrival order.
#[derive(Debug, Default)]
pub struct FrameReader {
    buffer: Vec<u8>,
}

impl FrameReader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Buffer `bytes` and answer the next complete frame, if one is buffered.
    /// A length prefix above the 4 KiB limit is refused at once.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Option<Frame>, ReadFrameError> {
        self.buffer.extend_from_slice(bytes);
        self.next_frame()
    }

    /// The next complete frame of the buffer, `None` while the buffer holds
    /// only part of one.
    pub fn next_frame(&mut self) -> Result<Option<Frame>, ReadFrameError> {
        if self.buffer.len() < 2 {
            return Ok(None);
        }
        let length = usize::from(u16::from_be_bytes([self.buffer[0], self.buffer[1]]));
        if length > CLUSTER_MAX_FRAME_BYTES {
            return Err(ReadFrameError::TooLarge(length));
        }
        if self.buffer.len() < 2 + length {
            return Ok(None);
        }
        let frame = decode_frame(&self.buffer[2..2 + length])?;
        self.buffer.drain(..2 + length);
        Ok(Some(frame))
    }

    /// How many bytes are buffered (a partial frame still waiting).
    pub fn buffered(&self) -> usize {
        self.buffer.len()
    }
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
                reason: None,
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
        // Issue 784: a delete carries its reason; an upsert omits the field,
        // and an older peer's frame without it decodes as `None`.
        let delete = Frame::RepRecord {
            seq: 8,
            kind: "ride".to_string(),
            entity_id: "r-1".to_string(),
            hlc: RepHlc {
                phys_ms: 1_798_342_697_320,
                logical: 0,
                device_id: "8f3c".to_string(),
            },
            op: "delete".to_string(),
            byte_len: 0,
            reason: Some("retention".to_string()),
        };
        let json = serde_json::to_value(&delete).unwrap();
        assert_eq!(json["reason"], "retention");
        round_trip(delete);
        let upsert = Frame::RepRecord {
            seq: 9,
            kind: "ride".to_string(),
            entity_id: "r-1".to_string(),
            hlc: RepHlc {
                phys_ms: 1_798_342_697_321,
                logical: 0,
                device_id: "8f3c".to_string(),
            },
            op: "upsert".to_string(),
            byte_len: 3,
            reason: None,
        };
        let json = serde_json::to_value(&upsert).unwrap();
        assert!(
            json.get("reason").is_none(),
            "an upsert omits the reason field"
        );
        round_trip(upsert);
        let legacy = serde_json::json!({
            "frame": "rep_record",
            "seq": 10,
            "kind": "ride",
            "entity_id": "r-1",
            "hlc": {"phys_ms": 1_798_342_697_322u64, "logical": 0, "device_id": "8f3c"},
            "op": "delete",
            "byte_len": 0
        });
        let decoded: Frame = serde_json::from_value(legacy).unwrap();
        assert!(matches!(decoded, Frame::RepRecord { reason: None, .. }));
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

    // --- session frames (protocol 4, session plan §4.2) --------------------

    #[test]
    fn every_session_frame_round_trips_and_carries_its_wire_word() {
        round_trip(Frame::SessHello {
            sess: SESSION_PROTO,
            session_id: "b41c0000000000000000000000000000".to_string(),
        });
        round_trip(Frame::SessMsg {
            kind: SessKind::Raft,
            index: 1,
            total: 3,
            hex: "aabbcc".to_string(),
        });
        let json = serde_json::to_value(Frame::SessMsg {
            kind: SessKind::Crdt,
            index: 0,
            total: 1,
            hex: String::new(),
        })
        .unwrap();
        assert_eq!(json["frame"], "sess_msg");
        assert_eq!(json["kind"], "crdt");
        assert_eq!(json["total"], 1);
        let hello = serde_json::to_value(Frame::SessHello {
            sess: 1,
            session_id: "s".to_string(),
        })
        .unwrap();
        assert_eq!(hello["frame"], "sess_hello");
        assert_eq!(hello["sess"], 1);
        assert_eq!(
            Frame::SessHello {
                sess: 1,
                session_id: String::new()
            }
            .kind(),
            "SessHello"
        );
        assert_eq!(
            Frame::SessMsg {
                kind: SessKind::Ack,
                index: 0,
                total: 1,
                hex: String::new()
            }
            .kind(),
            "SessMsg"
        );
        round_trip(Frame::LinkProbe { id: 7 });
        round_trip(Frame::LinkProbeReply { id: 7 });
        let probe = serde_json::to_value(Frame::LinkProbe { id: 42 }).unwrap();
        assert_eq!(probe["frame"], "link_probe");
        assert_eq!(probe["id"], 42);
        let reply = serde_json::to_value(Frame::LinkProbeReply { id: 42 }).unwrap();
        assert_eq!(reply["frame"], "link_probe_reply");
        assert_eq!(reply["id"], 42);
        assert_eq!(Frame::LinkProbe { id: 1 }.kind(), "LinkProbe");
        assert_eq!(Frame::LinkProbeReply { id: 1 }.kind(), "LinkProbeReply");
        for kind in SessKind::ALL {
            assert_eq!(SessKind::parse(kind.word()), Some(kind));
            assert_eq!(serde_json::to_value(kind).unwrap(), kind.word());
        }
        assert_eq!(SessKind::parse("other"), None);
    }

    #[test]
    fn every_session_chunk_stays_under_the_4_kib_frame_limit() {
        let payload: Vec<u8> = (0..(SESSION_CHUNK_RAW_BYTES * 2 + 7))
            .map(|index| (index % 251) as u8)
            .collect();
        let frames = session_chunks(SessKind::Raft, &payload).unwrap();
        assert_eq!(frames.len(), 3);
        for frame in &frames {
            let encoded = encode_frame(frame).expect("the chunk fits the 4 KiB frame");
            assert!(encoded.len() <= CLUSTER_MAX_FRAME_BYTES + 2);
            let Frame::SessMsg { hex, .. } = frame else {
                panic!("expected a SessMsg frame");
            };
            assert!(hex.len() <= SESSION_CHUNK_RAW_BYTES * 2);
        }
        let Frame::SessMsg { hex, .. } = &frames[0] else {
            panic!("expected a SessMsg frame");
        };
        assert_eq!(hex.len(), SESSION_CHUNK_RAW_BYTES * 2);
        // An empty message is one empty chunk; a message above the cap is
        // refused before a frame exists.
        assert_eq!(session_chunks(SessKind::Sync, &[]).unwrap().len(), 1);
        let error =
            session_chunks(SessKind::Sync, &vec![0u8; SESSION_MAX_MESSAGE_BYTES + 1]).unwrap_err();
        assert_eq!(
            error,
            ProtocolError::SessionMessageTooLarge(SESSION_MAX_MESSAGE_BYTES + 1)
        );
        assert!(error.to_string().contains("session message of"));
        assert_eq!(
            SessionMessageError::Malformed.to_string(),
            "malformed session chunk"
        );
    }

    #[test]
    fn a_session_message_round_trips_through_its_chunks_out_of_order() {
        let payload: Vec<u8> = (0..5_000).map(|index| (index % 251) as u8).collect();
        let frames = session_chunks(SessKind::Raft, &payload).unwrap();
        assert!(frames.len() >= 3);
        let mut assembly = SessionAssembly::new();
        // Deliver in reverse order: nothing completes until the last chunk.
        for frame in frames.iter().rev() {
            let Frame::SessMsg {
                kind,
                index,
                total,
                hex,
            } = frame
            else {
                panic!("expected a SessMsg frame");
            };
            let done = assembly.push(*kind, *index, *total, hex).unwrap();
            if *index == 0 {
                assert_eq!(done.as_deref(), Some(payload.as_slice()));
            } else {
                assert!(done.is_none());
            }
        }
        // A duplicate chunk of an open message is ignored; a restarted message
        // (a fresh index 0) drops the incomplete buffer.
        let first = match &frames[0] {
            Frame::SessMsg {
                kind,
                index,
                total,
                hex,
            } => (*kind, *index, *total, hex.clone()),
            _ => unreachable!(),
        };
        assert_eq!(
            assembly.push(first.0, first.1, first.2, &first.3).unwrap(),
            None
        );
        assert_eq!(
            assembly.push(first.0, first.1, first.2, &first.3).unwrap(),
            None
        );
        assembly.discard(SessKind::Raft);
        assembly.clear();
        // A single-chunk message completes at once.
        let chunks = session_chunks(SessKind::Ack, b"{\"applied\":true}").unwrap();
        let Frame::SessMsg {
            kind,
            index,
            total,
            hex,
        } = &chunks[0]
        else {
            panic!("expected a SessMsg frame");
        };
        assert_eq!(
            assembly
                .push(*kind, *index, *total, hex)
                .unwrap()
                .as_deref(),
            Some(&b"{\"applied\":true}"[..])
        );
    }

    #[test]
    fn a_malformed_or_oversized_session_chunk_is_refused() {
        let mut assembly = SessionAssembly::new();
        assert_eq!(
            assembly.push(SessKind::Raft, 0, 0, "").unwrap_err(),
            SessionMessageError::Malformed
        );
        assert_eq!(
            assembly.push(SessKind::Raft, 2, 2, "").unwrap_err(),
            SessionMessageError::Malformed
        );
        assert_eq!(
            assembly.push(SessKind::Raft, 0, 1, "zz").unwrap_err(),
            SessionMessageError::Malformed
        );
        // Chunks that add up to more than SESSION_MAX_MESSAGE_BYTES are refused
        // and the buffer is dropped.
        let full = hex_encode(&vec![0u8; SESSION_CHUNK_RAW_BYTES]);
        let chunks = SESSION_MAX_MESSAGE_BYTES / SESSION_CHUNK_RAW_BYTES + 1;
        let mut refused = None;
        for index in 0..chunks {
            if let Err(error) = assembly.push(
                SessKind::Sync,
                u32::try_from(index).unwrap(),
                u32::try_from(chunks + 1).unwrap(),
                &full,
            ) {
                refused = Some(error);
                break;
            }
        }
        assert_eq!(
            refused,
            Some(SessionMessageError::TooLarge(
                (SESSION_MAX_MESSAGE_BYTES / SESSION_CHUNK_RAW_BYTES + 1) * SESSION_CHUNK_RAW_BYTES
            ))
        );
        assert!(
            refusal_message().contains("exceeds"),
            "the refusal names the cap"
        );
    }

    fn refusal_message() -> String {
        SessionMessageError::TooLarge(SESSION_MAX_MESSAGE_BYTES + 1).to_string()
    }

    #[test]
    fn a_session_hello_of_another_sub_version_is_refused_with_protocol_version() {
        assert_eq!(check_session_version(SESSION_PROTO), Ok(()));
        let refused = check_session_version(SESSION_PROTO + 1).unwrap_err();
        assert_eq!(refused, RefusalReason::ProtocolVersion);
        assert_eq!(refused.word(), "protocol version");
        assert_eq!(
            check_session_version(SESSION_PROTO - 1).unwrap_err(),
            RefusalReason::ProtocolVersion
        );
    }

    #[test]
    fn cs07_the_frame_reader_resumes_a_frame_split_across_two_polled_reads() {
        let bytes = encode_frame(&Frame::Ping).expect("a ping encodes");
        let mut reader = FrameReader::new();
        // The first polled read delivers only the length prefix and a part of
        // the payload: nothing is lost when the read times out there.
        let (head, tail) = bytes.split_at(3);
        assert!(
            reader
                .push(head)
                .expect("a partial frame buffers")
                .is_none()
        );
        assert_eq!(reader.buffered(), 3);
        assert!(
            reader
                .next_frame()
                .expect("a partial frame is no error")
                .is_none()
        );
        assert_eq!(
            reader.push(tail).expect("the rest decodes"),
            Some(Frame::Ping)
        );
        assert_eq!(reader.buffered(), 0);
        // Two frames in one read come out one per call, in order.
        let mut two = encode_frame(&Frame::Ping).expect("a ping encodes");
        two.extend(encode_frame(&Frame::Accepted).expect("an accepted encodes"));
        assert_eq!(
            reader.push(&two).expect("two frames decode"),
            Some(Frame::Ping)
        );
        assert_eq!(
            reader.next_frame().expect("the second frame decodes"),
            Some(Frame::Accepted)
        );
        assert!(
            reader
                .next_frame()
                .expect("the buffer is drained")
                .is_none()
        );
        // A byte at a time still frames correctly.
        let mut reader = FrameReader::new();
        let mut seen = Vec::new();
        for byte in &bytes {
            if let Ok(Some(frame)) = reader.push(std::slice::from_ref(byte)) {
                seen.push(frame);
            }
        }
        assert_eq!(seen, vec![Frame::Ping]);
        assert_eq!(reader.buffered(), 0);
    }

    #[test]
    fn cs07_the_frame_reader_refuses_an_oversized_length_prefix_at_once() {
        let mut reader = FrameReader::new();
        let oversize = ((CLUSTER_MAX_FRAME_BYTES + 1) as u16).to_be_bytes();
        let refused = reader.push(&oversize);
        assert!(
            matches!(refused, Err(ReadFrameError::TooLarge(_))),
            "{refused:?}"
        );
        // A length prefix alone is not a frame yet.
        let mut reader = FrameReader::new();
        assert!(reader.push(&[0x00]).expect("one byte buffers").is_none());
        assert_eq!(reader.buffered(), 1);
        assert!(
            reader
                .push(&[0x02, b'{'])
                .expect("half the prefix buffers")
                .is_none()
        );
        // The complete payload "{ }" is no frame: an invalid frame ends the
        // link (the caller closes on `Err`).
        assert!(reader.push(b"}").is_err());
    }
}
