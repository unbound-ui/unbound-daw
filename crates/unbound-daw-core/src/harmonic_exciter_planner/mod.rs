pub mod adaa_math;
pub mod lut_verifier;
pub mod preset_bank;
pub mod thd_planner;

#[cfg(test)]
mod tests;

pub use adaa_math::{
    ADAA1_SINGULARITY_EPS, ADAA2_SINGULARITY_EPS, adaa1_step, adaa2_step, eval_topology,
};
pub use lut_verifier::{
    ADAA_CENTRAL_DIFF_STEP, ADAA_VERIFICATION_MAX_X, ADAA_VERIFICATION_MIN_X,
    ADAA_VERIFICATION_POINT_COUNT, ADAA_VERIFICATION_TOLERANCE, AdaaVerificationReport,
    build_adaa_verification_table, verify_adaa_antiderivatives,
};
pub use preset_bank::{commercial_preset_bank, find_preset_by_id, presets_by_category};
pub use thd_planner::{THD_DFT_SAMPLE_COUNT, predict_thd_and_transfer};

pub const HARMONIC_ORDER_COUNT: usize = 16;
pub const TRANSFER_CURVE_POINTS: usize = 129;
pub const COMMERCIAL_PRESET_COUNT: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerTopology {
    Triode,
    Pentode,
    Jfet,
    Transformer,
    Wavefolder,
    Bitcrusher,
}

impl PlannerTopology {
    pub const ALL: [Self; 6] = [
        Self::Triode,
        Self::Pentode,
        Self::Jfet,
        Self::Transformer,
        Self::Wavefolder,
        Self::Bitcrusher,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PresetCategory {
    Mastering,
    Vocal,
    Drums,
    Bass,
    MixBus,
    Creative,
}

impl PresetCategory {
    pub const ALL: [Self; 6] = [
        Self::Mastering,
        Self::Vocal,
        Self::Drums,
        Self::Bass,
        Self::MixBus,
        Self::Creative,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaaVerificationEntry {
    pub x: f64,
    pub f_x: f64,
    pub f1_x: f64,
    pub f2_x: f64,
    pub df_dx: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThdPredictionReport {
    pub harmonic_db: [f32; HARMONIC_ORDER_COUNT],
    pub even_thd_pct: f32,
    pub odd_thd_pct: f32,
    pub total_thd_pct: f32,
    pub crest_factor_delta_db: f32,
    pub transfer_curve_y: [f32; TRANSFER_CURVE_POINTS],
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommercialSaturatorPreset {
    pub id: u16,
    pub name_zh: &'static str,
    pub category: PresetCategory,
    pub summary_zh: &'static str,
    pub split_hz: [f32; 3],
    pub linear_phase: bool,
    pub auto_level_comp: bool,
    pub band_topologies: [PlannerTopology; 4],
    pub band_drive_db: [f32; 4],
    pub band_bias_dc: [f32; 4],
    pub band_dynamics_depth: [f32; 4],
    pub band_ms_ratio: [f32; 4],
    pub band_mix: [f32; 4],
}
