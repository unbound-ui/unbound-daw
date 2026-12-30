use crate::{BLOCK_FRAMES, RenderSeed};

use super::error::VocalHarmonyError;

pub const MAX_HARMONY_VOICES: usize = 8;
pub const TELEMETRY_ENV_BINS: usize = 64;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 192_000.0;
pub const MAX_CONFIGURED_BLOCK_FRAMES: usize = 4_096;
pub const MIN_LPC_ORDER: usize = 16;
pub const MAX_LPC_ORDER: usize = 24;
pub const DEFAULT_LPC_ORDER: usize = 20;
pub const MIN_PITCH_SHIFT_CENTS: f64 = -2_400.0;
pub const MAX_PITCH_SHIFT_CENTS: f64 = 2_400.0;
pub const MIN_FORMANT_SHIFT_CENTS: f64 = -1_200.0;
pub const MAX_FORMANT_SHIFT_CENTS: f64 = 1_200.0;
pub const MIN_THROAT_RATIO: f64 = 0.5;
pub const MAX_THROAT_RATIO: f64 = 2.0;
pub const MAX_MICRO_DELAY_MS: f64 = 40.0;
pub const MIN_VOICE_GAIN_DB: f64 = -60.0;
pub const MAX_VOICE_GAIN_DB: f64 = 12.0;
pub const MIN_BREATH_FLOOR_DBFS: f64 = -90.0;
pub const MAX_BREATH_FLOOR_DBFS: f64 = -12.0;
pub const DEFAULT_PARAM_SMOOTH_TAU_MS: f64 = 12.0;
pub const SILENCE_FLOOR_DB: f32 = -120.0;

#[inline]
pub fn sanitize_finite(value: f64, fallback: f64) -> f64 {
    if value.is_finite() { value } else { fallback }
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    let clamped =
        sanitize_finite(db, MIN_VOICE_GAIN_DB).clamp(MIN_VOICE_GAIN_DB, MAX_VOICE_GAIN_DB);
    if clamped <= MIN_VOICE_GAIN_DB {
        0.0
    } else {
        10.0_f64.powf(clamped * 0.05)
    }
}

#[inline]
pub fn linear_rms_to_db(rms: f64) -> f32 {
    if !rms.is_finite() || rms <= 1e-6 {
        SILENCE_FLOOR_DB
    } else {
        (20.0 * rms.log10()).clamp(f64::from(SILENCE_FLOOR_DB), 12.0) as f32
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BreathProtectionConfig {
    pub enabled: bool,
    pub sibilance_bypass_amount: f64,
    pub sibilance_threshold: f64,
    pub breath_floor_dbfs: f64,
    pub unvoiced_dry_mix: f64,
}

impl Default for BreathProtectionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            sibilance_bypass_amount: 0.92,
            sibilance_threshold: 0.32,
            breath_floor_dbfs: -42.0,
            unvoiced_dry_mix: 0.95,
        }
    }
}

impl BreathProtectionConfig {
    pub fn clamped(self) -> Self {
        Self {
            enabled: self.enabled,
            sibilance_bypass_amount: sanitize_finite(self.sibilance_bypass_amount, 0.92)
                .clamp(0.0, 1.0),
            sibilance_threshold: sanitize_finite(self.sibilance_threshold, 0.32).clamp(0.05, 0.95),
            breath_floor_dbfs: sanitize_finite(self.breath_floor_dbfs, -42.0)
                .clamp(MIN_BREATH_FLOOR_DBFS, MAX_BREATH_FLOOR_DBFS),
            unvoiced_dry_mix: sanitize_finite(self.unvoiced_dry_mix, 0.95).clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HumanizeConfig {
    pub pitch_cents_spread: f64,
    pub timing_ms_spread: f64,
    pub formant_drift_cents: f64,
    pub mod_rate_hz: f64,
    pub seed: RenderSeed,
}

impl Default for HumanizeConfig {
    fn default() -> Self {
        Self {
            pitch_cents_spread: 6.0,
            timing_ms_spread: 3.5,
            formant_drift_cents: 18.0,
            mod_rate_hz: 0.85,
            seed: RenderSeed::new(0x564F_4341_4C48_4152),
        }
    }
}

impl HumanizeConfig {
    pub fn clamped(self) -> Self {
        Self {
            pitch_cents_spread: sanitize_finite(self.pitch_cents_spread, 0.0).clamp(0.0, 50.0),
            timing_ms_spread: sanitize_finite(self.timing_ms_spread, 0.0).clamp(0.0, 20.0),
            formant_drift_cents: sanitize_finite(self.formant_drift_cents, 0.0).clamp(0.0, 150.0),
            mod_rate_hz: sanitize_finite(self.mod_rate_hz, 0.85).clamp(0.05, 4.0),
            seed: self.seed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceParams {
    pub enabled: bool,
    pub mute: bool,
    pub solo: bool,
    pub pitch_shift_cents: f64,
    pub formant_shift_cents: f64,
    pub throat_length_ratio: f64,
    pub pan: f64,
    pub depth: f64,
    pub gain_db: f64,
    pub micro_delay_ms: f64,
    pub target_midi_note: u8,
}

impl Default for VoiceParams {
    fn default() -> Self {
        Self {
            enabled: false,
            mute: false,
            solo: false,
            pitch_shift_cents: 0.0,
            formant_shift_cents: 0.0,
            throat_length_ratio: 1.0,
            pan: 0.0,
            depth: 0.25,
            gain_db: -3.0,
            micro_delay_ms: 0.0,
            target_midi_note: 60,
        }
    }
}

impl VoiceParams {
    pub fn clamped(self) -> Self {
        Self {
            enabled: self.enabled,
            mute: self.mute,
            solo: self.solo,
            pitch_shift_cents: sanitize_finite(self.pitch_shift_cents, 0.0)
                .clamp(MIN_PITCH_SHIFT_CENTS, MAX_PITCH_SHIFT_CENTS),
            formant_shift_cents: sanitize_finite(self.formant_shift_cents, 0.0)
                .clamp(MIN_FORMANT_SHIFT_CENTS, MAX_FORMANT_SHIFT_CENTS),
            throat_length_ratio: sanitize_finite(self.throat_length_ratio, 1.0)
                .clamp(MIN_THROAT_RATIO, MAX_THROAT_RATIO),
            pan: sanitize_finite(self.pan, 0.0).clamp(-1.0, 1.0),
            depth: sanitize_finite(self.depth, 0.25).clamp(0.0, 1.0),
            gain_db: sanitize_finite(self.gain_db, -3.0)
                .clamp(MIN_VOICE_GAIN_DB, MAX_VOICE_GAIN_DB),
            micro_delay_ms: sanitize_finite(self.micro_delay_ms, 0.0)
                .clamp(0.0, MAX_MICRO_DELAY_MS),
            target_midi_note: self.target_midi_note.min(127),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalHarmonyConfig {
    pub sample_rate_hz: f64,
    pub max_block_frames: usize,
    pub dry_mix: f64,
    pub wet_mix: f64,
    pub lead_dry_protect: bool,
    pub lpc_order: usize,
    pub breath_protection: BreathProtectionConfig,
    pub humanize: HumanizeConfig,
    pub voices: [VoiceParams; MAX_HARMONY_VOICES],
}

impl Default for VocalHarmonyConfig {
    fn default() -> Self {
        let mut voices = [VoiceParams::default(); MAX_HARMONY_VOICES];
        voices[0] = VoiceParams {
            enabled: true,
            pitch_shift_cents: 400.0,
            formant_shift_cents: 0.0,
            throat_length_ratio: 1.0,
            pan: -0.45,
            depth: 0.25,
            gain_db: -4.0,
            micro_delay_ms: 8.0,
            target_midi_note: 64,
            ..VoiceParams::default()
        };
        voices[1] = VoiceParams {
            enabled: true,
            pitch_shift_cents: 700.0,
            formant_shift_cents: 0.0,
            throat_length_ratio: 1.0,
            pan: 0.45,
            depth: 0.30,
            gain_db: -4.0,
            micro_delay_ms: 12.0,
            target_midi_note: 67,
            ..VoiceParams::default()
        };
        Self {
            sample_rate_hz: 48_000.0,
            max_block_frames: BLOCK_FRAMES,
            dry_mix: 0.85,
            wet_mix: 0.75,
            lead_dry_protect: true,
            lpc_order: DEFAULT_LPC_ORDER,
            breath_protection: BreathProtectionConfig::default(),
            humanize: HumanizeConfig::default(),
            voices,
        }
    }
}

impl VocalHarmonyConfig {
    pub fn validate(&self) -> Result<(), VocalHarmonyError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(VocalHarmonyError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.max_block_frames == 0 || self.max_block_frames > MAX_CONFIGURED_BLOCK_FRAMES {
            return Err(VocalHarmonyError::InvalidMaxBlockFrames {
                max_block_frames: self.max_block_frames,
            });
        }
        if self.lpc_order < MIN_LPC_ORDER || self.lpc_order > MAX_LPC_ORDER {
            return Err(VocalHarmonyError::InvalidLpcOrder {
                lpc_order: self.lpc_order,
            });
        }
        Ok(())
    }

    pub fn normalized(&self) -> Self {
        let mut voices = self.voices;
        for voice in &mut voices {
            *voice = voice.clamped();
        }
        Self {
            sample_rate_hz: self.sample_rate_hz,
            max_block_frames: self.max_block_frames,
            dry_mix: sanitize_finite(self.dry_mix, 0.85).clamp(0.0, 2.0),
            wet_mix: sanitize_finite(self.wet_mix, 0.75).clamp(0.0, 2.0),
            lead_dry_protect: self.lead_dry_protect,
            lpc_order: self.lpc_order,
            breath_protection: self.breath_protection.clamped(),
            humanize: self.humanize.clamped(),
            voices,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalHarmonyTelemetrySnapshot {
    pub voice_rms_db: [f32; MAX_HARMONY_VOICES],
    pub dry_formant_env: [f32; TELEMETRY_ENV_BINS],
    pub shifted_formant_env: [f32; TELEMETRY_ENV_BINS],
    pub sibilance_bypass_active: f32,
    pub active_midi_notes: [u8; MAX_HARMONY_VOICES],
}

impl Default for VocalHarmonyTelemetrySnapshot {
    fn default() -> Self {
        Self {
            voice_rms_db: [SILENCE_FLOOR_DB; MAX_HARMONY_VOICES],
            dry_formant_env: [0.0; TELEMETRY_ENV_BINS],
            shifted_formant_env: [0.0; TELEMETRY_ENV_BINS],
            sibilance_bypass_active: 0.0,
            active_midi_notes: [0; MAX_HARMONY_VOICES],
        }
    }
}
