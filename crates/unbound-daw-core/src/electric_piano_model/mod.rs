mod persistence;
mod types;
mod validation;

#[cfg(test)]
mod tests;

pub const EPNO_SCHEMA_VERSION: u32 = 1;
pub const EPNO_EXTRA_FIELD_KEY: &str = "electric_piano_studio_v1";
pub const EPNO_KEY_COUNT: usize = 88;
pub const EPNO_MAX_POLYPHONY: usize = 32;

pub use types::{
    AbSlot, ElectricPianoEngineState, ElectricPianoModelError, ElectricPianoModelKind,
    ElectricPianoStudioState, HammerActionConfig, PersistedElectricPianoEnvelope,
    PickupGeometryConfig, PickupSwitchMode, PreampTremoloConfig, TremoloMode,
};
