mod engine;
mod formant_vowel_dsp;
mod modulators;
#[cfg(test)]
mod tests;
mod zdf_circuits;

pub use engine::AnalogFilterbankDsp;

pub const DSP_FILTER_NODE_COUNT: usize = 4;
pub const DSP_STEP_COUNT: usize = 16;
pub const DSP_RESPONSE_BINS: usize = 128;
pub const DENORMAL_FLUSH_LIMIT: f64 = 1e-24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspFilterCircuit {
    MoogLadder24,
    Ms20SallenKey,
    SemStateVariable,
    DiodeLadder303,
    TripleFormantVowel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspFilterResponse {
    LowPass,
    HighPass,
    BandPass,
    Notch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspFilterRouting {
    Serial,
    Parallel,
    DualStereoSplit,
    MidSideMatrix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspLfoWaveform {
    Sine,
    Triangle,
    Sawtooth,
    Square,
    SampleHold,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DspFilterNodeParams {
    pub enabled: bool,
    pub circuit: DspFilterCircuit,
    pub response: DspFilterResponse,
    pub cutoff_hz: f32,
    pub resonance: f32,
    pub drive_db: f32,
    pub sem_morph: f32,
    pub vowel_morph: f32,
    pub pan: f32,
    pub gain_db: f32,
    pub env_mod_depth: f32,
    pub lfo_mod_depth: f32,
    pub step_mod_depth: f32,
}

impl Default for DspFilterNodeParams {
    fn default() -> Self {
        Self {
            enabled: true,
            circuit: DspFilterCircuit::MoogLadder24,
            response: DspFilterResponse::LowPass,
            cutoff_hz: 1_200.0,
            resonance: 0.2,
            drive_db: 0.0,
            sem_morph: 0.0,
            vowel_morph: 0.0,
            pan: 0.0,
            gain_db: 0.0,
            env_mod_depth: 0.0,
            lfo_mod_depth: 0.0,
            step_mod_depth: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DspFilterbankParams {
    pub routing: DspFilterRouting,
    pub nodes: [DspFilterNodeParams; DSP_FILTER_NODE_COUNT],
    pub feedback_amount: f32,
    pub input_gain_db: f32,
    pub output_trim_db: f32,
    pub dry_wet_mix: f32,
    pub env_enabled: bool,
    pub env_attack_ms: f32,
    pub env_release_ms: f32,
    pub env_sensitivity: f32,
    pub env_hp_hz: f32,
    pub lfo_enabled: bool,
    pub lfo_waveform: DspLfoWaveform,
    pub lfo_rate_hz: f32,
    pub lfo_stereo_phase_deg: f32,
    pub step_enabled: bool,
    pub step_active_count: u8,
    pub step_rate_hz: f32,
    pub step_glide_ms: f32,
    pub step_swing: f32,
    pub steps: [f32; DSP_STEP_COUNT],
}

impl Default for DspFilterbankParams {
    fn default() -> Self {
        Self {
            routing: DspFilterRouting::Serial,
            nodes: [DspFilterNodeParams::default(); DSP_FILTER_NODE_COUNT],
            feedback_amount: 0.0,
            input_gain_db: 0.0,
            output_trim_db: 0.0,
            dry_wet_mix: 1.0,
            env_enabled: false,
            env_attack_ms: 5.0,
            env_release_ms: 120.0,
            env_sensitivity: 1.0,
            env_hp_hz: 80.0,
            lfo_enabled: false,
            lfo_waveform: DspLfoWaveform::Sine,
            lfo_rate_hz: 1.0,
            lfo_stereo_phase_deg: 90.0,
            step_enabled: false,
            step_active_count: DSP_STEP_COUNT as u8,
            step_rate_hz: 4.0,
            step_glide_ms: 10.0,
            step_swing: 0.0,
            steps: [0.0; DSP_STEP_COUNT],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalogFilterMeterSnapshot {
    pub response_curve_db: [f32; DSP_RESPONSE_BINS],
    pub node_effective_cutoff_hz: [f32; DSP_FILTER_NODE_COUNT],
    pub node_effective_resonance: [f32; DSP_FILTER_NODE_COUNT],
    pub envelope_level: f32,
    pub lfo_value_l: f32,
    pub lfo_value_r: f32,
    pub active_step: u8,
    pub step_mod_value: f32,
    pub input_peak_l: f32,
    pub input_peak_r: f32,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
}

impl Default for AnalogFilterMeterSnapshot {
    fn default() -> Self {
        Self {
            response_curve_db: [0.0; DSP_RESPONSE_BINS],
            node_effective_cutoff_hz: [1_200.0; DSP_FILTER_NODE_COUNT],
            node_effective_resonance: [0.2; DSP_FILTER_NODE_COUNT],
            envelope_level: 0.0,
            lfo_value_l: 0.0,
            lfo_value_r: 0.0,
            active_step: 0,
            step_mod_value: 0.0,
            input_peak_l: 0.0,
            input_peak_r: 0.0,
            output_peak_l: 0.0,
            output_peak_r: 0.0,
        }
    }
}

pub(crate) fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLUSH_LIMIT {
        0.0
    } else {
        value
    }
}

pub(crate) fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < 1e-24_f32 {
        0.0
    } else {
        value
    }
}

pub(crate) fn db_to_linear(db: f64) -> f64 {
    let clamped = if db.is_finite() {
        db.clamp(-96.0, 36.0)
    } else {
        0.0
    };
    10.0_f64.powf(clamped * 0.05)
}

pub(crate) fn clamp_sample_rate(sample_rate_hz: f32) -> f64 {
    let sr = f64::from(sample_rate_hz);
    if sr.is_finite() {
        sr.clamp(8_000.0, 384_000.0)
    } else {
        48_000.0
    }
}

pub(crate) fn clamp_cutoff_hz(cutoff_hz: f64, sample_rate: f64) -> f64 {
    let sr = if sample_rate.is_finite() {
        sample_rate.clamp(8_000.0, 384_000.0)
    } else {
        48_000.0
    };
    let max_hz = (sr * 0.45).min(20_000.0);
    let freq = if cutoff_hz.is_finite() {
        cutoff_hz
    } else {
        1_000.0
    };
    freq.clamp(20.0, max_hz)
}
