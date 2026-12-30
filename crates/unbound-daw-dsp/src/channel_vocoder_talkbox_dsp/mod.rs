mod carrier_synth;
mod engine;
mod lpc_talkbox;
mod sibilance_guard;
mod svf_bank;

#[cfg(test)]
mod tests;

pub use engine::ChannelVocoderTalkboxDsp;

pub const VOCODER_DSP_MAX_BANDS: usize = 32;
pub const VOCODER_DSP_MAX_CARRIER_VOICES: usize = 8;
pub const VOCODER_DSP_LPC_ENVELOPE_BINS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspVocoderMode {
    AnalogFilterBank,
    ModernErbBank,
    LpcTalkbox,
    SpectralCrossSynth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspCarrierSource {
    PolySaw,
    PolyPulsePwm,
    SuperSaw,
    ChoirNoise,
    ExternalSidechain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspSibilanceMode {
    Off,
    NoiseInjection,
    HighPassDryBypass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DspVocoderParams {
    pub mode: DspVocoderMode,
    pub active_bands: usize,
    pub scale_mode: u8,
    pub min_hz: f32,
    pub max_hz: f32,
    pub env_attack_ms: f32,
    pub env_release_ms: f32,
    pub formant_shift_semitones: f32,
    pub bandwidth_scale: f32,
    pub freeze_enabled: bool,
    pub lpc_order: usize,
    pub sibilance_mode: DspSibilanceMode,
    pub sibilance_sensitivity: f32,
    pub sibilance_level_linear: f32,
    pub carrier_source: DspCarrierSource,
    pub carrier_octave_shift: i8,
    pub carrier_detune_cents: f32,
    pub carrier_pulse_width: f32,
    pub carrier_stereo_spread: f32,
    pub carrier_chord_hold: bool,
    pub carrier_level_linear: f32,
    pub band_gain_linear: [f32; VOCODER_DSP_MAX_BANDS],
    pub band_pan: [f32; VOCODER_DSP_MAX_BANDS],
    pub band_mute: [bool; VOCODER_DSP_MAX_BANDS],
    pub dry_wet_mix: f32,
    pub output_trim_linear: f32,
}

impl Default for DspVocoderParams {
    fn default() -> Self {
        Self {
            mode: DspVocoderMode::AnalogFilterBank,
            active_bands: 16,
            scale_mode: 0,
            min_hz: 80.0,
            max_hz: 12_000.0,
            env_attack_ms: 8.0,
            env_release_ms: 60.0,
            formant_shift_semitones: 0.0,
            bandwidth_scale: 1.0,
            freeze_enabled: false,
            lpc_order: 12,
            sibilance_mode: DspSibilanceMode::NoiseInjection,
            sibilance_sensitivity: 0.5,
            sibilance_level_linear: 0.35,
            carrier_source: DspCarrierSource::PolySaw,
            carrier_octave_shift: 0,
            carrier_detune_cents: 12.0,
            carrier_pulse_width: 0.5,
            carrier_stereo_spread: 0.5,
            carrier_chord_hold: false,
            carrier_level_linear: 0.8,
            band_gain_linear: [1.0; VOCODER_DSP_MAX_BANDS],
            band_pan: [0.0; VOCODER_DSP_MAX_BANDS],
            band_mute: [false; VOCODER_DSP_MAX_BANDS],
            dry_wet_mix: 1.0,
            output_trim_linear: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocoderMeterSnapshot {
    pub modulator_band_db: [f32; VOCODER_DSP_MAX_BANDS],
    pub carrier_band_db: [f32; VOCODER_DSP_MAX_BANDS],
    pub output_band_db: [f32; VOCODER_DSP_MAX_BANDS],
    pub lpc_envelope_db: [f32; VOCODER_DSP_LPC_ENVELOPE_BINS],
    pub formant_peaks_hz: [f32; 4],
    pub sibilance_activity: f32,
    pub active_carrier_voices: u8,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
}

impl Default for VocoderMeterSnapshot {
    fn default() -> Self {
        Self {
            modulator_band_db: [-120.0; VOCODER_DSP_MAX_BANDS],
            carrier_band_db: [-120.0; VOCODER_DSP_MAX_BANDS],
            output_band_db: [-120.0; VOCODER_DSP_MAX_BANDS],
            lpc_envelope_db: [-120.0; VOCODER_DSP_LPC_ENVELOPE_BINS],
            formant_peaks_hz: [0.0; 4],
            sibilance_activity: 0.0,
            active_carrier_voices: 0,
            output_peak_l: 0.0,
            output_peak_r: 0.0,
        }
    }
}

#[inline]
pub(crate) fn sanitize_f64(value: f64) -> f64 {
    if value.is_finite() {
        crate::smoother::flush_denormal(value)
    } else {
        0.0
    }
}

#[inline]
pub(crate) fn sanitize_f32_to_f64(value: f32) -> f64 {
    if value.is_finite() {
        crate::smoother::flush_denormal(f64::from(value))
    } else {
        0.0
    }
}

#[inline]
pub(crate) fn sanitize_f64_to_f32(value: f64) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let out = value as f32;
    if !out.is_finite() || out.abs() < 1.0e-30_f32 {
        0.0
    } else {
        out
    }
}

#[inline]
pub(crate) fn linear_to_db(value: f64) -> f32 {
    let clamped = if value.is_finite() && value > 1.0e-6 {
        value
    } else {
        1.0e-6
    };
    let db = 20.0 * clamped.log10();
    sanitize_f64_to_f32(db.clamp(-120.0, 12.0))
}

#[inline]
pub(crate) fn soft_limit(value: f64) -> f64 {
    let v = sanitize_f64(value);
    let abs_v = v.abs();
    if abs_v <= 0.9 {
        v
    } else {
        let sign = v.signum();
        sign * (0.9 + 0.6 * ((abs_v - 0.9) / 0.6).tanh())
    }
}
