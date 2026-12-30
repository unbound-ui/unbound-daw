mod modal_table;
mod pickup_curve;
mod preset_bank;

#[cfg(test)]
mod tests;

pub use modal_table::build_key_modal_table;
pub use pickup_curve::{
    evaluate_pickup_dipole, evaluate_pickup_transfer, evaluate_velocity_curve_32,
};
pub use preset_bank::{commercial_epno_presets, find_preset_by_id};

pub const EPNO_PLANNER_KEY_COUNT: usize = 88;
pub const EPNO_PICKUP_CURVE_POINTS: usize = 64;
pub const EPNO_HARMONIC_COUNT: usize = 8;
pub const EPNO_VELOCITY_CURVE_POINTS: usize = 32;
pub const EPNO_COMMERCIAL_PRESET_COUNT: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerEpnoModel {
    Stage1973Tine,
    MarkI1978Bark,
    Reed200AClassic,
    ClavinetD6Funk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerPickupSwitch {
    FullPass,
    LowCut,
    MidScoop,
    BrightBoost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerTremoloMode {
    Off,
    MonoBiasTremolo,
    StereoAutoPan,
    HarmonicTremolo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EpnoPresetCategory {
    ClassicStage,
    SoulFunk,
    NeonAmbient,
    ClavPluck,
    RockDrive,
    ModernStudio,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyModalSpec {
    pub midi_note: u8,
    pub fundamental_hz: f32,
    pub bell_ratio: f32,
    pub fundamental_decay_sec: f32,
    pub bell_decay_sec: f32,
    pub railsback_cents: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PickupTransferProfile {
    pub curve_64: [f32; EPNO_PICKUP_CURVE_POINTS],
    pub harmonic_amplitudes_8: [f32; EPNO_HARMONIC_COUNT],
    pub even_odd_ratio: f32,
    pub bark_index: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EpnoCommercialPreset {
    pub id: u16,
    pub name_zh: &'static str,
    pub category: EpnoPresetCategory,
    pub category_zh: &'static str,
    pub model: PlannerEpnoModel,
    pub horizontal_offset: f32,
    pub vertical_distance: f32,
    pub pickup_bias: f32,
    pub switch_mode: PlannerPickupSwitch,
    pub hammer_hardness: f32,
    pub bell_mix: f32,
    pub damper_noise_level: f32,
    pub drive_db: f32,
    pub bass_db: f32,
    pub treble_db: f32,
    pub tremolo_mode: PlannerTremoloMode,
    pub tremolo_rate_hz: f32,
    pub tremolo_depth: f32,
}
