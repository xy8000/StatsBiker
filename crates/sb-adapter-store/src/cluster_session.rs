//! The SQLite cluster-session store (Cluster-Session plan §4.5; CS-03;
//! CLU-03, CLU-06, CLU-07, CLU-15, Q64 = a).
//!
//! Reads and writes the three device-local restart-cache tables of migration
//! 40: `cluster_session_meta` (the one meta row), `cluster_session_members`
//! (the last known roster) and `cluster_session_permits` (the last known
//! owner + active permit rows). A session itself lives in memory; a row the
//! port types cannot accept is a loud [`PortError::Store`], never a silent
//! default (PLT-09).

use rusqlite::{OptionalExtension, params};
use sb_domain::{Presence, SessionRole};
use sb_ports::{
    ClusterPlatform, ClusterSessionMemberRow, ClusterSessionMeta, ClusterSessionPermitRow,
    ClusterSessionStorePort, PortError, SessionMemberRole, SessionPhase,
};

use crate::db::{SqliteStore, db_error};

fn corrupt(column: &str, value: String) -> PortError {
    PortError::Store(format!("cluster session store: invalid {column} {value:?}"))
}

fn require_text(value: &str, what: &str) -> Result<String, PortError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(PortError::Store(format!(
            "cluster session store: {what} must not be empty"
        )));
    }
    Ok(trimmed.to_string())
}

/// A `u64` fence must fit the SQLite INTEGER (never a silent wrap).
fn fence_to_i64(fence: u64, what: &str) -> Result<i64, PortError> {
    i64::try_from(fence).map_err(|_| {
        PortError::Store(format!(
            "cluster session store: {what} fence {fence} does not fit a 64-bit signed integer"
        ))
    })
}

fn role_word(role: SessionRole) -> &'static str {
    role.word()
}

fn parse_self_role(word: &str) -> Result<SessionRole, PortError> {
    match word {
        "main" => Ok(SessionRole::Main),
        "mirrored" => Ok(SessionRole::Mirrored),
        "joining" => Ok(SessionRole::Joining),
        "lost" => Ok(SessionRole::Lost),
        other => Err(corrupt("self_role", other.to_string())),
    }
}

fn parse_presence(word: &str) -> Result<Presence, PortError> {
    match word {
        "current" => Ok(Presence::Current),
        "silent" => Ok(Presence::Silent),
        "lost" => Ok(Presence::Lost),
        other => Err(corrupt("presence", other.to_string())),
    }
}

impl ClusterSessionStorePort for SqliteStore {
    fn session_meta(&self) -> Result<Option<ClusterSessionMeta>, PortError> {
        let row = self
            .conn()
            .query_row(
                "SELECT session_id, ride_id, self_role, session_fence, state, started_at_ms, updated_at_ms \
                 FROM cluster_session_meta WHERE id = 1",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, i64>(5)?,
                        row.get::<_, i64>(6)?,
                    ))
                },
            )
            .optional()
            .map_err(db_error)?;
        let Some((
            session_id,
            ride_id,
            self_role,
            session_fence,
            state,
            started_at_ms,
            updated_at_ms,
        )) = row
        else {
            return Ok(None);
        };
        if session_id.trim().is_empty() {
            return Err(corrupt("session_id", session_id));
        }
        let session_fence = u64::try_from(session_fence)
            .map_err(|_| corrupt("session_fence", session_fence.to_string()))?;
        let phase = SessionPhase::parse(&state).ok_or_else(|| corrupt("state", state.clone()))?;
        Ok(Some(ClusterSessionMeta {
            session_id,
            ride_id: ride_id.filter(|id| !id.trim().is_empty()),
            self_role: parse_self_role(&self_role)?,
            session_fence,
            state: phase,
            started_at_ms,
            updated_at_ms,
        }))
    }

    fn save_session_meta(&mut self, meta: &ClusterSessionMeta) -> Result<(), PortError> {
        let session_id = require_text(&meta.session_id, "session id")?;
        let ride_id = meta
            .ride_id
            .as_deref()
            .map(|id| require_text(id, "ride id"))
            .transpose()?;
        let fence = fence_to_i64(meta.session_fence, "session")?;
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "INSERT INTO cluster_session_meta \
               (id, session_id, ride_id, self_role, session_fence, state, started_at_ms, updated_at_ms) \
             VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT(id) DO UPDATE SET \
               session_id = excluded.session_id, \
               ride_id = excluded.ride_id, \
               self_role = excluded.self_role, \
               session_fence = excluded.session_fence, \
               state = excluded.state, \
               started_at_ms = excluded.started_at_ms, \
               updated_at_ms = excluded.updated_at_ms",
            params![
                session_id,
                ride_id,
                role_word(meta.self_role),
                fence,
                meta.state.word(),
                meta.started_at_ms,
                meta.updated_at_ms,
            ],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn session_members(&self, session_id: &str) -> Result<Vec<ClusterSessionMemberRow>, PortError> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT session_id, device_id, name, platform, role, presence, updated_at_ms \
                 FROM cluster_session_members WHERE session_id = ?1 ORDER BY device_id ASC",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map([session_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, i64>(6)?,
                ))
            })
            .map_err(db_error)?;
        let mut members = Vec::new();
        for row in rows {
            let (session_id, device_id, name, platform_word, role_word, presence_word, updated) =
                row.map_err(db_error)?;
            if device_id.trim().is_empty() {
                return Err(corrupt("device_id", device_id));
            }
            if name.trim().is_empty() {
                return Err(corrupt("name", name));
            }
            let platform = ClusterPlatform::parse(&platform_word)
                .ok_or_else(|| corrupt("platform", platform_word))?;
            let role = SessionMemberRole::parse_storage(&role_word)
                .ok_or_else(|| corrupt("role", role_word))?;
            let presence = parse_presence(&presence_word)?;
            members.push(ClusterSessionMemberRow {
                session_id,
                device_id,
                name,
                platform,
                role,
                presence,
                updated_at_ms: updated,
            });
        }
        Ok(members)
    }

    fn replace_session_members(
        &mut self,
        session_id: &str,
        members: &[ClusterSessionMemberRow],
    ) -> Result<(), PortError> {
        let session_id = require_text(session_id, "session id")?;
        for member in members {
            require_text(&member.device_id, "device id")?;
            require_text(&member.name, "member name")?;
            if member.session_id != session_id {
                return Err(PortError::Store(format!(
                    "cluster session store: member row names session {:?} instead of {session_id:?}",
                    member.session_id
                )));
            }
        }
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "DELETE FROM cluster_session_members WHERE session_id = ?1",
            [&session_id],
        )
        .map_err(db_error)?;
        for member in members {
            tx.execute(
                "INSERT INTO cluster_session_members \
                   (session_id, device_id, name, platform, role, presence, updated_at_ms) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    session_id,
                    member.device_id,
                    member.name,
                    member.platform.word(),
                    member.role.storage_word(),
                    member.presence.word(),
                    member.updated_at_ms,
                ],
            )
            .map_err(db_error)?;
        }
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn session_permits(&self, session_id: &str) -> Result<Vec<ClusterSessionPermitRow>, PortError> {
        let mut stmt = self
            .conn()
            .prepare(
                "SELECT session_id, peripheral_id, holder_device_id, fence, expires_at_ms \
                 FROM cluster_session_permits WHERE session_id = ?1 ORDER BY peripheral_id ASC",
            )
            .map_err(db_error)?;
        let rows = stmt
            .query_map([session_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })
            .map_err(db_error)?;
        let mut permits = Vec::new();
        for row in rows {
            let (session_id, peripheral_id, holder_device_id, fence, expires_at_ms) =
                row.map_err(db_error)?;
            if peripheral_id.trim().is_empty() {
                return Err(corrupt("peripheral_id", peripheral_id));
            }
            if holder_device_id.trim().is_empty() {
                return Err(corrupt("holder_device_id", holder_device_id));
            }
            let fence = u64::try_from(fence).map_err(|_| corrupt("fence", fence.to_string()))?;
            permits.push(ClusterSessionPermitRow {
                session_id,
                peripheral_id,
                holder_device_id,
                fence,
                expires_at_ms,
            });
        }
        Ok(permits)
    }

    fn save_session_permit(&mut self, permit: &ClusterSessionPermitRow) -> Result<(), PortError> {
        let session_id = require_text(&permit.session_id, "session id")?;
        let peripheral_id = require_text(&permit.peripheral_id, "peripheral id")?;
        let holder_device_id = require_text(&permit.holder_device_id, "holder device id")?;
        let fence = fence_to_i64(permit.fence, "permit")?;
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "INSERT INTO cluster_session_permits \
               (session_id, peripheral_id, holder_device_id, fence, expires_at_ms) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT(session_id, peripheral_id) DO UPDATE SET \
               holder_device_id = excluded.holder_device_id, \
               fence = excluded.fence, \
               expires_at_ms = excluded.expires_at_ms",
            params![
                session_id,
                peripheral_id,
                holder_device_id,
                fence,
                permit.expires_at_ms,
            ],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn remove_session_permit(
        &mut self,
        session_id: &str,
        peripheral_id: &str,
    ) -> Result<(), PortError> {
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute(
            "DELETE FROM cluster_session_permits WHERE session_id = ?1 AND peripheral_id = ?2",
            params![session_id, peripheral_id],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }

    fn clear_cluster_session(&mut self) -> Result<(), PortError> {
        let tx = self.write_tx().map_err(db_error)?;
        tx.execute("DELETE FROM cluster_session_permits", [])
            .map_err(db_error)?;
        tx.execute("DELETE FROM cluster_session_members", [])
            .map_err(db_error)?;
        tx.execute("DELETE FROM cluster_session_meta", [])
            .map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(())
    }
}
