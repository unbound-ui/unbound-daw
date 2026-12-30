use serde::{Deserialize, Serialize};
use unbound_daw_core::automation::LfoWaveform;
use unbound_daw_core::sampler_mastering::MacroCurve;

use crate::smoother::flush_denormal;

pub const MAX_TRACK_MOD_SOURCES: usize = 16;
pub const MAX_TRACK_MOD_ROUTES: usize = 64;
pub const MAX_STEP_MOD_STEPS: usize = 32;
pub const MOD_TELEMETRY_SLOTS: usize = 64;
pub const TRACK_MACRO_SLOT_COUNT: usize = 8;
pub const MAX_BINDINGS_PER_MACRO: usize = 16;
pub const NO_VIA_SOURCE: u8 = u8::MAX;
pub const MPE_AXIS_COUNT: usize = 8;

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const MIN_BPM: f64 = 20.0;
pub const MAX_BPM: f64 = 400.0;
pub const MIN_LFO_RATE_HZ: f64 = 0.01;
pub const MAX_LFO_RATE_HZ: f64 = 100.0;
pub const MIN_ENV_TIME_MS: f64 = 0.1;
pub const MAX_ENV_TIME_MS: f64 = 5_000.0;
pub const MIN_ENV_SENSITIVITY_DB: f64 = -48.0;
pub const MAX_ENV_SENSITIVITY_DB: f64 = 48.0;
pub const MIN_SMOOTH_MS: f64 = 0.0;
pub const MAX_SMOOTH_MS: f64 = 2_000.0;
pub const MAX_STEP_SWING: f64 = 0.45;
pub const MIN_MOD_DEPTH: f64 = -1.0;
pub const MAX_MOD_DEPTH: f64 = 1.0;
pub const DEFAULT_TARGET_SMOOTH_MS: f64 = 5.0;

#[inline]
pub fn sanitize_unit(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    flush_denormal(value.clamp(0.0, 1.0))
}

#[inline]
pub fn sanitize_bipolar(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    flush_denormal(value.clamp(-1.0, 1.0))
}

#[inline]
pub fn sanitize_range(value: f64, min: f64, max: f64) -> f64 {
    if !value.is_finite() {
        return min;
    }
    flush_denormal(value.clamp(min, max))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModPolarity {
    Unipolar,
    Bipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModCurveKind {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
}

impl ModCurveKind {
    pub const fn from_core_macro_curve(curve: MacroCurve) -> Self {
        match curve {
            MacroCurve::Linear | MacroCurve::Bipolar => Self::Linear,
            MacroCurve::Logarithmic => Self::Logarithmic,
        }
    }

    #[inline]
    pub fn apply_unit(self, value: f64) -> f64 {
        let x = sanitize_unit(value);
        let y = match self {
            Self::Linear => x,
            Self::Exponential => x * x,
            Self::Logarithmic => x.sqrt(),
            Self::SCurve => x * x * (3.0 - 2.0 * x),
        };
        sanitize_unit(y)
    }

    #[inline]
    pub fn apply(self, value: f64, polarity: ModPolarity) -> f64 {
        match polarity {
            ModPolarity::Unipolar => self.apply_unit(value),
            ModPolarity::Bipolar => {
                let clamped = sanitize_bipolar(value);
                let mag = self.apply_unit(clamped.abs());
                sanitize_bipolar(clamped.signum() * mag)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    DottedQuarter,
    DottedEighth,
    TripletQuarter,
    TripletEighth,
    TripletSixteenth,
}

impl SyncDivision {
    #[inline]
    pub const fn beats(self) -> f64 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::ThirtySecond => 0.125,
            Self::DottedQuarter => 1.5,
            Self::DottedEighth => 0.75,
            Self::TripletQuarter => 2.0 / 3.0,
            Self::TripletEighth => 1.0 / 3.0,
            Self::TripletSixteenth => 1.0 / 6.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MpeAxis {
    ChannelPressure,
    PolyAftertouch,
    SlideCc74,
    PitchBend,
    Velocity,
    ReleaseVelocity,
    KeyTrack,
    ModWheelCc1,
}

impl MpeAxis {
    #[inline]
    pub const fn is_bipolar(self) -> bool {
        matches!(self, Self::PitchBend)
    }

    #[inline]
    pub const fn index(self) -> usize {
        match self {
            Self::ChannelPressure => 0,
            Self::PolyAftertouch => 1,
            Self::SlideCc74 => 2,
            Self::PitchBend => 3,
            Self::Velocity => 4,
            Self::ReleaseVelocity => 5,
            Self::KeyTrack => 6,
            Self::ModWheelCc1 => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MpeInputFrame {
    pub channel_pressure: f64,
    pub poly_aftertouch: f64,
    pub slide_cc74: f64,
    pub pitch_bend: f64,
    pub velocity: f64,
    pub release_velocity: f64,
    pub key_track: f64,
    pub mod_wheel_cc1: f64,
}

impl MpeInputFrame {
    pub const fn zeroed() -> Self {
        Self {
            channel_pressure: 0.0,
            poly_aftertouch: 0.0,
            slide_cc74: 0.0,
            pitch_bend: 0.0,
            velocity: 0.0,
            release_velocity: 0.0,
            key_track: 0.0,
            mod_wheel_cc1: 0.0,
        }
    }

    #[inline]
    pub fn axis_value(&self, axis: MpeAxis) -> f64 {
        match axis {
            MpeAxis::ChannelPressure => sanitize_unit(self.channel_pressure),
            MpeAxis::PolyAftertouch => sanitize_unit(self.poly_aftertouch),
            MpeAxis::SlideCc74 => sanitize_unit(self.slide_cc74),
            MpeAxis::PitchBend => sanitize_bipolar(self.pitch_bend),
            MpeAxis::Velocity => sanitize_unit(self.velocity),
            MpeAxis::ReleaseVelocity => sanitize_unit(self.release_velocity),
            MpeAxis::KeyTrack => sanitize_unit(self.key_track),
            MpeAxis::ModWheelCc1 => sanitize_unit(self.mod_wheel_cc1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModScope {
    TrackControlRate,
    PolyPerVoice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ModTargetKey {
    pub node_idx: u8,
    pub param_hash: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModTargetDescriptor {
    pub node_idx: u8,
    pub param_hash: u64,
    pub base_norm: f64,
    pub param_min: f64,
    pub param_max: f64,
    pub param_log_scale: bool,
    pub smooth_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[expect(clippy::large_enum_variant)]
pub enum ModSourceConfig {
    Lfo {
        waveform: LfoWaveform,
        rate_hz: f64,
        sync_bpm: bool,
        sync_division: SyncDivision,
        phase_offset: f64,
        retrigger: bool,
        smooth_ms: f64,
        polarity: ModPolarity,
        seed: u64,
    },
    EnvelopeFollower {
        attack_ms: f64,
        release_ms: f64,
        sensitivity_db: f64,
        low_cut_hz: f64,
        high_cut_hz: f64,
    },
    StepModulator {
        step_count: u8,
        steps: [f64; MAX_STEP_MOD_STEPS],
        sync_division: SyncDivision,
        swing: f64,
        smooth_ms: f64,
        polarity: ModPolarity,
    },
    Mpe {
        axis: MpeAxis,
        curve: ModCurveKind,
        smooth_ms: f64,
    },
    Macro {
        slot_index: u8,
    },
    RandomWalk {
        rate_hz: f64,
        sync_bpm: bool,
        sync_division: SyncDivision,
        slew_ms: f64,
        seed: u64,
        polarity: ModPolarity,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModRouteConfig {
    pub source_idx: u8,
    pub via_source_idx: Option<u8>,
    pub target_node_idx: u8,
    pub target_param_hash: u64,
    pub param_min: f64,
    pub param_max: f64,
    pub param_log_scale: bool,
    pub depth: f64,
    pub polarity: ModPolarity,
    pub curve: ModCurveKind,
    pub scope: ModScope,
    pub enabled: bool,
}
