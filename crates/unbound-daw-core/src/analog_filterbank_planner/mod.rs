pub const PLANNER_RESPONSE_BINS: usize = 128;
pub const PLANNER_MOD_PREVIEW_POINTS: usize = 64;
pub const PLANNER_NODE_COUNT: usize = 4;
pub const PLANNER_STEP_COUNT: usize = 16;
pub const COMMERCIAL_ANAFILT_PRESET_COUNT: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerCircuitModel {
    MoogLadder24,
    Ms20SallenKey,
    SemStateVariable,
    DiodeLadder303,
    TripleFormantVowel,
}

impl PlannerCircuitModel {
    pub const ALL: [Self; 5] = [
        Self::MoogLadder24,
        Self::Ms20SallenKey,
        Self::SemStateVariable,
        Self::DiodeLadder303,
        Self::TripleFormantVowel,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerResponseMode {
    LowPass,
    HighPass,
    BandPass,
    Notch,
}

impl PlannerResponseMode {
    pub const ALL: [Self; 4] = [Self::LowPass, Self::HighPass, Self::BandPass, Self::Notch];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerRoutingTopology {
    Serial,
    Parallel,
    DualStereoSplit,
    MidSideMatrix,
}

impl PlannerRoutingTopology {
    pub const ALL: [Self; 4] = [
        Self::Serial,
        Self::Parallel,
        Self::DualStereoSplit,
        Self::MidSideMatrix,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlannerLfoWaveform {
    Sine,
    Triangle,
    Sawtooth,
    Square,
    SampleHold,
}

impl PlannerLfoWaveform {
    pub const ALL: [Self; 5] = [
        Self::Sine,
        Self::Triangle,
        Self::Sawtooth,
        Self::Square,
        Self::SampleHold,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnalogFilterPresetCategory {
    ClassicLadder,
    AcidResonance,
    VowelFormant,
    FunkAutoWah,
    StepPulseSeq,
    StereoMidSide,
}

impl AnalogFilterPresetCategory {
    pub const ALL: [Self; 6] = [
        Self::ClassicLadder,
        Self::AcidResonance,
        Self::VowelFormant,
        Self::FunkAutoWah,
        Self::StepPulseSeq,
        Self::StereoMidSide,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlannerFilterNode {
    pub enabled: bool,
    pub circuit: PlannerCircuitModel,
    pub response: PlannerResponseMode,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub sem_morph: f64,
    pub vowel_morph: f64,
    pub gain_db: f64,
}

impl PlannerFilterNode {
    pub const fn bypassed() -> Self {
        Self {
            enabled: false,
            circuit: PlannerCircuitModel::SemStateVariable,
            response: PlannerResponseMode::LowPass,
            cutoff_hz: 1_000.0,
            resonance: 0.0,
            sem_morph: 0.0,
            vowel_morph: 0.0,
            gain_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VowelFormantTriplet {
    pub f1_hz: f64,
    pub f2_hz: f64,
    pub f3_hz: f64,
    pub q1: f64,
    pub q2: f64,
    pub q3: f64,
    pub gain_db: [f64; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterbankResponsePlan {
    pub sample_rate_hz: f64,
    pub freqs_hz: [f32; PLANNER_RESPONSE_BINS],
    pub combined_mag_db: [f32; PLANNER_RESPONSE_BINS],
    pub combined_phase_rad: [f32; PLANNER_RESPONSE_BINS],
    pub node_mag_db: [[f32; PLANNER_RESPONSE_BINS]; PLANNER_NODE_COUNT],
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommercialAnalogFilterPreset {
    pub id: u16,
    pub name_zh: &'static str,
    pub category: AnalogFilterPresetCategory,
    pub summary_zh: &'static str,
    pub routing: PlannerRoutingTopology,
    pub primary_circuit: PlannerCircuitModel,
    pub primary_response: PlannerResponseMode,
    pub cutoff_hz: f32,
    pub resonance: f32,
    pub drive_db: f32,
    pub feedback_amount: f32,
    pub vowel_morph: f32,
    pub env_depth: f32,
    pub lfo_waveform: PlannerLfoWaveform,
    pub lfo_rate_hz: f32,
    pub lfo_depth: f32,
    pub step_enabled: bool,
    pub step_depth: f32,
    pub steps: [f32; PLANNER_STEP_COUNT],
    pub dry_wet_mix: f32,
}

mod formant_vowel;
mod mod_predictor;
mod preset_bank;
mod response_solver;

pub use formant_vowel::evaluate_vowel_formants;
pub use mod_predictor::predict_modulation_preview_64;
pub use preset_bank::{
    COMMERCIAL_ANAFILT_PRESETS, analog_filter_presets_by_category,
    commercial_analog_filter_presets, find_analog_filter_preset_by_id,
};
pub use response_solver::evaluate_filterbank_response_128;

#[cfg(test)]
mod tests;
