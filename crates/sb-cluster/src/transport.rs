//! The TCP + mutual-TLS transport (plan §5.3.1, PLT-20).
//!
//! `rustls` 0.23 with the workspace's `aws-lc-rs` provider, a self-signed
//! device certificate from `rcgen` (10-year validity) and a custom verifier on
//! both sides:
//!
//! * the **dialer** verifies the server certificate by pin (SHA-256 of the DER)
//!   on a rejoin, and accepts an unknown certificate only in the pairing
//!   intent (the pin is written after the SPAKE2 code matched);
//! * the **acceptor** records the client certificate's DER and enforces the
//!   pin in the `Hello` handler, so a refused peer gets a reason
//!   (`not in the trust list`) instead of a bare TLS alert.
//!
//! TLS 1.2/1.3 signature verification still runs through rustls's own
//! `verify_tls12_signature` / `verify_tls13_signature` with the provider's
//! algorithms: only the chain/hostname check is replaced by the pin.

use std::net::{IpAddr, Shutdown, SocketAddr, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex, Once};
use std::time::Duration;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::server::{ClientHello, ResolvesServerCert};
use rustls::sign::CertifiedKey;
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, DistinguishedName, Error as TlsError,
    ServerConfig, ServerConnection, SignatureScheme, StreamOwned,
};
use sb_ports::{ClusterTransportKind, PortError};

use crate::protocol::{Frame, ReadFrameError, read_frame, write_frame};
use crate::trust::{hex_decode, pem_to_der, sha256_hex};

/// How long one outbound TCP connect may take (plan §7.3, issue 780 Card C).
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);

/// The total time one outbound dial may spend on its candidate addresses
/// (plan §7.3, issue 780 Card C): stale advert addresses must not block the
/// pairing command for N × CONNECT_TIMEOUT.
pub const DIAL_BUDGET: Duration = Duration::from_secs(4);

/// How long a connection may spend on one frame during the handshake.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

/// How long one outbound write of an installed link may wait on a full
/// socket window before the link loop takes another turn (issue 669). The
/// link does not inherit the 5 s handshake timeout: a slow peer's window must
/// not stall the keepalive, the reader or the session outbox.
pub const LINK_WRITE_TIMEOUT: Duration = Duration::from_millis(50);

/// Install the process-wide rustls crypto provider (idempotent).
pub fn ensure_provider() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = default_provider().install_default();
    });
}

/// A freshly generated device certificate and its private key (PEM + DER).
pub struct DeviceCertificate {
    pub cert_pem: String,
    pub cert_der: Vec<u8>,
    pub key_pem: String,
    pub key_der: Vec<u8>,
    pub fingerprint: String,
}

/// Generate the self-signed device certificate with `rcgen`: ECDSA, valid
/// 2026-01-01 to 2036-12-31 (the 10-year rule of plan §5.3), SAN = the boot
/// name and the device id.
pub fn generate_device_certificate(device_id: &str) -> Result<DeviceCertificate, PortError> {
    let mut params =
        rcgen::CertificateParams::new(vec!["statsbiker".to_string(), device_id.to_string()])
            .map_err(|error| PortError::Cluster(format!("certificate params: {error}")))?;
    params.not_before = rcgen::date_time_ymd(2026, 1, 1);
    params.not_after = rcgen::date_time_ymd(2036, 12, 31);
    let key = rcgen::KeyPair::generate()
        .map_err(|error| PortError::Cluster(format!("key generation: {error}")))?;
    let cert = params
        .self_signed(&key)
        .map_err(|error| PortError::Cluster(format!("certificate signing: {error}")))?;
    let cert_der = cert.der().to_vec();
    let fingerprint = sha256_hex(&cert_der);
    Ok(DeviceCertificate {
        cert_pem: cert.pem(),
        cert_der,
        key_pem: key.serialize_pem(),
        key_der: key.serialize_der(),
        fingerprint,
    })
}

/// Parse a stored private key PEM into its PKCS#8 DER bytes (via `rcgen`'s
/// own key parser — no hand-written key decoding).
pub fn key_der_from_pem(key_pem: &str) -> Result<Vec<u8>, PortError> {
    let key = rcgen::KeyPair::from_pem(key_pem)
        .map_err(|error| PortError::Cluster(format!("stored device key: {error}")))?;
    Ok(key.serialize_der())
}

/// The certificate DER of a stored PEM.
pub fn cert_der_from_pem(cert_pem: &str) -> Result<Vec<u8>, PortError> {
    pem_to_der(cert_pem)
}

/// The client-side verifier: records the server certificate's DER and, when a
/// pin is set (rejoin), accepts only the pinned fingerprint.
#[derive(Debug)]
pub struct RecordingServerVerifier {
    presented: Mutex<Option<Vec<u8>>>,
    pin: Option<String>,
}

impl RecordingServerVerifier {
    pub fn new(pin: Option<String>) -> Self {
        Self {
            presented: Mutex::new(None),
            pin,
        }
    }

    /// The DER bytes of the server certificate seen in this handshake.
    pub fn presented(&self) -> Option<Vec<u8>> {
        self.presented.lock().ok().and_then(|guard| guard.clone())
    }

    fn check_pin(&self, end_entity: &CertificateDer<'_>) -> Result<(), TlsError> {
        match &self.pin {
            Some(expected) if *expected != sha256_hex(end_entity.as_ref()) => Err(
                TlsError::InvalidCertificate(rustls::CertificateError::BadSignature),
            ),
            _ => Ok(()),
        }
    }
}

impl ServerCertVerifier for RecordingServerVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        self.check_pin(end_entity)?;
        if let Ok(mut guard) = self.presented.lock() {
            *guard = Some(end_entity.as_ref().to_vec());
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &default_provider().signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &default_provider().signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// The server-side verifier: records the client certificate's DER; the
/// `Hello` handler enforces the pin and answers a contract reason.
#[derive(Debug, Default)]
pub struct RecordingClientVerifier {
    presented: Mutex<Option<Vec<u8>>>,
}

impl RecordingClientVerifier {
    pub fn new() -> Self {
        Self::default()
    }

    /// The DER bytes of the client certificate seen in this handshake.
    pub fn presented(&self) -> Option<Vec<u8>> {
        self.presented.lock().ok().and_then(|guard| guard.clone())
    }
}

impl ClientCertVerifier for RecordingClientVerifier {
    fn offer_client_auth(&self) -> bool {
        true
    }

    fn client_auth_mandatory(&self) -> bool {
        true
    }

    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _now: UnixTime,
    ) -> Result<ClientCertVerified, TlsError> {
        if let Ok(mut guard) = self.presented.lock() {
            *guard = Some(end_entity.as_ref().to_vec());
        }
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &default_provider().signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &default_provider().signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// The server's only certificate.
#[derive(Debug)]
struct StaticResolver {
    certified: Arc<CertifiedKey>,
}

impl ResolvesServerCert for StaticResolver {
    fn resolve(&self, _client_hello: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(self.certified.clone())
    }
}

/// Build the server TLS config with this device's certificate and a client
/// verifier that records the peer certificate.
pub fn server_config(
    cert_der: Vec<u8>,
    key_der: Vec<u8>,
) -> Result<(Arc<ServerConfig>, Arc<RecordingClientVerifier>), PortError> {
    ensure_provider();
    let verifier = Arc::new(RecordingClientVerifier::new());
    let signing_key = rustls::crypto::aws_lc_rs::sign::any_supported_type(&PrivateKeyDer::Pkcs8(
        PrivatePkcs8KeyDer::from(key_der),
    ))
    .map_err(|error| PortError::Cluster(format!("device key: {error}")))?;
    let certified = Arc::new(CertifiedKey::new(
        vec![CertificateDer::from(cert_der)],
        signing_key,
    ));
    let provider = Arc::new(default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|error| PortError::Cluster(format!("tls versions: {error}")))?
        .with_client_cert_verifier(verifier.clone())
        .with_cert_resolver(Arc::new(StaticResolver { certified }));
    Ok((Arc::new(config), verifier))
}

/// Build the client TLS config with this device's certificate and a server
/// verifier that records the peer certificate (pinned on a rejoin).
pub fn client_config(
    cert_der: Vec<u8>,
    key_der: Vec<u8>,
    pin: Option<String>,
) -> Result<(Arc<ClientConfig>, Arc<RecordingServerVerifier>), PortError> {
    ensure_provider();
    let verifier = Arc::new(RecordingServerVerifier::new(pin));
    let provider = Arc::new(default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|error| PortError::Cluster(format!("tls versions: {error}")))?
        .dangerous()
        .with_custom_certificate_verifier(verifier.clone())
        .with_client_auth_cert(
            vec![CertificateDer::from(cert_der)],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key_der)),
        )
        .map_err(|error| PortError::Cluster(format!("device certificate: {error}")))?;
    Ok((Arc::new(config), verifier))
}

/// One open TLS stream (client or server side) with frame helpers.
pub enum TlsConn {
    Client(StreamOwned<ClientConnection, TcpStream>),
    Server(StreamOwned<ServerConnection, TcpStream>),
}

/// One polled TLS read (issue 669): deliver already decrypted plaintext when
/// present, else read one chunk of ciphertext and decrypt it. Unlike
/// `Stream::read` it never flushes a pending write first, so a full send
/// window cannot block the reader from the peer's keepalive.
macro_rules! poll_read {
    ($conn:expr, $sock:expr, $buffer:expr) => {{
        use std::io::Read;
        let conn = &mut $conn;
        let sock = &mut $sock;
        match conn.reader().read($buffer) {
            Ok(0) => return Ok(0),
            Ok(read) => return Ok(read),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(error) => return Err(error),
        }
        match conn.read_tls(sock) {
            Ok(0) => return Ok(0),
            Ok(_) => {}
            Err(error) => return Err(error),
        }
        if conn.process_new_packets().is_err() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "tls record",
            ));
        }
        match conn.reader().read($buffer) {
            Ok(read) => Ok(read),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => Err(
                std::io::Error::new(std::io::ErrorKind::WouldBlock, "no plaintext yet"),
            ),
            Err(error) => Err(error),
        }
    }};
}

/// Hand the TLS layer's buffered bytes to the socket (issue 669). `Ok(true)`
/// = everything handed over, `Ok(false)` = the socket window is full right
/// now (retry on the next tick), `Err` = the channel is broken.
macro_rules! flush_tls {
    ($conn:expr, $sock:expr) => {{
        let conn = &mut $conn;
        let sock = &mut $sock;
        while conn.wants_write() {
            match conn.write_tls(sock) {
                Ok(0) => {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::WriteZero,
                        "tls flush",
                    ));
                }
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        || error.kind() == std::io::ErrorKind::TimedOut =>
                {
                    return Ok(false);
                }
                Err(error) => return Err(error),
            }
        }
        Ok(true)
    }};
}

impl TlsConn {
    /// Dial `addr:port`, run the mutual-TLS handshake and answer the stream
    /// plus the server certificate's DER. `pinned` refuses any certificate
    /// whose SHA-256 fingerprint differs (the rejoin path).
    pub fn dial(
        addr: &str,
        port: u16,
        cert_der: &[u8],
        key_der: &[u8],
        pinned: Option<&str>,
    ) -> Result<(Self, Vec<u8>), PortError> {
        Self::dial_with_timeout(addr, port, cert_der, key_der, pinned, CONNECT_TIMEOUT)
    }

    /// Like [`TlsConn::dial`] but with a caller-chosen TCP connect timeout
    /// (issue 780 Card C: the dial budget shrinks the per-candidate window);
    /// the TLS handshake keeps `HANDSHAKE_TIMEOUT`.
    pub fn dial_with_timeout(
        addr: &str,
        port: u16,
        cert_der: &[u8],
        key_der: &[u8],
        pinned: Option<&str>,
        connect_timeout: Duration,
    ) -> Result<(Self, Vec<u8>), PortError> {
        let ip: IpAddr = addr
            .trim()
            .parse()
            .map_err(|_| PortError::Cluster(format!("address {addr:?} is not an IP address")))?;
        let socket = SocketAddr::new(ip, port);
        let tcp = TcpStream::connect_timeout(&socket, connect_timeout)
            .map_err(|error| PortError::Cluster(format!("connect {socket}: {error}")))?;
        // Issue 692: the frames are small control messages — Nagle plus the
        // peer's delayed ACK would hold each one back ~40 ms.
        tcp.set_nodelay(true).ok();
        tcp.set_read_timeout(Some(HANDSHAKE_TIMEOUT)).ok();
        tcp.set_write_timeout(Some(HANDSHAKE_TIMEOUT)).ok();
        let (config, verifier) = client_config(
            cert_der.to_vec(),
            key_der.to_vec(),
            pinned.map(str::to_string),
        )?;
        let server_name = ServerName::try_from("statsbiker".to_string())
            .map_err(|_| PortError::Cluster("invalid server name".to_string()))?;
        let connection = ClientConnection::new(config, server_name)
            .map_err(|error| PortError::Cluster(format!("tls client: {error}")))?;
        let mut stream = StreamOwned::new(connection, tcp);
        while stream.conn.is_handshaking() {
            stream
                .conn
                .complete_io(&mut stream.sock)
                .map_err(|error| PortError::Cluster(format!("tls handshake: {error}")))?;
        }
        let peer_cert = verifier
            .presented()
            .ok_or_else(|| PortError::Cluster("peer sent no certificate".to_string()))?;
        Ok((TlsConn::Client(stream), peer_cert))
    }

    /// Run the accepting side of the mutual-TLS handshake on `tcp` and answer
    /// the stream plus the client certificate's DER.
    pub fn accept(
        tcp: TcpStream,
        cert_der: &[u8],
        key_der: &[u8],
    ) -> Result<(Self, Vec<u8>), PortError> {
        tcp.set_nonblocking(false).ok();
        // Issue 692: accepted sockets get the same no-delay setting as the
        // dialled side; either end alone would keep Nagle on its own sends.
        tcp.set_nodelay(true).ok();
        tcp.set_read_timeout(Some(HANDSHAKE_TIMEOUT)).ok();
        tcp.set_write_timeout(Some(HANDSHAKE_TIMEOUT)).ok();
        let (config, verifier) = server_config(cert_der.to_vec(), key_der.to_vec())?;
        let connection = ServerConnection::new(config)
            .map_err(|error| PortError::Cluster(format!("tls server: {error}")))?;
        let mut stream = StreamOwned::new(connection, tcp);
        while stream.conn.is_handshaking() {
            stream
                .conn
                .complete_io(&mut stream.sock)
                .map_err(|error| PortError::Cluster(format!("tls handshake: {error}")))?;
        }
        let peer_cert = verifier
            .presented()
            .ok_or_else(|| PortError::Cluster("peer sent no certificate".to_string()))?;
        Ok((TlsConn::Server(stream), peer_cert))
    }

    fn sock(&self) -> &TcpStream {
        match self {
            TlsConn::Client(stream) => &stream.sock,
            TlsConn::Server(stream) => &stream.sock,
        }
    }

    /// Set the socket's read timeout (`None` = blocking).
    pub fn set_read_timeout(&mut self, timeout: Option<Duration>) {
        let _ = self.sock().set_read_timeout(timeout);
    }

    /// Set the socket's write timeout (`None` = blocking).
    pub fn set_write_timeout(&mut self, timeout: Option<Duration>) {
        let _ = self.sock().set_write_timeout(timeout);
    }

    /// Write one frame and flush.
    pub fn write_frame(&mut self, frame: &Frame) -> Result<(), ReadFrameError> {
        match self {
            TlsConn::Client(stream) => write_frame(stream, frame),
            TlsConn::Server(stream) => write_frame(stream, frame),
        }
    }

    /// Read one frame.
    pub fn read_frame(&mut self) -> Result<Frame, ReadFrameError> {
        match self {
            TlsConn::Client(stream) => read_frame(stream),
            TlsConn::Server(stream) => read_frame(stream),
        }
    }

    /// Read whatever bytes already arrived into `buffer` (a polled read, CS-07):
    /// answers the byte count, zero means the peer closed the connection. The
    /// caller frames the bytes itself ([`crate::protocol::FrameReader`]), so a
    /// read timeout in the middle of a frame keeps what was read.
    ///
    /// The polled read never flushes a pending write first (issue 669): the
    /// TLS layer holds buffered outbound bytes while the peer's receive window
    /// is full, and the reader must keep reading the peer's keepalive then.
    pub fn read_bytes(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        match self {
            TlsConn::Client(stream) => poll_read!(stream.conn, stream.sock, buffer),
            TlsConn::Server(stream) => poll_read!(stream.conn, stream.sock, buffer),
        }
    }

    /// Hand plaintext bytes to the TLS layer without touching the socket
    /// (issue 669): answers how many bytes the layer accepted, `0` while its
    /// buffer is full. Flush with [`TlsConn::flush_out`] and retry.
    pub fn write_plain(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        use std::io::Write;
        match self {
            TlsConn::Client(stream) => stream.conn.writer().write(bytes),
            TlsConn::Server(stream) => stream.conn.writer().write(bytes),
        }
    }

    /// Hand the TLS layer's buffered bytes to the socket. `Ok(true)` = all
    /// handed over; `Ok(false)` = the socket window is full right now (retry
    /// on the next tick); `Err` = the channel is broken (issue 669).
    pub fn flush_out(&mut self) -> std::io::Result<bool> {
        match self {
            TlsConn::Client(stream) => flush_tls!(stream.conn, stream.sock),
            TlsConn::Server(stream) => flush_tls!(stream.conn, stream.sock),
        }
    }

    /// Read and discard whatever the peer already sent (bounded to a few
    /// frames of 20 ms). A socket that is closed with unread data in its
    /// receive buffer answers with a RST, which would discard the `Refuse`
    /// frame the peer is about to read; draining first lets the close be a
    /// clean FIN (CLU-22).
    pub fn drain_pending(&mut self) {
        self.set_read_timeout(Some(Duration::from_millis(20)));
        for _ in 0..64 {
            if self.read_frame().is_err() {
                break;
            }
        }
        self.set_read_timeout(Some(HANDSHAKE_TIMEOUT));
    }

    /// Shut the connection down immediately (both directions).
    pub fn shutdown(&mut self) {
        let _ = self.sock().shutdown(Shutdown::Both);
    }
}

/// Read the local link class, best effort and never a guess: parse the
/// default route of `/proc/net/route`, then ask whether the interface
/// directory carries a `wireless` entry (`wifi`), exists without one
/// (`wired`), or cannot be read (`unknown`). Loopback and a missing
/// `/proc/net/route` answer `unknown`.
pub fn detect_local_transport() -> ClusterTransportKind {
    let route = std::fs::read_to_string("/proc/net/route").unwrap_or_default();
    transport_from_route(&route, |iface| {
        let base = Path::new("/sys/class/net").join(iface);
        if !base.exists() {
            return None;
        }
        Some(base.join("wireless").exists())
    })
}

/// The pure part of [`detect_local_transport`], so the rule is testable
/// without `/proc` or `/sys`.
pub fn transport_from_route(
    route: &str,
    iface_is_wireless: impl Fn(&str) -> Option<bool>,
) -> ClusterTransportKind {
    for line in route.lines().skip(1) {
        let columns: Vec<&str> = line.split_whitespace().collect();
        if columns.len() < 2 {
            continue;
        }
        let iface = columns[0];
        if columns[1] != "00000000" || iface == "lo" {
            continue;
        }
        return match iface_is_wireless(iface) {
            Some(true) => ClusterTransportKind::Wifi,
            Some(false) => ClusterTransportKind::Wired,
            None => ClusterTransportKind::Unknown,
        };
    }
    ClusterTransportKind::Unknown
}

/// Decode a hex-encoded SPAKE2 message; `None` when it is not hex.
pub fn decode_hex_bytes(text: &str) -> Option<Vec<u8>> {
    hex_decode(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_ports::ClusterTransportKind;

    #[test]
    fn a_generated_certificate_has_a_stable_sha256_fingerprint_and_parses_from_pem() {
        let first = generate_device_certificate("9c1f").unwrap();
        let second = generate_device_certificate("9c1f").unwrap();
        assert_eq!(first.fingerprint.len(), 64);
        assert_ne!(first.fingerprint, second.fingerprint);
        assert_eq!(first.fingerprint, sha256_hex(&first.cert_der));
        assert_eq!(cert_der_from_pem(&first.cert_pem).unwrap(), first.cert_der);
        assert_eq!(key_der_from_pem(&first.key_pem).unwrap(), first.key_der);
        assert!(first.cert_pem.contains("BEGIN CERTIFICATE"));
        assert!(!first.cert_pem.contains("PRIVATE KEY"));
        assert!(first.key_pem.contains("PRIVATE KEY"));
    }

    #[test]
    fn the_route_parser_answers_wifi_wired_or_unknown_and_never_guesses() {
        let route = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                     wlp1s0\t00000000\t0100A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n";
        assert_eq!(
            transport_from_route(route, |_| Some(true)),
            ClusterTransportKind::Wifi
        );
        assert_eq!(
            transport_from_route(route, |_| Some(false)),
            ClusterTransportKind::Wired
        );
        assert_eq!(
            transport_from_route(route, |_| None),
            ClusterTransportKind::Unknown
        );
        assert_eq!(
            transport_from_route("Iface\tDestination\n", |_| Some(false)),
            ClusterTransportKind::Unknown
        );
        let loopback_only = "Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
                             lo\t00000000\t00000000\t0001\t0\t0\t0\t000000FF\t0\t0\t0\n";
        assert_eq!(
            transport_from_route(loopback_only, |_| Some(false)),
            ClusterTransportKind::Unknown
        );
        // A ragged line and a non-default route are skipped, not guessed.
        let ragged = format!("Iface\tDestination\nlonely\n{route}");
        assert_eq!(
            transport_from_route(&ragged, |_| Some(true)),
            ClusterTransportKind::Wifi
        );
        assert_eq!(decode_hex_bytes("0aFF").unwrap(), vec![0x0a, 0xff]);
        assert!(decode_hex_bytes("xyz").is_none());
    }

    #[test]
    fn invalid_der_inputs_are_loud_errors_and_the_certificate_helpers_are_exercised() {
        assert!(key_der_from_pem("not a key").is_err());
        assert!(cert_der_from_pem("not a certificate").is_err());
        assert!(server_config(vec![1, 2, 3], vec![4, 5, 6]).is_err());
        let cert = generate_device_certificate("helper-device").unwrap();
        assert!(client_config(vec![1, 2, 3], cert.key_der.clone(), None).is_err());
        let (_, verifier) =
            client_config(cert.cert_der.clone(), cert.key_der.clone(), None).unwrap();
        assert!(
            verifier.presented().is_none(),
            "nothing seen before a handshake"
        );
        let (_, server_verifier) =
            server_config(cert.cert_der.clone(), cert.key_der.clone()).unwrap();
        assert!(server_verifier.presented().is_none());
        let _ = detect_local_transport();
    }

    #[test]
    fn a_cluster_socket_sets_tcp_nodelay_on_dial_and_accept() {
        let server_cert = generate_device_certificate("server-device").unwrap();
        let client_cert = generate_device_certificate("client-device").unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server_der = server_cert.cert_der.clone();
        let server_key = server_cert.key_der.clone();
        let server = std::thread::spawn(move || {
            let (tcp, _) = listener.accept().unwrap();
            let (conn, _) = TlsConn::accept(tcp, &server_der, &server_key).unwrap();
            conn.sock().nodelay().unwrap()
        });
        let (client, _) = TlsConn::dial(
            &addr.ip().to_string(),
            addr.port(),
            &client_cert.cert_der,
            &client_cert.key_der,
            None,
        )
        .unwrap();
        assert!(
            client.sock().nodelay().unwrap(),
            "the dialled cluster socket has TCP_NODELAY (issue 692)"
        );
        assert!(
            server.join().unwrap(),
            "the accepted cluster socket has TCP_NODELAY (issue 692)"
        );
    }

    #[test]
    fn two_local_endpoints_handshake_exchange_frames_and_honour_the_pin() {
        use std::io::Write;
        use std::net::TcpListener;

        let server_cert = generate_device_certificate("server-device").unwrap();
        let client_cert = generate_device_certificate("client-device").unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server_der = server_cert.cert_der.clone();
        let server_key = server_cert.key_der.clone();
        let server_thread = std::thread::spawn(move || {
            let (tcp, _) = listener.accept().unwrap();
            let (mut conn, peer_der) = TlsConn::accept(tcp, &server_der, &server_key).unwrap();
            let ping = conn.read_frame().unwrap();
            conn.write_frame(&Frame::Accepted).unwrap();
            conn.shutdown();
            (ping, peer_der)
        });
        let (mut conn, peer_der) = TlsConn::dial(
            "127.0.0.1",
            addr.port(),
            &client_cert.cert_der,
            &client_cert.key_der,
            Some(&server_cert.fingerprint),
        )
        .unwrap();
        assert_eq!(sha256_hex(&peer_der), server_cert.fingerprint);
        conn.write_frame(&Frame::Ping).unwrap();
        assert_eq!(conn.read_frame().unwrap(), Frame::Accepted);
        conn.shutdown();
        let (ping, client_seen) = server_thread.join().unwrap();
        assert_eq!(ping, Frame::Ping);
        assert_eq!(sha256_hex(&client_seen), client_cert.fingerprint);

        // A pin that names another certificate refuses the handshake.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server_der = server_cert.cert_der.clone();
        let server_key = server_cert.key_der.clone();
        let server_thread = std::thread::spawn(move || {
            let (tcp, _) = listener.accept().unwrap();
            TlsConn::accept(tcp, &server_der, &server_key).is_err()
        });
        let wrong_pin = "00".repeat(32);
        let refused = TlsConn::dial(
            "127.0.0.1",
            addr.port(),
            &client_cert.cert_der,
            &client_cert.key_der,
            Some(wrong_pin.as_str()),
        );
        assert!(refused.is_err(), "an unpinned certificate is refused");
        assert!(
            server_thread.join().unwrap(),
            "the server sees the failed handshake"
        );

        // A plain TCP peer that sends garbage fails the TLS accept.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server_der = server_cert.cert_der.clone();
        let server_key = server_cert.key_der.clone();
        let server_thread = std::thread::spawn(move || {
            let (tcp, _) = listener.accept().unwrap();
            TlsConn::accept(tcp, &server_der, &server_key).is_err()
        });
        let mut plain = TcpStream::connect(addr).unwrap();
        plain.write_all(b"not tls at all\n").unwrap();
        plain.shutdown(Shutdown::Both).unwrap();
        assert!(
            server_thread.join().unwrap(),
            "a plain peer cannot complete TLS"
        );

        // Unreachable and non-IP addresses are loud errors.
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let closed_port = closed.local_addr().unwrap().port();
        drop(closed);
        assert!(
            TlsConn::dial(
                "127.0.0.1",
                closed_port,
                &client_cert.cert_der,
                &client_cert.key_der,
                None
            )
            .is_err()
        );
        assert!(
            TlsConn::dial(
                "not-an-ip",
                47820,
                &client_cert.cert_der,
                &client_cert.key_der,
                None
            )
            .is_err()
        );
    }

    /// Issue 780 (Card C): the plan timeouts are pinned (1 s per connect,
    /// 4 s per dial) and `dial_with_timeout` takes the caller's window.
    #[test]
    fn issue780_the_connect_timeout_and_dial_budget_defaults_are_pinned() {
        assert_eq!(CONNECT_TIMEOUT, Duration::from_secs(1));
        assert_eq!(DIAL_BUDGET, Duration::from_secs(4));
        let client = generate_device_certificate("client").unwrap();
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = closed.local_addr().unwrap().port();
        drop(closed);
        for timeout in [Duration::from_millis(50), CONNECT_TIMEOUT] {
            assert!(
                TlsConn::dial_with_timeout(
                    "127.0.0.1",
                    port,
                    &client.cert_der,
                    &client.key_der,
                    None,
                    timeout,
                )
                .is_err(),
                "a closed port is an error with timeout {timeout:?}"
            );
        }
    }
}
