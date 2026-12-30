//! The in-memory cluster-session store double (Cluster-Session plan §5;
//! CS-03): the session restart cache without SQLite, for the use-case and
//! runtime tests.

use std::sync::Mutex;

use sb_ports::{
    ClusterSessionMemberRow, ClusterSessionMeta, ClusterSessionPermitRow, ClusterSessionStorePort,
    PortError,
};

#[derive(Debug, Default)]
struct SessionRows {
    meta: Option<ClusterSessionMeta>,
    members: Vec<ClusterSessionMemberRow>,
    permits: Vec<ClusterSessionPermitRow>,
}

/// The deterministic [`ClusterSessionStorePort`] double: one meta row, a
/// roster and permit rows, with the same replace and upsert semantics as the
/// SQLite adapter.
#[derive(Debug, Default)]
pub struct InMemoryClusterSessionStore {
    rows: Mutex<SessionRows>,
}

impl InMemoryClusterSessionStore {
    /// A store with no session recorded (the fresh install).
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, SessionRows>, PortError> {
        self.rows
            .lock()
            .map_err(|_| PortError::Store("in-memory session store: poisoned lock".to_string()))
    }
}

impl ClusterSessionStorePort for InMemoryClusterSessionStore {
    fn session_meta(&self) -> Result<Option<ClusterSessionMeta>, PortError> {
        Ok(self.lock()?.meta.clone())
    }

    fn save_session_meta(&mut self, meta: &ClusterSessionMeta) -> Result<(), PortError> {
        self.lock()?.meta = Some(meta.clone());
        Ok(())
    }

    fn session_members(&self, session_id: &str) -> Result<Vec<ClusterSessionMemberRow>, PortError> {
        let rows = self.lock()?;
        let mut members: Vec<ClusterSessionMemberRow> = rows
            .members
            .iter()
            .filter(|row| row.session_id == session_id)
            .cloned()
            .collect();
        members.sort_by(|a, b| a.device_id.cmp(&b.device_id));
        Ok(members)
    }

    fn replace_session_members(
        &mut self,
        session_id: &str,
        members: &[ClusterSessionMemberRow],
    ) -> Result<(), PortError> {
        let mut rows = self.lock()?;
        rows.members.retain(|row| row.session_id != session_id);
        for member in members {
            if member.session_id != session_id {
                return Err(PortError::Store(format!(
                    "in-memory session store: member row names session {:?} instead of {session_id:?}",
                    member.session_id
                )));
            }
            rows.members.push(member.clone());
        }
        Ok(())
    }

    fn session_permits(&self, session_id: &str) -> Result<Vec<ClusterSessionPermitRow>, PortError> {
        let rows = self.lock()?;
        let mut permits: Vec<ClusterSessionPermitRow> = rows
            .permits
            .iter()
            .filter(|row| row.session_id == session_id)
            .cloned()
            .collect();
        permits.sort_by(|a, b| a.peripheral_id.cmp(&b.peripheral_id));
        Ok(permits)
    }

    fn save_session_permit(&mut self, permit: &ClusterSessionPermitRow) -> Result<(), PortError> {
        let mut rows = self.lock()?;
        rows.permits.retain(|row| {
            !(row.session_id == permit.session_id && row.peripheral_id == permit.peripheral_id)
        });
        rows.permits.push(permit.clone());
        Ok(())
    }

    fn remove_session_permit(
        &mut self,
        session_id: &str,
        peripheral_id: &str,
    ) -> Result<(), PortError> {
        let mut rows = self.lock()?;
        rows.permits
            .retain(|row| !(row.session_id == session_id && row.peripheral_id == peripheral_id));
        Ok(())
    }

    fn clear_cluster_session(&mut self) -> Result<(), PortError> {
        let mut rows = self.lock()?;
        rows.meta = None;
        rows.members.clear();
        rows.permits.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sb_domain::{Presence, SessionRole};
    use sb_ports::{ClusterPlatform, SessionMemberRole, SessionPhase};

    fn meta() -> ClusterSessionMeta {
        ClusterSessionMeta {
            session_id: "b41c0d5e6f7a8b9c0d1e2f3a4b5c6d7e".to_string(),
            ride_id: None,
            self_role: SessionRole::Main,
            session_fence: 7,
            state: SessionPhase::Pre,
            started_at_ms: 1_000,
            updated_at_ms: 1_000,
        }
    }

    fn member(device_id: &str) -> ClusterSessionMemberRow {
        ClusterSessionMemberRow {
            session_id: meta().session_id,
            device_id: device_id.to_string(),
            name: "LP-XPS 15".to_string(),
            platform: ClusterPlatform::Laptop,
            role: SessionMemberRole::Main,
            presence: Presence::Current,
            updated_at_ms: 1_000,
        }
    }

    #[test]
    fn the_double_upserts_members_and_permits_and_clears_the_session() {
        let mut store = InMemoryClusterSessionStore::new();
        assert_eq!(store.session_meta().unwrap(), None);
        store.save_session_meta(&meta()).unwrap();
        assert_eq!(store.session_meta().unwrap(), Some(meta()));
        store
            .replace_session_members(&meta().session_id, &[member("b"), member("a")])
            .unwrap();
        let members = store.session_members(&meta().session_id).unwrap();
        assert_eq!(
            members
                .iter()
                .map(|row| row.device_id.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b"]
        );
        // Replacing removes the previous roster of that session only.
        store
            .replace_session_members(&meta().session_id, &[member("c")])
            .unwrap();
        assert_eq!(store.session_members(&meta().session_id).unwrap().len(), 1);
        store
            .save_session_permit(&ClusterSessionPermitRow {
                session_id: meta().session_id,
                peripheral_id: "trainer".to_string(),
                holder_device_id: "a".to_string(),
                fence: 7,
                expires_at_ms: 4_000,
            })
            .unwrap();
        assert_eq!(store.session_permits(&meta().session_id).unwrap().len(), 1);
        store
            .remove_session_permit(&meta().session_id, "trainer")
            .unwrap();
        assert!(
            store
                .session_permits(&meta().session_id)
                .unwrap()
                .is_empty()
        );
        store
            .save_session_permit(&ClusterSessionPermitRow {
                session_id: meta().session_id,
                peripheral_id: "trainer".to_string(),
                holder_device_id: "a".to_string(),
                fence: 7,
                expires_at_ms: 4_000,
            })
            .unwrap();
        store.clear_cluster_session().unwrap();
        assert_eq!(store.session_meta().unwrap(), None);
        assert!(
            store
                .session_members(&meta().session_id)
                .unwrap()
                .is_empty()
        );
        assert!(
            store
                .session_permits(&meta().session_id)
                .unwrap()
                .is_empty()
        );
        // Replacing with a row of another session is loud.
        assert!(
            store
                .replace_session_members("other", &[member("a")])
                .is_err()
        );
    }
}
