mod band_layout;
mod lpc_verifier;
mod preset_bank;
mod transfer_predictor;

#[cfg(test)]
mod tests;

pub use band_layout::{bark_to_hz, compute_band_layout, erb_to_hz, hz_to_bark, hz_to_erb};
pub use lpc_verifier::{estimate_formant_peaks, solve_levinson_durbin_lpc};
pub use preset_bank::{
    COMMERCIAL_VOCODER_PRESETS, commercial_vocoder_presets, find_vocoder_preset_by_id,
    vocoder_presets_by_category,
};
pub use transfer_predictor::predict_formant_band_mapping;

pub const PLANNER_MAX_BANDS: usize = 32;
pub const PLANNER_MAX_LPC_ORDER: usize = 16;
pub const PLANNER_ENVELOPE_BINS: usize = 64;
pub const COMMERCIAL_VOCODER_PRESET_COUNT: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerBandScale {
    AnalogLog,
    BarkPerceptual,
    ErbModern,
}

impl PlannerBandScale {
    pub const ALL: [Self; 3] = [Self::AnalogLog, Self::BarkPerceptual, Self::ErbModern];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerEngineMode {
    AnalogFilterBank,
    ModernErbBank,
    LpcTalkbox,
    SpectralCrossSynth,
}

impl PlannerEngineMode {
    pub const ALL: [Self; 4] = [
        Self::AnalogFilterBank,
        Self::ModernErbBank,
        Self::LpcTalkbox,
        Self::SpectralCrossSynth,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerCarrierKind {
    PolySaw,
    PolyPulsePwm,
    SuperSaw,
    ChoirNoise,
    ExternalSidechain,
}

impl PlannerCarrierKind {
    pub const ALL: [Self; 5] = [
        Self::PolySaw,
        Self::PolyPulsePwm,
        Self::SuperSaw,
        Self::ChoirNoise,
        Self::ExternalSidechain,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VocoderPresetCategory {
    VintageVocoder,
    FunkTalkbox,
    ModernElectronic,
    CinematicRobot,
    ChoirPad,
    RhythmicCrossSynth,
}

impl VocoderPresetCategory {
    pub const ALL: [Self; 6] = [
        Self::VintageVocoder,
        Self::FunkTalkbox,
        Self::ModernElectronic,
        Self::CinematicRobot,
        Self::ChoirPad,
        Self::RhythmicCrossSynth,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandFilterSpec {
    pub index: u8,
    pub center_hz: f64,
    pub low_edge_hz: f64,
    pub high_edge_hz: f64,
    pub bandwidth_hz: f64,
    pub q_factor: f64,
}

impl BandFilterSpec {
    pub const ZERO: Self = Self {
        index: 0,
        center_hz: 0.0,
        low_edge_hz: 0.0,
        high_edge_hz: 0.0,
        bandwidth_hz: 0.0,
        q_factor: 0.0,
    };
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterBankPlan {
    pub active_bands: usize,
    pub sample_rate_hz: f64,
    pub scale: PlannerBandScale,
    pub bands: [BandFilterSpec; PLANNER_MAX_BANDS],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LpcStabilityReport {
    pub order: usize,
    pub a_coeffs: [f64; PLANNER_MAX_LPC_ORDER + 1],
    pub reflection_k: [f64; PLANNER_MAX_LPC_ORDER],
    pub prediction_gain: f64,
    pub max_abs_reflection: f64,
    pub is_strictly_stable: bool,
    pub formant_peaks_hz: [f32; 4],
    pub spectral_envelope_db: [f32; PLANNER_ENVELOPE_BINS],
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommercialVocoderPreset {
    pub id: u16,
    pub name_zh: &'static str,
    pub category: VocoderPresetCategory,
    pub summary_zh: &'static str,
    pub mode: PlannerEngineMode,
    pub band_count: u8,
    pub scale: PlannerBandScale,
    pub carrier: PlannerCarrierKind,
    pub min_hz: f32,
    pub max_hz: f32,
    pub env_attack_ms: f32,
    pub env_release_ms: f32,
    pub formant_shift_semitones: f32,
    pub bandwidth_scale: f32,
    pub lpc_order: u8,
    pub sibilance_mode_index: u8,
    pub sibilance_sensitivity: f32,
    pub dry_wet_mix: f32,
}
