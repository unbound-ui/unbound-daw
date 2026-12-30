use super::error::FmAdditiveModelError;
use super::{FM_OPERATOR_COUNT, sanitize_finite_clamp, sanitize_phase_norm};

pub const FM_RATIO_MIN: f32 = 0.0625;
pub const FM_RATIO_MAX: f32 = 64.0;
pub const FM_FIXED_HZ_MIN: f32 = 0.5;
pub const FM_FIXED_HZ_MAX: f32 = 20_000.0;
pub const FM_DETUNE_CENTS_MIN: f32 = -1200.0;
pub const FM_DETUNE_CENTS_MAX: f32 = 1200.0;
pub const FM_OUTPUT_LEVEL_MIN: f32 = 0.0;
pub const FM_OUTPUT_LEVEL_MAX: f32 = 2.0;
pub const FM_PAN_MIN: f32 = -1.0;
pub const FM_PAN_MAX: f32 = 1.0;
pub const FM_FEEDBACK_MIN: f32 = -4.0;
pub const FM_FEEDBACK_MAX: f32 = 4.0;
pub const FM_FEEDBACK_DAMPING_MIN: f32 = 0.5;
pub const FM_FEEDBACK_DAMPING_MAX: f32 = 2.5;
pub const FM_MOD_DEPTH_MIN: f32 = -4.0;
pub const FM_MOD_DEPTH_MAX: f32 = 4.0;
pub const FM_CARRIER_MIX_MIN: f32 = 0.0;
pub const FM_CARRIER_MIX_MAX: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FmModulationMode {
    PhaseMod,
    ThruZeroLinearFm,
    RingMod,
}

impl FmModulationMode {
    pub const fn discriminant_u8(self) -> u8 {
        match self {
            Self::PhaseMod => 0,
            Self::ThruZeroLinearFm => 1,
            Self::RingMod => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OperatorWaveform {
    Sine,
    BandlimitedSaw,
    BandlimitedSquare,
    Triangle,
    HalfSine,
    AbsSine,
    EvenHarmonicSine,
    OddHarmonicPulse,
}

impl OperatorWaveform {
    pub const fn discriminant_u8(self) -> u8 {
        match self {
            Self::Sine => 0,
            Self::BandlimitedSaw => 1,
            Self::BandlimitedSquare => 2,
            Self::Triangle => 3,
            Self::HalfSine => 4,
            Self::AbsSine => 5,
            Self::EvenHarmonicSine => 6,
            Self::OddHarmonicPulse => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OperatorFreqMode {
    Ratio,
    FixedHz,
}

impl OperatorFreqMode {
    pub const fn discriminant_u8(self) -> u8 {
        match self {
            Self::Ratio => 0,
            Self::FixedHz => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FmOperatorSpec {
    pub enabled: bool,
    pub waveform: OperatorWaveform,
    pub mod_mode: FmModulationMode,
    pub freq_mode: OperatorFreqMode,
    pub ratio: f32,
    pub fixed_hz: f32,
    pub detune_cents: f32,
    pub phase_offset_norm: f32,
    pub output_level: f32,
    pub pan: f32,
    pub self_feedback: f32,
    pub feedback_damping: f32,
    pub velocity_sensitivity: f32,
    pub key_tracking: f32,
}

impl Default for FmOperatorSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            waveform: OperatorWaveform::Sine,
            mod_mode: FmModulationMode::PhaseMod,
            freq_mode: OperatorFreqMode::Ratio,
            ratio: 1.0,
            fixed_hz: 440.0,
            detune_cents: 0.0,
            phase_offset_norm: 0.0,
            output_level: 1.0,
            pan: 0.0,
            self_feedback: 0.0,
            feedback_damping: 1.0,
            velocity_sensitivity: 0.5,
            key_tracking: 1.0,
        }
    }
}

impl FmOperatorSpec {
    pub fn disabled_default() -> Self {
        Self {
            enabled: false,
            output_level: 0.0,
            ..Self::default()
        }
    }

    pub fn sanitize(&mut self) {
        self.ratio = sanitize_finite_clamp(self.ratio, FM_RATIO_MIN, FM_RATIO_MAX, 1.0);
        self.fixed_hz =
            sanitize_finite_clamp(self.fixed_hz, FM_FIXED_HZ_MIN, FM_FIXED_HZ_MAX, 440.0);
        self.detune_cents = sanitize_finite_clamp(
            self.detune_cents,
            FM_DETUNE_CENTS_MIN,
            FM_DETUNE_CENTS_MAX,
            0.0,
        );
        self.phase_offset_norm = sanitize_phase_norm(self.phase_offset_norm);
        self.output_level = sanitize_finite_clamp(
            self.output_level,
            FM_OUTPUT_LEVEL_MIN,
            FM_OUTPUT_LEVEL_MAX,
            0.0,
        );
        self.pan = sanitize_finite_clamp(self.pan, FM_PAN_MIN, FM_PAN_MAX, 0.0);
        self.self_feedback =
            sanitize_finite_clamp(self.self_feedback, FM_FEEDBACK_MIN, FM_FEEDBACK_MAX, 0.0);
        self.feedback_damping = sanitize_finite_clamp(
            self.feedback_damping,
            FM_FEEDBACK_DAMPING_MIN,
            FM_FEEDBACK_DAMPING_MAX,
            1.0,
        );
        self.velocity_sensitivity = sanitize_finite_clamp(self.velocity_sensitivity, 0.0, 1.0, 0.5);
        self.key_tracking = sanitize_finite_clamp(self.key_tracking, 0.0, 1.0, 1.0);
    }

    pub fn validate(&self) -> Result<(), FmAdditiveModelError> {
        let checks = [
            (self.ratio, "operator.ratio"),
            (self.fixed_hz, "operator.fixed_hz"),
            (self.detune_cents, "operator.detune_cents"),
            (self.phase_offset_norm, "operator.phase_offset_norm"),
            (self.output_level, "operator.output_level"),
            (self.pan, "operator.pan"),
            (self.self_feedback, "operator.self_feedback"),
            (self.feedback_damping, "operator.feedback_damping"),
            (self.velocity_sensitivity, "operator.velocity_sensitivity"),
            (self.key_tracking, "operator.key_tracking"),
        ];
        for (value, field) in checks {
            if !value.is_finite() {
                return Err(FmAdditiveModelError::NonFiniteParameter { field });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FmRoutingMatrix {
    pub mod_depths: [[f32; FM_OPERATOR_COUNT]; FM_OPERATOR_COUNT],
    pub carrier_mix: [f32; FM_OPERATOR_COUNT],
}

impl Default for FmRoutingMatrix {
    fn default() -> Self {
        let mut carrier_mix = [0.0; FM_OPERATOR_COUNT];
        carrier_mix[0] = 1.0;
        Self {
            mod_depths: [[0.0; FM_OPERATOR_COUNT]; FM_OPERATOR_COUNT],
            carrier_mix,
        }
    }
}

impl FmRoutingMatrix {
    pub fn sanitize(&mut self) {
        for row in &mut self.mod_depths {
            for cell in row {
                *cell = sanitize_finite_clamp(*cell, FM_MOD_DEPTH_MIN, FM_MOD_DEPTH_MAX, 0.0);
            }
        }
        for gain in &mut self.carrier_mix {
            *gain = sanitize_finite_clamp(*gain, FM_CARRIER_MIX_MIN, FM_CARRIER_MIX_MAX, 0.0);
        }
    }

    pub fn validate(&self) -> Result<(), FmAdditiveModelError> {
        for row in &self.mod_depths {
            for &cell in row {
                if !cell.is_finite() {
                    return Err(FmAdditiveModelError::NonFiniteParameter {
                        field: "matrix.mod_depths",
                    });
                }
            }
        }
        for &gain in &self.carrier_mix {
            if !gain.is_finite() {
                return Err(FmAdditiveModelError::NonFiniteParameter {
                    field: "matrix.carrier_mix",
                });
            }
        }
        Ok(())
    }
}
