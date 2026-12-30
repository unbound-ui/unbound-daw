pub mod arbiter;
pub mod serialize;
pub mod types;

#[cfg(test)]
mod tests;

pub use arbiter::{
    arbitrate_ifb_channels, evaluate_ifb_tally_alerts, export_ifb_routing_csv,
    register_ifb_channel, update_studio_tally,
};
pub use serialize::{compute_ifb_checksum, deserialize_ifb_policy, serialize_ifb_policy};
pub use types::{
    IFB_TALLY_SCHEMA_KEY, IFB_TALLY_SCHEMA_VERSION, IfbAlertSeverity, IfbArbitrationDecision,
    IfbChannelConfig, IfbInterruptSource, IfbPolicyError, IfbTallyAlert, IfbTallyPolicyPlan,
    InterlockPolicyKind, InterruptPriority, MAX_DUCK_DB_X10, MAX_IFB_CHANNELS, MIN_DUCK_DB_X10,
    StudioTallyState,
};
