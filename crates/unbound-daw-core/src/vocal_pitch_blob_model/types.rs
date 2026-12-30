use serde::{Deserialize, Serialize};

use crate::id::TrackId;
use crate::timebase::SampleFrame;

pub const VOCAL_PITCH_HARMONY_SCHEMA_KEY: &str = "vocal_pitch_harmony_v1";
pub const VOCAL_PITCH_HARMONY_SCHEMA_VERSION: u16 = 1;
pub const VOCAL_HARMONY_VOICE_COUNT: usize = 4;

pub const MIN_MIDI_CENTS: i32 = 0;
pub const MAX_MIDI_CENTS: i32 = 12_700;
pub const MIN_PITCH_DRIFT_CENTS: i16 = -200;
pub const MAX_PITCH_DRIFT_CENTS: i16 = 200;
pub const MAX_VIBRATO_DEPTH_PCT: u16 = 200;
pub const MAX_VIBRATO_RATE_MHZ: u16 = 20_000;
pub const MIN_FORMANT_SHIFT_CENTS: i16 = -1200;
pub const MAX_FORMANT_SHIFT_CENTS: i16 = 1200;
pub const MIN_GAIN_DB_Q8: i16 = -15_360;
pub const MAX_GAIN_DB_Q8: i16 = 6_144;
pub const MAX_ROOT_PC: u8 = 11;
pub const SCALE_MASK_12_BITS: u16 = 0x0FFF;
pub const DEFAULT_MAJOR_SCALE_MASK_12: u16 = 0x0AB5;
pub const MAX_Q12: u16 = 4096;
pub const MAX_RETUNE_SPEED_MS: u16 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreathSibilanceMask {
    pub leading_unvoiced_frames: u32,
    pub trailing_breath_frames: u32,
    pub passthrough_weight_u8: u8,
}

impl Default for BreathSibilanceMask {
    fn default() -> Self {
        Self {
            leading_unvoiced_frames: 0,
            trailing_breath_frames: 0,
            passthrough_weight_u8: 224,
        }
    }
}

impl BreathSibilanceMask {
    pub fn clamp_for_duration(&mut self, duration_frames: u64) {
        let max_u32 = duration_frames.min(u64::from(u32::MAX)) as u32;
        if self.leading_unvoiced_frames > max_u32 {
            self.leading_unvoiced_frames = max_u32;
        }
        let remaining = duration_frames.saturating_sub(u64::from(self.leading_unvoiced_frames));
        let max_trailing = remaining.min(u64::from(u32::MAX)) as u32;
        if self.trailing_breath_frames > max_trailing {
            self.trailing_breath_frames = max_trailing;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VocalPitchBlob {
    pub blob_id: u64,
    pub track_id: TrackId,
    pub start_frame: SampleFrame,
    pub end_frame: SampleFrame,
    pub detected_midi_cents: i32,
    pub target_midi_cents: i32,
    pub pitch_drift_cents: i16,
    pub vibrato_depth_pct: u16,
    pub vibrato_rate_mhz: u16,
    pub formant_shift_cents: i16,
    pub gain_db_q8: i16,
    pub breath_sibilance_split: BreathSibilanceMask,
    pub locked: bool,
}

impl VocalPitchBlob {
    pub fn duration_frames(&self) -> u64 {
        self.end_frame.get().saturating_sub(self.start_frame.get())
    }

    pub fn clamp_valid(&mut self) {
        if self.end_frame.get() < self.start_frame.get() {
            self.end_frame = self.start_frame;
        }
        self.detected_midi_cents = self
            .detected_midi_cents
            .clamp(MIN_MIDI_CENTS, MAX_MIDI_CENTS);
        self.target_midi_cents = self.target_midi_cents.clamp(MIN_MIDI_CENTS, MAX_MIDI_CENTS);
        self.pitch_drift_cents = self
            .pitch_drift_cents
            .clamp(MIN_PITCH_DRIFT_CENTS, MAX_PITCH_DRIFT_CENTS);
        self.vibrato_depth_pct = self.vibrato_depth_pct.min(MAX_VIBRATO_DEPTH_PCT);
        self.vibrato_rate_mhz = self.vibrato_rate_mhz.min(MAX_VIBRATO_RATE_MHZ);
        self.formant_shift_cents = self
            .formant_shift_cents
            .clamp(MIN_FORMANT_SHIFT_CENTS, MAX_FORMANT_SHIFT_CENTS);
        self.gain_db_q8 = self.gain_db_q8.clamp(MIN_GAIN_DB_Q8, MAX_GAIN_DB_Q8);
        let duration = self.duration_frames();
        self.breath_sibilance_split.clamp_for_duration(duration);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaleCorrectionMacro {
    pub root_pc: u8,
    pub scale_mask_12: u16,
    pub correction_strength_q12: u16,
    pub retune_speed_ms: u16,
    pub vibrato_preserve_q12: u16,
    pub natural_drift_q12: u16,
    pub sibilance_sensitivity_q12: u16,
}

impl Default for ScaleCorrectionMacro {
    fn default() -> Self {
        Self {
            root_pc: 0,
            scale_mask_12: DEFAULT_MAJOR_SCALE_MASK_12,
            correction_strength_q12: 3072,
            retune_speed_ms: 25,
            vibrato_preserve_q12: 3276,
            natural_drift_q12: 2048,
            sibilance_sensitivity_q12: 2457,
        }
    }
}

impl ScaleCorrectionMacro {
    pub fn clamp_valid(&mut self) {
        self.root_pc = self.root_pc.min(MAX_ROOT_PC);
        self.scale_mask_12 &= SCALE_MASK_12_BITS;
        if self.scale_mask_12 == 0 {
            self.scale_mask_12 = DEFAULT_MAJOR_SCALE_MASK_12;
        }
        self.correction_strength_q12 = self.correction_strength_q12.min(MAX_Q12);
        self.retune_speed_ms = self.retune_speed_ms.min(MAX_RETUNE_SPEED_MS);
        self.vibrato_preserve_q12 = self.vibrato_preserve_q12.min(MAX_Q12);
        self.natural_drift_q12 = self.natural_drift_q12.min(MAX_Q12);
        self.sibilance_sensitivity_q12 = self.sibilance_sensitivity_q12.min(MAX_Q12);
    }
}
