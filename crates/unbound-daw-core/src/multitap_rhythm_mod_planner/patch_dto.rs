use serde::{Deserialize, Serialize};

pub const MODFX_PLANNER_MAX_TAPS: usize = 16;
pub const MODFX_PLANNER_MOD_STAGES: usize = 2;
pub const MODFX_PLANNER_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerTapTimeMode {
    Milliseconds,
    TempoSync,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerSyncNoteDivision {
    Whole,
    HalfDotted,
    Half,
    HalfTriplet,
    QuarterDotted,
    Quarter,
    QuarterTriplet,
    EighthDotted,
    Eighth,
    EighthTriplet,
    SixteenthDotted,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl PlannerSyncNoteDivision {
    pub const fn beats(self) -> f64 {
        match self {
            Self::Whole => 4.0,
            Self::HalfDotted => 3.0,
            Self::Half => 2.0,
            Self::HalfTriplet => 4.0 / 3.0,
            Self::QuarterDotted => 1.5,
            Self::Quarter => 1.0,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::EighthDotted => 0.75,
            Self::Eighth => 0.5,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::SixteenthDotted => 0.375,
            Self::Sixteenth => 0.25,
            Self::SixteenthTriplet => 1.0 / 6.0,
            Self::ThirtySecond => 0.125,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerDelayInterpolationMode {
    LagrangeCubic,
    ThiranAllpass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerAnalogColorMode {
    CleanDigital,
    VintageBbd,
    AnalogTape,
    TubeDrive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerFeedbackTopology {
    StereoDual,
    PingPong,
    CrossMatrix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerModInsertionPoint {
    PreDelay,
    InFeedback,
    PostDelay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerModEffectKind {
    Bypass,
    PhaserAllpass,
    BbdChorusDimension,
    StereoFlanger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerLfoWaveform {
    Sine,
    Triangle,
    SineExp,
    RandomDrift,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerDelayTapSpec {
    pub tap_index: u8,
    pub enabled: bool,
    pub time_mode: PlannerTapTimeMode,
    pub delay_ms: f32,
    pub sync_division: PlannerSyncNoteDivision,
    pub groove_offset_pct: f32,
    pub gain_db: f32,
    pub pan: f32,
    pub invert_polarity: bool,
    pub feedback_send: f32,
    pub high_cut_hz: f32,
    pub low_cut_hz: f32,
}

impl PlannerDelayTapSpec {
    pub const fn disabled(tap_index: u8) -> Self {
        Self {
            tap_index,
            enabled: false,
            time_mode: PlannerTapTimeMode::Milliseconds,
            delay_ms: 250.0,
            sync_division: PlannerSyncNoteDivision::Quarter,
            groove_offset_pct: 0.0,
            gain_db: -60.0,
            pan: 0.0,
            invert_polarity: false,
            feedback_send: 0.0,
            high_cut_hz: 16_000.0,
            low_cut_hz: 80.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerFeedbackMatrixSpec {
    pub topology: PlannerFeedbackTopology,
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

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerAnalogColorSpec {
    pub mode: PlannerAnalogColorMode,
    pub drive_db: f32,
    pub bbd_stages: u16,
    pub tape_wow_depth: f32,
    pub tape_flutter_depth: f32,
    pub tape_age_damping: f32,
    pub noise_floor_db: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerModStageSpec {
    pub enabled: bool,
    pub kind: PlannerModEffectKind,
    pub insertion: PlannerModInsertionPoint,
    pub lfo_waveform: PlannerLfoWaveform,
    pub tempo_sync: bool,
    pub rate_hz: f32,
    pub sync_division: PlannerSyncNoteDivision,
    pub depth: f32,
    pub feedback: f32,
    pub stereo_phase_deg: f32,
    pub phaser_stages: u8,
    pub chorus_voices: u8,
    pub dimension_cross_mix: f32,
    pub thru_zero_flange: bool,
    pub mix: f32,
}

impl PlannerModStageSpec {
    pub const fn bypassed() -> Self {
        Self {
            enabled: false,
            kind: PlannerModEffectKind::Bypass,
            insertion: PlannerModInsertionPoint::PostDelay,
            lfo_waveform: PlannerLfoWaveform::Sine,
            tempo_sync: false,
            rate_hz: 0.5,
            sync_division: PlannerSyncNoteDivision::Whole,
            depth: 0.0,
            feedback: 0.0,
            stereo_phase_deg: 90.0,
            phaser_stages: 4,
            chorus_voices: 4,
            dimension_cross_mix: 0.5,
            thru_zero_flange: false,
            mix: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerDuckingSpec {
    pub enabled: bool,
    pub use_external_sidechain: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub max_depth_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub sidechain_hpf_hz: f32,
}

impl PlannerDuckingSpec {
    pub const fn bypassed() -> Self {
        Self {
            enabled: false,
            use_external_sidechain: false,
            threshold_db: -18.0,
            ratio: 4.0,
            max_depth_db: -12.0,
            attack_ms: 10.0,
            release_ms: 250.0,
            sidechain_hpf_hz: 120.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerModFxPatch {
    pub schema_version: u32,
    pub patch_id: String,
    pub patch_name_zh: String,
    pub category_zh: String,
    pub interp_mode: PlannerDelayInterpolationMode,
    pub taps: [PlannerDelayTapSpec; MODFX_PLANNER_MAX_TAPS],
    pub feedback: PlannerFeedbackMatrixSpec,
    pub color: PlannerAnalogColorSpec,
    pub mod_stages: [PlannerModStageSpec; MODFX_PLANNER_MOD_STAGES],
    pub ducking: PlannerDuckingSpec,
    pub stereo_width: f32,
    pub dry_wet_mix: f32,
    pub output_trim_db: f32,
}
