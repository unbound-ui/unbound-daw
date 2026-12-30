mod failover;
mod fleet;
mod types;

#[cfg(test)]
mod tests;

pub use failover::{
    compute_fleet_checksum, deploy_backup_frequency, deserialize_rf_receiver_fleet,
    serialize_rf_receiver_fleet,
};
pub use fleet::{
    evaluate_fleet_alerts, export_cue_sheet_csv, register_receiver_slot, update_slot_telemetry,
};
pub use types::{
    AntennaBranch, BackupFrequencyPoolEntry, FailoverEventRecord, FleetAlert, FleetAlertKind,
    FleetAlertSeverity, RF_FLEET_SCHEMA_KEY, RF_FLEET_SCHEMA_VERSION, ReceiverChannelSlot,
    ReceiverTelemetry, RfFleetError, RfReceiverFleet,
};
