mod failover;
mod matrix;
mod types;

pub use failover::{
    choose_active_leg, evaluate_recovery_hold_elapsed, health_of_leg, is_hitless_ready,
};
pub use matrix::AoipRoutingMatrix;
pub use types::{
    AOIP_ROUTING_SCHEMA_VERSION, AoipRoutingError, ChannelKey, CrosspointState, DscpClass,
    FailoverPolicy, LinkHealth, LinkLeg, MAX_GAIN_CENTIDB, MAX_MATRIX_ENDPOINTS, MAX_ROOMS,
    MIN_GAIN_CENTIDB, NodeId, PtpDomainStatus, PtpLockState, RoomId, RoomNode, RoutingSnapshot,
    SnapshotId,
};

#[cfg(test)]
mod tests;
