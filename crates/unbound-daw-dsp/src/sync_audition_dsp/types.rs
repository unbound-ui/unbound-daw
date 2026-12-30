use thiserror::Error;

pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 44_100.0;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const DEFAULT_FADE_MS: f32 = 8.0;
pub const MIN_FADE_MS: f32 = 0.5;
pub const MAX_FADE_MS: f32 = 250.0;
pub const DEFAULT_LIMITER_CEILING_DBFS: f32 = -1.0;
pub const MIN_LIMITER_CEILING_DBFS: f32 = -24.0;
pub const MAX_LIMITER_CEILING_DBFS: f32 = 0.0;
pub const MIN_TEMPO_RATIO: f32 = 0.25;
pub const MAX_TEMPO_RATIO: f32 = 4.0;
pub const MIN_SEMITONE_SHIFT: f32 = -24.0;
pub const MAX_SEMITONE_SHIFT: f32 = 24.0;
pub const MIN_LOUDNESS_TRIM_DB: f32 = -24.0;
pub const MAX_LOUDNESS_TRIM_DB: f32 = 24.0;
pub const MIN_TOTAL_GAIN_DB: f32 = -48.0;
pub const MAX_TOTAL_GAIN_DB: f32 = 24.0;
pub const MIN_BPM: f32 = 20.0;
pub const MAX_BPM: f32 = 300.0;
pub const DEFAULT_BPM: f32 = 120.0;
pub const DEFAULT_LUFS: f32 = -14.0;
pub const DENORMAL_FLUSH_F32: f32 = 1e-20;
pub const DENORMAL_FLUSH_F64: f64 = 1e-24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchQuantizeMode {
    Immediate,
    NextBeat,
    NextBar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyncAuditionParams {
    pub sync_bpm_enabled: bool,
    pub sync_key_enabled: bool,
    pub source_bpm: f32,
    pub project_bpm: f32,
    pub source_key_pc: u8,
    pub project_key_pc: u8,
    pub source_lufs: f32,
    pub target_lufs: f32,
    pub gain_trim_db: f32,
    pub loudness_match_enabled: bool,
    pub loop_enabled: bool,
    pub fade_ms: f32,
    pub quantize_mode: LaunchQuantizeMode,
}

impl Default for SyncAuditionParams {
    fn default() -> Self {
        Self {
            sync_bpm_enabled: false,
            sync_key_enabled: false,
            source_bpm: DEFAULT_BPM,
            project_bpm: DEFAULT_BPM,
            source_key_pc: 0,
            project_key_pc: 0,
            source_lufs: DEFAULT_LUFS,
            target_lufs: DEFAULT_LUFS,
            gain_trim_db: 0.0,
            loudness_match_enabled: false,
            loop_enabled: false,
            fade_ms: DEFAULT_FADE_MS,
            quantize_mode: LaunchQuantizeMode::Immediate,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuditionTelemetry {
    pub is_playing: bool,
    pub waiting_for_boundary: bool,
    pub playhead_norm: f32,
    pub peak_l: f32,
    pub peak_r: f32,
    pub applied_tempo_ratio: f32,
    pub applied_semitone_shift: f32,
    pub applied_gain_linear: f32,
}

impl Default for AuditionTelemetry {
    fn default() -> Self {
        Self {
            is_playing: false,
            waiting_for_boundary: false,
            playhead_norm: 0.0,
            peak_l: 0.0,
            peak_r: 0.0,
            applied_tempo_ratio: 1.0,
            applied_semitone_shift: 0.0,
            applied_gain_linear: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SyncAuditionError {
    #[error("stereo channel lengths mismatch: left={left}, right={right}")]
    ChannelLengthMismatch { left: usize, right: usize },
    #[error("audio source slice must not be empty")]
    EmptySource,
    #[error("audio source length {frames} exceeds pre-allocated capacity {max_frames}")]
    SourceExceedsCapacity { frames: usize, max_frames: usize },
}

#[inline]
pub fn sanitize_f32(value: f32, fallback: f32) -> f32 {
    if !value.is_finite() {
        fallback
    } else if value.abs() < DENORMAL_FLUSH_F32 {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_f64(value: f64, fallback: f64) -> f64 {
    if !value.is_finite() {
        fallback
    } else if value.abs() < DENORMAL_FLUSH_F64 {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_sample(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_FLUSH_F32 {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_sample_rate(sample_rate_hz: f32) -> f32 {
    sanitize_f32(sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ)
        .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
}

#[inline]
pub fn sanitize_fade_ms(fade_ms: f32) -> f32 {
    sanitize_f32(fade_ms, DEFAULT_FADE_MS).clamp(MIN_FADE_MS, MAX_FADE_MS)
}

#[inline]
pub fn shortest_semitone_distance(source_key_pc: u8, project_key_pc: u8) -> f32 {
    let src = i32::from(source_key_pc % 12);
    let dst = i32::from(project_key_pc % 12);
    let diff = (dst - src).rem_euclid(12);
    if diff > 6 {
        (diff - 12) as f32
    } else {
        diff as f32
    }
}

#[inline]
pub fn resolve_tempo_ratio(params: &SyncAuditionParams) -> f32 {
    if !params.sync_bpm_enabled {
        return 1.0;
    }
    let src = sanitize_f32(params.source_bpm, DEFAULT_BPM).clamp(MIN_BPM, MAX_BPM);
    let dst = sanitize_f32(params.project_bpm, DEFAULT_BPM).clamp(MIN_BPM, MAX_BPM);
    (dst / src).clamp(MIN_TEMPO_RATIO, MAX_TEMPO_RATIO)
}

#[inline]
pub fn resolve_semitone_shift(
    params: &SyncAuditionParams,
    manual_semitone_offset: f32,
    fine_pitch_cents: f32,
) -> f32 {
    let key_shift = if params.sync_key_enabled {
        shortest_semitone_distance(params.source_key_pc, params.project_key_pc)
    } else {
        0.0
    };
    let manual = sanitize_f32(manual_semitone_offset, 0.0);
    let cents = sanitize_f32(fine_pitch_cents, 0.0) * 0.01;
    (key_shift + manual + cents).clamp(MIN_SEMITONE_SHIFT, MAX_SEMITONE_SHIFT)
}

#[inline]
pub fn semitones_to_pitch_ratio(semitones: f32) -> f64 {
    let clamped = sanitize_f32(semitones, 0.0).clamp(MIN_SEMITONE_SHIFT, MAX_SEMITONE_SHIFT);
    2.0_f64.powf(f64::from(clamped) / 12.0)
}
