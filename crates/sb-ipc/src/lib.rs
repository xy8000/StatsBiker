//! The UI ↔ shell contract.
//!
//! The web UI is a view over commands; it never sees a domain type, a port or a
//! device. This crate is the one place where a ride becomes JSON, which is what
//! keeps `serde` out of `sb-domain` and `sb-ports` (ADR-0004) while still
//! giving the UI something to render.
//!
//! Field names are camelCase because that is what the TypeScript side reads;
//! the mapping is explicit rather than a global rename so a wire change is a
//! compile error here, not a silent one in the UI.

#![forbid(unsafe_code)]

pub mod athlete_settings;
pub mod backup;
pub mod cluster;
pub mod common;
pub mod connection_log_export;
pub mod data_actions;
pub mod device_readings;
pub mod devices;
pub mod diagnostics;
pub mod history;
pub mod home;
pub mod live_readout;
pub mod ride_detail;
pub mod schema;
pub mod setup;
pub mod short_ride_end;
pub mod summary;
pub mod sync_audit_export;
pub mod sync_core;
pub mod sync_upload;
pub mod workout_library;

pub use athlete_settings::*;
pub use backup::*;
pub use cluster::{
    ClusterHlcDto, ClusterPairedPeerDto, ClusterPairingDto, ClusterPairingOutcomeDto,
    ClusterPeerDto, ClusterRefusedPeerDto, ClusterReplicationDto, ClusterRideDesiredDto,
    ClusterRideDto, ClusterRideMetricsDto, ClusterRideSampleDto, ClusterSessionDto,
    ClusterSessionKnownDto, ClusterSessionLeaseDto, ClusterSessionMemberDto,
    ClusterSessionNoticeDto, ClusterSessionPermitDto, ClusterSessionQuorumDto, ClusterStateDto,
    ClusterThisDeviceDto, cluster_ride_dto, cluster_session_dto, cluster_state_dto,
    mirror_session_dto,
};
pub use common::*;
pub use connection_log_export::*;
pub use data_actions::*;
pub use device_readings::*;
pub use devices::*;
pub use diagnostics::*;
pub use history::*;
pub use home::*;
pub use live_readout::*;
pub use ride_detail::*;
pub use schema::*;
pub use setup::*;
pub use short_ride_end::*;
pub use summary::*;
pub use sync_audit_export::*;
pub use sync_core::*;
pub use sync_upload::*;
pub use workout_library::*;

pub mod ts;
