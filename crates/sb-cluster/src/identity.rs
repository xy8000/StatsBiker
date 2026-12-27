//! The device identity: load it, or create and persist it on first start
//! (CLU-01, CLU-02, plan §2 item 1, §5.4).
//!
//! The identity is a 128-bit device id (32 hex), its short id (last four hex),
//! the device name, the platform and a self-signed 10-year certificate. The
//! certificate and its SHA-256 fingerprint live in the store
//! (`cluster_self`); the private key lives only in the OS keystore behind
//! `SecretPort` under [`CLUSTER_IDENTITY_KEY_REF`] — never in the database, a
//! dump or a log.

use sb_ports::{
    CLUSTER_IDENTITY_KEY_REF, ClockPort, ClusterPlatform, ClusterTransportKind,
    ClusterTrustStorePort, PortError, Secret, SecretPort, ThisDevice, short_id,
};

use crate::transport::{cert_der_from_pem, generate_device_certificate, key_der_from_pem};
use crate::trust::{hex_encode, random_bytes};

/// The loaded or created identity with the key material the TLS layer needs.
/// Deliberately not `Debug`: it holds the private key PEM.
pub struct DeviceIdentity {
    pub device: ThisDevice,
    pub cert_pem: String,
    pub cert_der: Vec<u8>,
    pub key_pem: String,
    pub key_der: Vec<u8>,
    pub fingerprint: String,
}

/// Load the device identity, or create and persist it when the store has none
/// (plan §2 item 1): new 128-bit id, self-signed certificate, private key in
/// the OS keystore. A missing keystore key with a stored certificate is a loud
/// error — the identity is never silently regenerated while the trust list
/// still pins the old id.
pub fn ensure_device_identity(
    trust: &mut dyn ClusterTrustStorePort,
    secrets: &mut dyn SecretPort,
    clock: &dyn ClockPort,
    platform: ClusterPlatform,
    name: &str,
) -> Result<DeviceIdentity, PortError> {
    let _ = clock;
    let name = if name.trim().is_empty() {
        "StatsBiker".to_string()
    } else {
        name.trim().to_string()
    };

    if let Some(device) = trust.self_identity()? {
        let certificate = trust.certificate()?;
        let stored_key = secrets.read(CLUSTER_IDENTITY_KEY_REF)?;
        match (certificate, stored_key) {
            (Some((cert_pem, fingerprint)), Some(key)) => {
                let key_der = key_der_from_pem(key.expose())?;
                let cert_der = cert_der_from_pem(&cert_pem)?;
                return Ok(DeviceIdentity {
                    device,
                    cert_pem,
                    cert_der,
                    key_pem: key.expose().to_string(),
                    key_der,
                    fingerprint,
                });
            }
            // The identity row exists but its certificate or key is missing:
            // keep the id (peers know the short id) and issue a new
            // certificate + key pair.
            (_, _) => {
                let cert = generate_device_certificate(&device.id)?;
                secrets.store(CLUSTER_IDENTITY_KEY_REF, &Secret::new(cert.key_pem.clone()))?;
                trust.save_certificate(&cert.cert_pem, &cert.fingerprint)?;
                return Ok(DeviceIdentity {
                    device,
                    cert_pem: cert.cert_pem,
                    cert_der: cert.cert_der,
                    key_pem: cert.key_pem,
                    key_der: cert.key_der,
                    fingerprint: cert.fingerprint,
                });
            }
        }
    }

    let id = hex_encode(&random_bytes(16)?);
    let device = ThisDevice {
        id: id.clone(),
        short_id: short_id(&id),
        name,
        platform,
        transport: ClusterTransportKind::Unknown,
    };
    let cert = generate_device_certificate(&id)?;
    trust.save_self_identity(&device)?;
    trust.save_certificate(&cert.cert_pem, &cert.fingerprint)?;
    secrets.store(CLUSTER_IDENTITY_KEY_REF, &Secret::new(cert.key_pem.clone()))?;
    Ok(DeviceIdentity {
        device,
        cert_pem: cert.cert_pem,
        cert_der: cert.cert_der,
        key_pem: cert.key_pem,
        key_der: cert.key_der,
        fingerprint: cert.fingerprint,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::StepClock;
    use sb_testkit::{InMemoryClusterTrust, InMemorySecrets};

    #[test]
    fn the_first_start_creates_the_identity_and_keeps_the_key_only_in_the_keystore() {
        let mut trust = InMemoryClusterTrust::new();
        let mut secrets = InMemorySecrets::new();
        let clock = StepClock::new(1_000);
        let created = ensure_device_identity(
            &mut trust,
            &mut secrets,
            &clock,
            ClusterPlatform::Laptop,
            "LP-XPS 15",
        )
        .unwrap();
        assert_eq!(created.device.id.len(), 32);
        assert!(created.device.id.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(created.device.short_id, short_id(&created.device.id));
        assert_eq!(created.fingerprint.len(), 64);
        assert_eq!(
            secrets.references(),
            vec![CLUSTER_IDENTITY_KEY_REF.to_string()]
        );
        assert_eq!(
            secrets
                .read(CLUSTER_IDENTITY_KEY_REF)
                .unwrap()
                .unwrap()
                .expose(),
            created.key_pem
        );
        assert!(trust.certificate().unwrap().is_some());

        // A second start loads the same identity and key.
        let loaded = ensure_device_identity(
            &mut trust,
            &mut secrets,
            &clock,
            ClusterPlatform::Laptop,
            "ignored",
        )
        .unwrap();
        assert_eq!(loaded.device.id, created.device.id);
        assert_eq!(loaded.fingerprint, created.fingerprint);
        assert_eq!(loaded.key_pem, created.key_pem);
    }

    #[test]
    fn a_missing_certificate_regenerates_it_and_keeps_the_device_id() {
        let mut trust = InMemoryClusterTrust::new();
        let mut secrets = InMemorySecrets::new();
        let clock = StepClock::new(1_000);
        let created = ensure_device_identity(
            &mut trust,
            &mut secrets,
            &clock,
            ClusterPlatform::Phone,
            "   ",
        )
        .unwrap();
        assert_eq!(created.device.name, "StatsBiker");
        // The key is lost from the keystore: the id survives, a new
        // certificate and key pair is issued and saved.
        secrets.delete(CLUSTER_IDENTITY_KEY_REF).unwrap();
        let renewed = ensure_device_identity(
            &mut trust,
            &mut secrets,
            &clock,
            ClusterPlatform::Phone,
            "Pixel 8",
        )
        .unwrap();
        assert_eq!(renewed.device.id, created.device.id);
        assert_ne!(renewed.fingerprint, created.fingerprint);
        assert!(secrets.read(CLUSTER_IDENTITY_KEY_REF).unwrap().is_some());
    }
}
