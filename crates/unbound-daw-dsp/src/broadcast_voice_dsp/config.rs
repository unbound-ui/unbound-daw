use serde::{Deserialize, Serialize};

use crate::broadcast_voice_dsp::error::BroadcastVoiceDspError;

pub const MAX_DUGAN_CHANNELS: usize = 8;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const MIN_DUGAN_WEIGHT: f64 = 0.25;
pub const MAX_DUGAN_WEIGHT: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VoiceMacroPreset {
    ClearVoice,
    RadioWarmth,
    RoundtableBalance,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BroadcastVoiceConfig {
    pub hpf_cutoff_hz: f64,
    pub plosive_sensitivity: f64,
    pub denoise_strength: f64,
    pub denoise_floor_beta: f64,
    pub de_esser_freq_hz: f64,
    pub de_esser_threshold_db: f64,
    pub de_esser_max_cut_db: f64,
    pub gate_threshold_margin_db: f64,
    pub gate_range_db: f64,
    pub leveler_target_lufs: f64,
    pub leveler_max_boost_db: f64,
    pub bypass: bool,
}

impl Default for BroadcastVoiceConfig {
    fn default() -> Self {
        Self::from_macro_preset(VoiceMacroPreset::ClearVoice)
    }
}

impl BroadcastVoiceConfig {
    pub fn from_macro_preset(preset: VoiceMacroPreset) -> Self {
        match preset {
            VoiceMacroPreset::ClearVoice => Self {
                hpf_cutoff_hz: 100.0,
                plosive_sensitivity: 0.65,
                denoise_strength: 0.65,
                denoise_floor_beta: 0.08,
                de_esser_freq_hz: 7_000.0,
                de_esser_threshold_db: -24.0,
                de_esser_max_cut_db: 12.0,
                gate_threshold_margin_db: 8.0,
                gate_range_db: 10.0,
                leveler_target_lufs: -16.0,
                leveler_max_boost_db: 18.0,
                bypass: false,
            },
            VoiceMacroPreset::RadioWarmth => Self {
                hpf_cutoff_hz: 80.0,
                plosive_sensitivity: 0.55,
                denoise_strength: 0.50,
                denoise_floor_beta: 0.10,
                de_esser_freq_hz: 6_500.0,
                de_esser_threshold_db: -22.0,
                de_esser_max_cut_db: 10.0,
                gate_threshold_margin_db: 6.0,
                gate_range_db: 8.0,
                leveler_target_lufs: -16.0,
                leveler_max_boost_db: 16.0,
                bypass: false,
            },
            VoiceMacroPreset::RoundtableBalance => Self {
                hpf_cutoff_hz: 110.0,
                plosive_sensitivity: 0.75,
                denoise_strength: 0.75,
                denoise_floor_beta: 0.06,
                de_esser_freq_hz: 7_200.0,
                de_esser_threshold_db: -25.0,
                de_esser_max_cut_db: 12.0,
                gate_threshold_margin_db: 10.0,
                gate_range_db: 14.0,
                leveler_target_lufs: -18.0,
                leveler_max_boost_db: 18.0,
                bypass: false,
            },
        }
    }

    pub fn validate(&self) -> Result<(), BroadcastVoiceDspError> {
        validate_range("hpf_cutoff_hz", self.hpf_cutoff_hz, 20.0, 200.0)?;
        validate_range("plosive_sensitivity", self.plosive_sensitivity, 0.0, 1.0)?;
        validate_range("denoise_strength", self.denoise_strength, 0.0, 1.0)?;
        validate_range("denoise_floor_beta", self.denoise_floor_beta, 0.02, 0.25)?;
        validate_range("de_esser_freq_hz", self.de_esser_freq_hz, 3_500.0, 12_000.0)?;
        validate_range(
            "de_esser_threshold_db",
            self.de_esser_threshold_db,
            -48.0,
            0.0,
        )?;
        validate_range("de_esser_max_cut_db", self.de_esser_max_cut_db, 0.0, 24.0)?;
        validate_range(
            "gate_threshold_margin_db",
            self.gate_threshold_margin_db,
            0.0,
            30.0,
        )?;
        validate_range("gate_range_db", self.gate_range_db, 0.0, 48.0)?;
        validate_range("leveler_target_lufs", self.leveler_target_lufs, -30.0, -8.0)?;
        validate_range("leveler_max_boost_db", self.leveler_max_boost_db, 0.0, 24.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BroadcastVoiceTelemetry {
    pub plosive_gr_db: f64,
    pub denoise_floor_dbfs: f64,
    pub de_esser_gr_db: f64,
    pub gate_gr_db: f64,
    pub leveler_gain_db: f64,
    pub dugan_gains_db: [f64; MAX_DUGAN_CHANNELS],
}

impl Default for BroadcastVoiceTelemetry {
    fn default() -> Self {
        Self {
            plosive_gr_db: 0.0,
            denoise_floor_dbfs: -120.0,
            de_esser_gr_db: 0.0,
            gate_gr_db: 0.0,
            leveler_gain_db: 0.0,
            dugan_gains_db: [0.0; MAX_DUGAN_CHANNELS],
        }
    }
}

pub(crate) fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), BroadcastVoiceDspError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(BroadcastVoiceDspError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub(crate) fn validate_range(
    name: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), BroadcastVoiceDspError> {
    if !value.is_finite() || value < min || value > max {
        return Err(BroadcastVoiceDspError::InvalidParameter {
            name,
            value,
            min,
            max,
        });
    }
    Ok(())
}
