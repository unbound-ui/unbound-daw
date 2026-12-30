use serde::{Deserialize, Serialize};
use unbound_daw_core::timebase::{MAX_BPM_MILLI, MIN_BPM_MILLI, PPQ};

use crate::BLOCK_FRAMES;
use crate::numeric_stability::{sanitize_and_flush_f32, sanitize_and_flush_f64};
use crate::smoother::flush_denormal;

pub const SESSION_MAX_TRACKS: usize = 32;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const DEFAULT_BLOCK_FRAMES: usize = BLOCK_FRAMES;
pub const MIN_CROSSFADE_SAMPLES: usize = 64;
pub const MAX_CROSSFADE_SAMPLES: usize = 2_400;
pub const DEFAULT_CROSSFADE_SAMPLES: usize = 240;
pub const DEFAULT_BPM_MILLI: u32 = 120_000;
pub const TAP_TEMPO_WINDOW_SIZE: usize = 8;
pub const TAP_MIN_INTERVAL_MS: f64 = 200.0;
pub const TAP_MAX_INTERVAL_MS: f64 = 3_000.0;
pub const DEFAULT_TEMPO_SMOOTH_TAU_MS: f64 = 45.0;
pub const DEFAULT_PHASE_LOCK_GAIN: f64 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SessionQuantizeGrid {
    None,
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    #[default]
    Bar1,
    Bar2,
    Bar4,
    Bar8,
    Global,
}

impl SessionQuantizeGrid {
    pub const fn effective(self, global: Self) -> Self {
        match self {
            Self::Global => match global {
                Self::Global => Self::Bar1,
                other => other,
            },
            other => other,
        }
    }

    pub const fn ticks(self, time_sig_numerator: u8, time_sig_denominator: u8) -> u64 {
        let num = if time_sig_numerator == 0 {
            4
        } else {
            time_sig_numerator as u64
        };
        let den = normalize_denominator(time_sig_denominator) as u64;
        let bar_ticks = PPQ.saturating_mul(4).saturating_mul(num) / den;
        match self {
            Self::None => 0,
            Self::Sixteenth => PPQ / 4,
            Self::Eighth => PPQ / 2,
            Self::Quarter => PPQ,
            Self::Half => PPQ.saturating_mul(2),
            Self::Bar1 | Self::Global => bar_ticks,
            Self::Bar2 => bar_ticks.saturating_mul(2),
            Self::Bar4 => bar_ticks.saturating_mul(4),
            Self::Bar8 => bar_ticks.saturating_mul(8),
        }
    }
}

pub const fn normalize_denominator(denominator: u8) -> u8 {
    match denominator {
        2 | 4 | 8 | 16 => denominator,
        _ => 4,
    }
}

pub const fn clamp_crossfade_samples(samples: usize) -> usize {
    if samples < MIN_CROSSFADE_SAMPLES {
        MIN_CROSSFADE_SAMPLES
    } else if samples > MAX_CROSSFADE_SAMPLES {
        MAX_CROSSFADE_SAMPLES
    } else {
        samples
    }
}

pub const fn clamp_bpm_milli(bpm_milli: u32) -> u32 {
    if bpm_milli < MIN_BPM_MILLI {
        MIN_BPM_MILLI
    } else if bpm_milli > MAX_BPM_MILLI {
        MAX_BPM_MILLI
    } else {
        bpm_milli
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SessionLaunchDspConfig {
    pub sample_rate_hz: u32,
    pub block_frames: usize,
    pub default_crossfade_samples: usize,
    pub initial_bpm_milli: u32,
    pub time_signature_numerator: u8,
    pub time_signature_denominator: u8,
    pub default_global_quantize: SessionQuantizeGrid,
    pub tempo_smooth_tau_ms: f64,
    pub phase_lock_gain: f64,
}

impl Default for SessionLaunchDspConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            block_frames: DEFAULT_BLOCK_FRAMES,
            default_crossfade_samples: DEFAULT_CROSSFADE_SAMPLES,
            initial_bpm_milli: DEFAULT_BPM_MILLI,
            time_signature_numerator: 4,
            time_signature_denominator: 4,
            default_global_quantize: SessionQuantizeGrid::Bar1,
            tempo_smooth_tau_ms: DEFAULT_TEMPO_SMOOTH_TAU_MS,
            phase_lock_gain: DEFAULT_PHASE_LOCK_GAIN,
        }
    }
}

impl SessionLaunchDspConfig {
    pub fn sanitized(self) -> Self {
        let sample_rate_hz = self
            .sample_rate_hz
            .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let block_frames = self.block_frames.clamp(1, 4_096);
        let default_crossfade_samples = clamp_crossfade_samples(self.default_crossfade_samples);
        let initial_bpm_milli = clamp_bpm_milli(self.initial_bpm_milli);
        let time_signature_numerator = self.time_signature_numerator.clamp(1, 16);
        let time_signature_denominator = normalize_denominator(self.time_signature_denominator);
        let default_global_quantize = match self.default_global_quantize {
            SessionQuantizeGrid::Global => SessionQuantizeGrid::Bar1,
            other => other,
        };
        let tempo_smooth_tau_ms = if self.tempo_smooth_tau_ms.is_finite() {
            self.tempo_smooth_tau_ms.clamp(1.0, 2_000.0)
        } else {
            DEFAULT_TEMPO_SMOOTH_TAU_MS
        };
        let phase_lock_gain = if self.phase_lock_gain.is_finite() {
            self.phase_lock_gain.clamp(0.0, 1.0)
        } else {
            DEFAULT_PHASE_LOCK_GAIN
        };
        Self {
            sample_rate_hz,
            block_frames,
            default_crossfade_samples,
            initial_bpm_milli,
            time_signature_numerator,
            time_signature_denominator,
            default_global_quantize,
            tempo_smooth_tau_ms,
            phase_lock_gain,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RtClipDescriptor {
    pub clip_id: u64,
    pub buffer_index: u16,
    pub loop_start_frame: u64,
    pub loop_length_frames: u64,
    pub total_frames: u64,
    pub looping: bool,
    pub gain_milli: u16,
}

impl RtClipDescriptor {
    pub const fn new(
        clip_id: u64,
        buffer_index: u16,
        loop_start_frame: u64,
        loop_length_frames: u64,
        total_frames: u64,
        looping: bool,
    ) -> Self {
        Self {
            clip_id,
            buffer_index,
            loop_start_frame,
            loop_length_frames,
            total_frames,
            looping,
            gain_milli: 1_000,
        }
    }

    pub fn gain_linear(self) -> f64 {
        let clamped = self.gain_milli.min(4_000);
        f64::from(clamped) * 0.001
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtLaunchCommand {
    LaunchClip {
        track_slot: u8,
        clip: RtClipDescriptor,
        quantize: SessionQuantizeGrid,
        legato: bool,
        crossfade_samples: u16,
        sample_offset_in_block: u32,
    },
    StopTrack {
        track_slot: u8,
        quantize: SessionQuantizeGrid,
        crossfade_samples: u16,
        sample_offset_in_block: u32,
    },
    StopAll {
        quantize: SessionQuantizeGrid,
        crossfade_samples: u16,
        sample_offset_in_block: u32,
    },
    TapTempo {
        sample_offset_in_block: u32,
    },
    SetTargetBpm {
        bpm_milli: u32,
        immediate: bool,
        sample_offset_in_block: u32,
    },
    SetGlobalQuantize {
        quantize: SessionQuantizeGrid,
        sample_offset_in_block: u32,
    },
    SetTimeSignature {
        numerator: u8,
        denominator: u8,
        sample_offset_in_block: u32,
    },
    ResetTransport {
        sample_offset_in_block: u32,
    },
}

impl RtLaunchCommand {
    pub const fn sample_offset(self) -> u32 {
        match self {
            Self::LaunchClip {
                sample_offset_in_block,
                ..
            }
            | Self::StopTrack {
                sample_offset_in_block,
                ..
            }
            | Self::StopAll {
                sample_offset_in_block,
                ..
            }
            | Self::TapTempo {
                sample_offset_in_block,
            }
            | Self::SetTargetBpm {
                sample_offset_in_block,
                ..
            }
            | Self::SetGlobalQuantize {
                sample_offset_in_block,
                ..
            }
            | Self::SetTimeSignature {
                sample_offset_in_block,
                ..
            }
            | Self::ResetTransport {
                sample_offset_in_block,
            } => sample_offset_in_block,
        }
    }
}

#[inline]
pub fn sanitize_sample_f64(value: f64, anomaly_counter: &mut u64) -> f64 {
    if !value.is_finite() {
        *anomaly_counter = anomaly_counter.saturating_add(1);
        return 0.0;
    }
    let flushed = flush_denormal(sanitize_and_flush_f64(value));
    if flushed == 0.0 { 0.0 } else { flushed }
}

#[inline]
pub fn sanitize_sample_f32(value: f32) -> f32 {
    sanitize_and_flush_f32(value)
}
