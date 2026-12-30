use thiserror::Error;

pub const MODFX_DSP_MAX_TAPS: usize = 16;
pub const MODFX_DSP_MOD_STAGES: usize = 2;
pub const MODFX_MIN_SAMPLE_RATE: u32 = 8_000;
pub const MODFX_MAX_SAMPLE_RATE: u32 = 384_000;
pub const MODFX_MAX_DELAY_SECS: f64 = 4.0;
pub const MODFX_MIN_DELAY_SAMPLES: f64 = 1.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ModFxDspError {
    #[error("invalid sample rate: {0} Hz")]
    InvalidSampleRate(u32),
    #[error("stereo buffer length mismatch: in=({in_l}, {in_r}), out=({out_l}, {out_r})")]
    BufferLengthMismatch {
        in_l: usize,
        in_r: usize,
        out_l: usize,
        out_r: usize,
    },
    #[error("sidechain length mismatch: expected {expected}, got ({sidechain_l}, {sidechain_r})")]
    SidechainLengthMismatch {
        expected: usize,
        sidechain_l: usize,
        sidechain_r: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DelayInterpolationMode {
    #[default]
    LagrangeCubic,
    ThiranAllpass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum AnalogColorMode {
    #[default]
    CleanDigital,
    VintageBbd,
    AnalogTape,
    TubeDrive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FeedbackTopology {
    #[default]
    StereoDual,
    PingPong,
    CrossMatrix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ModInsertionPoint {
    PreDelay,
    InFeedback,
    #[default]
    PostDelay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ModEffectKind {
    #[default]
    Bypass,
    PhaserAllpass,
    BbdChorusDimension,
    StereoFlanger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LfoWaveform {
    #[default]
    Sine,
    Triangle,
    SineExp,
    RandomDrift,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeedbackMatrixSnapshot {
    pub topology: FeedbackTopology,
    pub matrix_ll: f32,
    pub matrix_lr: f32,
    pub matrix_rl: f32,
    pub matrix_rr: f32,
    pub feedback_high_cut_hz: f32,
    pub feedback_low_cut_hz: f32,
    pub feedback_resonance_q: f32,
    pub diffusion_amount: f32,
    pub diffusion_size_ms: f32,
}

impl Default for FeedbackMatrixSnapshot {
    fn default() -> Self {
        Self {
            topology: FeedbackTopology::StereoDual,
            matrix_ll: 0.35,
            matrix_lr: 0.0,
            matrix_rl: 0.0,
            matrix_rr: 0.35,
            feedback_high_cut_hz: 12_000.0,
            feedback_low_cut_hz: 80.0,
            feedback_resonance_q: 0.707,
            diffusion_amount: 0.0,
            diffusion_size_ms: 8.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnalogColorSnapshot {
    pub mode: AnalogColorMode,
    pub drive_db: f32,
    pub bbd_stages: u16,
    pub tape_wow_depth: f32,
    pub tape_flutter_depth: f32,
    pub tape_age_damping: f32,
    pub noise_floor_db: f32,
}

impl Default for AnalogColorSnapshot {
    fn default() -> Self {
        Self {
            mode: AnalogColorMode::CleanDigital,
            drive_db: 0.0,
            bbd_stages: 2048,
            tape_wow_depth: 0.0,
            tape_flutter_depth: 0.0,
            tape_age_damping: 0.0,
            noise_floor_db: -120.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModStageSnapshot {
    pub enabled: bool,
    pub kind: ModEffectKind,
    pub insertion: ModInsertionPoint,
    pub lfo_waveform: LfoWaveform,
    pub rate_hz: f32,
    pub depth: f32,
    pub feedback: f32,
    pub stereo_phase_deg: f32,
    pub phaser_stages: u8,
    pub chorus_voices: u8,
    pub dimension_cross_mix: f32,
    pub thru_zero_flange: bool,
    pub mix: f32,
}

impl Default for ModStageSnapshot {
    fn default() -> Self {
        Self {
            enabled: false,
            kind: ModEffectKind::Bypass,
            insertion: ModInsertionPoint::PostDelay,
            lfo_waveform: LfoWaveform::Sine,
            rate_hz: 0.5,
            depth: 0.5,
            feedback: 0.0,
            stereo_phase_deg: 90.0,
            phaser_stages: 4,
            chorus_voices: 4,
            dimension_cross_mix: 0.65,
            thru_zero_flange: false,
            mix: 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DuckingSnapshot {
    pub enabled: bool,
    pub use_external_sidechain: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub max_depth_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub sidechain_hpf_hz: f32,
}

impl Default for DuckingSnapshot {
    fn default() -> Self {
        Self {
            enabled: false,
            use_external_sidechain: false,
            threshold_db: -18.0,
            ratio: 4.0,
            max_depth_db: 18.0,
            attack_ms: 10.0,
            release_ms: 150.0,
            sidechain_hpf_hz: 80.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModFxDspPatchSnapshot {
    pub interp_mode: DelayInterpolationMode,
    pub feedback: FeedbackMatrixSnapshot,
    pub color: AnalogColorSnapshot,
    pub mod_stages: [ModStageSnapshot; MODFX_DSP_MOD_STAGES],
    pub ducking: DuckingSnapshot,
    pub stereo_width: f32,
    pub dry_wet_mix: f32,
    pub output_trim_db: f32,
}

impl Default for ModFxDspPatchSnapshot {
    fn default() -> Self {
        Self {
            interp_mode: DelayInterpolationMode::LagrangeCubic,
            feedback: FeedbackMatrixSnapshot::default(),
            color: AnalogColorSnapshot::default(),
            mod_stages: [ModStageSnapshot::default(); MODFX_DSP_MOD_STAGES],
            ducking: DuckingSnapshot::default(),
            stereo_width: 1.0,
            dry_wet_mix: 0.5,
            output_trim_db: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlannedTapRuntime {
    pub enabled: bool,
    pub delay_samples: f64,
    pub gain_linear: f32,
    pub pan_l: f32,
    pub pan_r: f32,
    pub polarity_sign: f32,
    pub feedback_send: f32,
    pub high_cut_hz: f32,
    pub low_cut_hz: f32,
}

impl Default for PlannedTapRuntime {
    fn default() -> Self {
        Self {
            enabled: false,
            delay_samples: 4800.0,
            gain_linear: 1.0,
            pan_l: 0.707_106_77,
            pan_r: 0.707_106_77,
            polarity_sign: 1.0,
            feedback_send: 1.0,
            high_cut_hz: 18_000.0,
            low_cut_hz: 20.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlannedModLfoPhase {
    pub rate_hz: f64,
    pub phase_inc_per_sample: f64,
    pub initial_phase_l_norm: f64,
    pub initial_phase_r_norm: f64,
}

impl Default for PlannedModLfoPhase {
    fn default() -> Self {
        Self {
            rate_hz: 0.5,
            phase_inc_per_sample: 0.5 / 48_000.0,
            initial_phase_l_norm: 0.0,
            initial_phase_r_norm: 0.25,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModFxCompiledRuntimePlan {
    pub sample_rate: u32,
    pub bpm: f64,
    pub taps: [PlannedTapRuntime; MODFX_DSP_MAX_TAPS],
    pub lfo_plans: [PlannedModLfoPhase; MODFX_DSP_MOD_STAGES],
    pub bbd_cutoff_hz: f32,
    pub plan_hash_fnv1a64: u64,
}

impl Default for ModFxCompiledRuntimePlan {
    fn default() -> Self {
        let mut taps = [PlannedTapRuntime::default(); MODFX_DSP_MAX_TAPS];
        taps[0].enabled = true;
        Self {
            sample_rate: 48_000,
            bpm: 120.0,
            taps,
            lfo_plans: [PlannedModLfoPhase::default(); MODFX_DSP_MOD_STAGES],
            bbd_cutoff_hz: 0.0,
            plan_hash_fnv1a64: 0,
        }
    }
}

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    crate::smoother::flush_denormal(value)
}

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    if value.abs() < 1e-18_f32 { 0.0 } else { value }
}

#[inline]
pub fn clamp_finite_f64(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}

#[inline]
pub fn db_to_linear_f64(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}
