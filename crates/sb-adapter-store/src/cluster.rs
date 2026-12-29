//! The SQLite cluster trust store (Cluster-Sync-MVP, CLU-01, CLU-02, CLU-22,
//! plan §5.4).
//!
//! Reads and writes `cluster_self` (the one-row device identity and its
//! certificate) and `cluster_peers` (the trust list: `paired` rows with the
//! pinned certificate, `refused` rows with the instant and the reason) created
//! by migration 35. Only public data lives here: the private key is in the OS
//! keystore behind `SecretPort`. A row the port types cannot accept is a loud
//! [`PortError::Store`], never a silent default (PLT-09).

use rusqlite::{OptionalExtension, params};
use sb_ports::{
    ClusterPlatform, ClusterTransportKind, ClusterTrustStorePort, PortError, RefusalReason,
    RefusedPeer, ThisDevice, TrustedPeer, short_id,
};

use crate::db::{SqliteStore, db_error};

fn corrupt(column: &str, value: String) -> PortError {
    PortError::Store(format!("cluster store: invalid {column} {value:?}"))
}

fn require_text(value: &str, what: &str) -> Result<String, PortError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(PortError::Store(format!(
            "cluster store: {what} must not be empty"
        )));
    }
    Ok(trimmed.to_string())
}

/// A PEM block is stored byte-for-byte (its trailing newline is part of the
/// file); only an all-blank value is refused.
fn require_pem(value: &str, what: &str) -> Result<String, PortError> {
    if value.trim().is_empty() {
        return Err(PortError::Store(format!(
            "cluster store: {what} must not be empty"
        )));
    }
    Ok(value.to_string())
}

impl ClusterTrustStorePort for SqliteStore {
    fn self_identity(&self) -> Result<Option<ThisDevice>, PortError> {
        let mut stmt = self
            .conn()
            .prepare("SELECT device_id, short_id, name, platform FROM cluster_self WHERE id = 1")
            .map_err(db_error)?;
        let mut rows = stmt.query([]).map_err(db_error)?;
        let Some(row) = rows.next().map_err(db_error)? else {
            return Ok(None);
        };
        let device_id: String = row.get(0).map_err(db_error)?;
        let short_id_value: String = row.get(1).map_err(db_error)?;
        let name: String = row.get(2).map_err(db_error)?;
        let platform_word: String = row.get(3).map_err(db_error)?;
        if device_id.trim().is_empty() {
            return Err(corrupt("device_id", device_id));
        }
        if short_id_value.trim().is_empty() {
            return Err(corrupt("short_id", short_id_value));
        }
        if name.trim().is_empty() {
            return Err(corrupt("name", name));
        }
        let platform = ClusterPlatform::parse(&platform_word)
            .ok_or_else(|| corrupt("platform", platform_word))?;
        Ok(Some(ThisDevice {
            id: device_id,
            short_id: short_id_value,
            name,
            platform,
            transport: ClusterTransportKind::Unknown,
        }))
    }

    fn save_self_identity(&mut self, device: &ThisDevice) -> Result<(), PortError> {
        let device_id = require_text(&device.id, "device id")?;
        let short = if device.short_id.trim().is_empty() {
            short_id(&device_id)
        } else {
            require_text(&device.short_id, "short id")?
        };
        let name = require_text(&device.name, "device name")?;
        let tx = self.write_tx().map_err(db_error)?;
        // The first save inserts the one-row identity with empty certificate
        // columns (the certificate is written by `save_certificate` right
        // after); a later save updates the identity fields and keeps the
        // certificate. `created_at_ms` is stamped by SQLite on insert.
        tx.execute(
            "INSERT INTO cluster_self \
               (id, device_id, short_id, name, platform, cert_pem, fingerprint, created_at_ms) \
             VALUES (1, ?1, ?2, ?3, ?4, '', '', CAST(strftime('%s','now') AS INTEGER) * 1000) \
             ON CONFLICT(id) DO UPDATE SET \
               device_id = excluded.device_id, \
               short_id = excluded.short_id, \
               name = excluded.name, \
               platform = excluded.platform",
            params![device_id, short, name, device.platform.word()],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn certificate(&self) -> Result<Option<(String, String)>, PortError> {
        let mut stmt = self
            .conn()
            .prepare("SELECT cert_pem, fingerprint FROM cluster_self WHERE id = 1")
            .map_err(db_error)?;
        let mut rows = stmt.query([]).map_err(db_error)?;
        let Some(row) = rows.next().map_err(db_error)? else {
            return Ok(None);
        };
        let pem: String = row.get(0).map_err(db_error)?;
        let fingerprint: String = row.get(1).map_err(db_error)?;
        if pem.trim().is_empty() && fingerprint.trim().is_empty() {
            return Ok(None);
        }
        Ok(Some((pem, fingerprint)))
    }

    fn save_certificate(&mut self, pem: &str, fingerprint: &str) -> Result<(), PortError> {
        let pem = require_pem(pem, "certificate PEM")?;
        let fingerprint = require_text(fingerprint, "certificate fingerprint")?;
        let tx = self.write_tx().map_err(db_error)?;
        let updated = tx
            .execute(
                "UPDATE cluster_self SET cert_pem = ?1, fingerprint = ?2 WHERE id = 1",
                params![pem, fingerprint],
            )
            .map_err(db_error)?;
        if updated == 0 {
            return Err(PortError::Store(
                "cluster store: save the identity before its certificate".to_string(),
            ));
        }
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn peers(&self) -> Result<Vec<TrustedPeer>, PortError> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT device_id, name, platform, cert_pem, cert_fingerprint, paired_at_ms \
                 FROM cluster_peers WHERE state = 'paired' ORDER BY paired_at_ms, device_id",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<i64>>(5)?,
                ))
            })
            .map_err(db_error)?;
        let mut peers = Vec::new();
        for row in rows {
            let (device_id, name, platform_word, cert_pem, fingerprint, paired_at_ms) =
                row.map_err(db_error)?;
            let platform = ClusterPlatform::parse(&platform_word)
                .ok_or_else(|| corrupt("platform", platform_word))?;
            let cert_pem = cert_pem
                .filter(|pem| !pem.trim().is_empty())
                .ok_or_else(|| corrupt("cert_pem", "missing on a paired row".to_string()))?;
            let cert_fingerprint = fingerprint
                .filter(|value| !value.trim().is_empty())
                .ok_or_else(|| {
                    corrupt("cert_fingerprint", "missing on a paired row".to_string())
                })?;
            let paired_at_ms = paired_at_ms
                .ok_or_else(|| corrupt("paired_at_ms", "missing on a paired row".to_string()))?;
            peers.push(TrustedPeer {
                device_id,
                name,
                platform,
                cert_fingerprint,
                cert_pem,
                paired_at_ms,
            });
        }
        Ok(peers)
    }

    fn refused(&self) -> Result<Vec<RefusedPeer>, PortError> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT device_id, name, platform, asked_at_ms, refused_reason \
                 FROM cluster_peers WHERE state = 'refused' ORDER BY asked_at_ms, device_id",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            })
            .map_err(db_error)?;
        let mut refused = Vec::new();
        for row in rows {
            let (device_id, name, platform_word, asked_at_ms, reason_word) =
                row.map_err(db_error)?;
            let platform = ClusterPlatform::parse(&platform_word)
                .ok_or_else(|| corrupt("platform", platform_word))?;
            let reason_word =
                reason_word.ok_or_else(|| corrupt("refused_reason", "missing".to_string()))?;
            let reason = RefusalReason::parse(&reason_word)
                .ok_or_else(|| corrupt("refused_reason", reason_word))?;
            let asked_at_ms = asked_at_ms
                .ok_or_else(|| corrupt("asked_at_ms", "missing on a refused row".to_string()))?;
            refused.push(RefusedPeer {
                device_id,
                name,
                platform,
                asked_at_ms,
                reason,
            });
        }
        Ok(refused)
    }

    fn upsert_paired(&mut self, peer: &TrustedPeer) -> Result<(), PortError> {
        let device_id = require_text(&peer.device_id, "peer device id")?;
        let name = require_text(&peer.name, "peer name")?;
        let cert_pem = require_pem(&peer.cert_pem, "peer certificate PEM")?;
        let fingerprint = require_text(&peer.cert_fingerprint, "peer fingerprint")?;
        let short = short_id(&device_id);
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "INSERT INTO cluster_peers \
               (device_id, short_id, name, platform, cert_pem, cert_fingerprint, state, \
                paired_at_ms, asked_at_ms, refused_reason) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'paired', ?7, NULL, NULL) \
             ON CONFLICT(device_id) DO UPDATE SET \
               short_id = excluded.short_id, \
               name = excluded.name, \
               platform = excluded.platform, \
               cert_pem = excluded.cert_pem, \
               cert_fingerprint = excluded.cert_fingerprint, \
               state = 'paired', \
               paired_at_ms = excluded.paired_at_ms, \
               asked_at_ms = NULL, \
               refused_reason = NULL",
            params![
                device_id,
                short,
                name,
                peer.platform.word(),
                cert_pem,
                fingerprint,
                peer.paired_at_ms
            ],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn upsert_refused(&mut self, peer: &RefusedPeer) -> Result<(), PortError> {
        let device_id = require_text(&peer.device_id, "peer device id")?;
        let name = require_text(&peer.name, "peer name")?;
        let short = short_id(&device_id);
        let tx = self.write_tx().map_err(db_error)?;
        // CLU-02 (issue 544): a refusal never demotes a paired row. A row in
        // the trust list keeps its state, certificate and pin; the refusal is
        // carried beside the pairing, not written over it.
        let state: Option<String> = tx
            .query_row(
                "SELECT state FROM cluster_peers WHERE device_id = ?1",
                params![device_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if state.as_deref() == Some("paired") {
            drop(tx);
            return Ok(());
        }
        tx.execute(
            "INSERT INTO cluster_peers \
               (device_id, short_id, name, platform, cert_pem, cert_fingerprint, state, \
                paired_at_ms, asked_at_ms, refused_reason) \
             VALUES (?1, ?2, ?3, ?4, NULL, NULL, 'refused', NULL, ?5, ?6) \
             ON CONFLICT(device_id) DO UPDATE SET \
               short_id = excluded.short_id, \
               name = excluded.name, \
               platform = excluded.platform, \
               state = 'refused', \
               asked_at_ms = excluded.asked_at_ms, \
               refused_reason = excluded.refused_reason",
            params![
                device_id,
                short,
                name,
                peer.platform.word(),
                peer.asked_at_ms,
                peer.reason.word()
            ],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn remove_peer(&mut self, device_id: &str) -> Result<(), PortError> {
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "DELETE FROM cluster_peers WHERE device_id = ?1",
            params![device_id],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }
}
