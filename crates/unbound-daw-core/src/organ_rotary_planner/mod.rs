mod crossover_curve;
mod preset_bank;
mod rotary_physics;
mod tonewheel_table;

#[cfg(test)]
mod tests;

pub use crossover_curve::evaluate_tube_crossover_curves;
pub use preset_bank::commercial_organ_presets;
pub use rotary_physics::predict_rotary_kinematics;
pub use tonewheel_table::{compute_tonewheel_table, map_key_drawbar_wheels};

pub const PLANNER_TONEWHEEL_COUNT: usize = 91;
pub const PLANNER_DRAWBAR_COUNT: usize = 9;
pub const PLANNER_CURVE_POINTS: usize = 64;
pub const PLANNER_KINEMATICS_STEPS: usize = 64;
pub const COMMERCIAL_ORGAN_PRESET_COUNT: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerTonewheelTemperament {
    VintageGearRatio,
    ModernEqual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerRotarySpeed {
    BrakeStop,
    ChoraleSlow,
    TremoloFast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerScannerMode {
    Off,
    Vibrato1,
    Vibrato2,
    Vibrato3,
    Chorus1,
    Chorus2,
    Chorus3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrganPresetCategory {
    JazzSoul,
    RockOverdrive,
    GospelChurch,
    ReggaeFunk,
    VintagePsychedelic,
    ModernPad,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TonewheelSpec {
    pub wheel_index: u8,
    pub nominal_midi_note: u8,
    pub frequency_hz: f64,
    pub cents_offset_from_equal: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawbarWheelMapping {
    pub drawbar_index: u8,
    pub semitone_offset: i8,
    pub wheel_index: u8,
    pub folded_back: bool,
    pub harmonic_gain: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotaryKinematicsPoint {
    pub time_sec: f32,
    pub horn_rpm: f32,
    pub drum_rpm: f32,
    pub horn_doppler_cents_peak: f32,
    pub drum_doppler_cents_peak: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RotaryKinematicsPlan {
    pub target_speed: PlannerRotarySpeed,
    pub horn_max_doppler_cents: f32,
    pub drum_max_doppler_cents: f32,
    pub points: [RotaryKinematicsPoint; PLANNER_KINEMATICS_STEPS],
}

#[derive(Debug, Clone, PartialEq)]
pub struct TubeCrossoverCurves {
    pub transfer_in: [f32; PLANNER_CURVE_POINTS],
    pub transfer_out: [f32; PLANNER_CURVE_POINTS],
    pub freq_hz: [f32; PLANNER_CURVE_POINTS],
    pub horn_hp_db: [f32; PLANNER_CURVE_POINTS],
    pub drum_lp_db: [f32; PLANNER_CURVE_POINTS],
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommercialOrganPreset {
    pub id: u16,
    pub name_zh: &'static str,
    pub category: OrganPresetCategory,
    pub summary_zh: &'static str,
    pub temperament: PlannerTonewheelTemperament,
    pub upper_drawbars: [u8; PLANNER_DRAWBAR_COUNT],
    pub lower_drawbars: [u8; PLANNER_DRAWBAR_COUNT],
    pub pedal_drawbars: [u8; 2],
    pub percussion_enabled: bool,
    pub percussion_third: bool,
    pub percussion_fast: bool,
    pub percussion_soft: bool,
    pub scanner_mode: PlannerScannerMode,
    pub rotary_speed: PlannerRotarySpeed,
    pub key_click_level: f32,
    pub tonewheel_leakage: f32,
    pub tube_drive_db: f32,
    pub mic_angle_deg: f32,
    pub wet_mix: f32,
}
