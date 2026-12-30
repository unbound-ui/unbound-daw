pub mod error;
pub mod failover_fsm;
pub mod persistence;
pub mod topology;
pub mod watchdog;

#[cfg(test)]
mod tests;

pub const HARDWARE_REDUNDANCY_FAILOVER_EXT_KEY: &str = "hardware_redundancy_failover_v1";
pub const HARDWARE_REDUNDANCY_SCHEMA_VERSION: u16 = 1;
pub const MAX_AUDIT_LOG_EVENTS: usize = 256;

pub use error::RedundancyError;
pub use failover_fsm::{
    FailoverAuditEvent, FailoverDecision, compare_primary_authority, pick_preferred_primary,
    push_audit_event, remaining_cooldown_ms, select_standby_candidate,
};
pub use persistence::{
    decode_redundancy_json, encode_redundancy_json, load_hardware_redundancy,
    remove_hardware_redundancy, save_hardware_redundancy,
};
pub use topology::{
    FailoverMode, FailoverReason, NodeHealthStatus, NodeHeartbeat, NodeRole, NodeRuntimeState,
    RedundancyConfig, RedundancyNodeSpec, WatchdogPolicy,
};
pub use watchdog::RedundancyWatchdog;
