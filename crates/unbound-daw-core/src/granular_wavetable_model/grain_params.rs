use serde::{Deserialize, Serialize};

use super::{GranMorphModelError, sanitize_finite_in_range, validate_finite_in_range};

pub const WAVETABLE_MORPH_POS_MIN: f64 = 0.0;
pub const WAVETABLE_MORPH_POS_MAX: f64 = 1.0;
pub const WARP_AMOUNT_MIN: f64 = -1.0;
pub const WARP_AMOUNT_MAX: f64 = 1.0;
pub const HARMONIC_TILT_MIN: f64 = -2.0;
pub const HARMONIC_TILT_MAX: f64 = 2.0;
pub const ODD_EVEN_BALANCE_MIN: f64 = -1.0;
pub const ODD_EVEN_BALANCE_MAX: f64 = 1.0;

pub const GRAIN_DENSITY_MIN_HZ: f64 = 0.5;
pub const GRAIN_DENSITY_MAX_HZ: f64 = 200.0;
pub const GRAIN_SIZE_MIN_MS: f64 = 5.0;
pub const GRAIN_SIZE_MAX_MS: f64 = 1000.0;
pub const GRAIN_POSITION_MIN: f64 = 0.0;
pub const GRAIN_POSITION_MAX: f64 = 1.0;
pub const GRAIN_POSITION_SPRAY_MIN: f64 = 0.0;
pub const GRAIN_POSITION_SPRAY_MAX: f64 = 1.0;
pub const GRAIN_PITCH_MIN_SEMITONES: f64 = -48.0;
pub const GRAIN_PITCH_MAX_SEMITONES: f64 = 48.0;
pub const GRAIN_PITCH_SPRAY_MIN_CENTS: f64 = 0.0;
pub const GRAIN_PITCH_SPRAY_MAX_CENTS: f64 = 1200.0;
pub const GRAIN_PAN_SPREAD_MIN: f64 = 0.0;
pub const GRAIN_PAN_SPREAD_MAX: f64 = 1.0;
pub const GRAIN_REVERSE_PROB_MIN: f64 = 0.0;
pub const GRAIN_REVERSE_PROB_MAX: f64 = 1.0;
pub const GRAIN_WINDOW_SHAPE_MIN: f64 = 0.0;
pub const GRAIN_WINDOW_SHAPE_MAX: f64 = 1.0;
pub const GRAIN_ENERGY_NORM_MIN: f64 = 0.0;
pub const GRAIN_ENERGY_NORM_MAX: f64 = 1.0;

const DEFAULT_MORPH_POSITION: f64 = 0.25;
const DEFAULT_WARP_AMOUNT: f64 = 0.0;
const DEFAULT_HARMONIC_TILT: f64 = 0.0;
const DEFAULT_ODD_EVEN_BALANCE: f64 = 0.0;

const DEFAULT_DENSITY_HZ: f64 = 24.0;
const DEFAULT_GRAIN_SIZE_MS: f64 = 80.0;
const DEFAULT_POSITION_NORM: f64 = 0.25;
const DEFAULT_POSITION_SPRAY: f64 = 0.15;
const DEFAULT_PITCH_SEMITONES: f64 = 0.0;
const DEFAULT_PITCH_SPRAY_CENTS: f64 = 8.0;
const DEFAULT_PAN_SPREAD: f64 = 0.5;
const DEFAULT_REVERSE_PROB: f64 = 0.0;
const DEFAULT_WINDOW_SHAPE: f64 = 0.5;
const DEFAULT_ENERGY_NORM: f64 = 1.0;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum GrainWindowKind {
    #[default]
    Hann,
    Tukey,
    Blackman,
    Gaussian,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum SpectralInterpMode {
    Linear,
    #[default]
    LogPerceptual,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum HarmonicWarpOp {
    #[default]
    Tilt,
    OddEvenBalance,
    SpectralFold,
    CombFilter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WavetableMorphParams {
    pub morph_position: f64,
    pub interp_mode: SpectralInterpMode,
    pub warp_op: HarmonicWarpOp,
    pub warp_amount: f64,
    pub harmonic_tilt: f64,
    pub odd_even_balance: f64,
    pub zero_phase_align: bool,
}

impl Default for WavetableMorphParams {
    fn default() -> Self {
        Self {
            morph_position: DEFAULT_MORPH_POSITION,
            interp_mode: SpectralInterpMode::LogPerceptual,
            warp_op: HarmonicWarpOp::Tilt,
            warp_amount: DEFAULT_WARP_AMOUNT,
            harmonic_tilt: DEFAULT_HARMONIC_TILT,
            odd_even_balance: DEFAULT_ODD_EVEN_BALANCE,
            zero_phase_align: true,
        }
    }
}

impl WavetableMorphParams {
    pub fn sanitized(&self) -> Self {
        Self {
            morph_position: sanitize_finite_in_range(
                self.morph_position,
                DEFAULT_MORPH_POSITION,
                WAVETABLE_MORPH_POS_MIN,
                WAVETABLE_MORPH_POS_MAX,
            ),
            interp_mode: self.interp_mode,
            warp_op: self.warp_op,
            warp_amount: sanitize_finite_in_range(
                self.warp_amount,
                DEFAULT_WARP_AMOUNT,
                WARP_AMOUNT_MIN,
                WARP_AMOUNT_MAX,
            ),
            harmonic_tilt: sanitize_finite_in_range(
                self.harmonic_tilt,
                DEFAULT_HARMONIC_TILT,
                HARMONIC_TILT_MIN,
                HARMONIC_TILT_MAX,
            ),
            odd_even_balance: sanitize_finite_in_range(
                self.odd_even_balance,
                DEFAULT_ODD_EVEN_BALANCE,
                ODD_EVEN_BALANCE_MIN,
                ODD_EVEN_BALANCE_MAX,
            ),
            zero_phase_align: self.zero_phase_align,
        }
    }

    pub fn validate(&self) -> Result<(), GranMorphModelError> {
        validate_finite_in_range(
            "wavetable.morph_position",
            self.morph_position,
            WAVETABLE_MORPH_POS_MIN,
            WAVETABLE_MORPH_POS_MAX,
        )?;
        validate_finite_in_range(
            "wavetable.warp_amount",
            self.warp_amount,
            WARP_AMOUNT_MIN,
            WARP_AMOUNT_MAX,
        )?;
        validate_finite_in_range(
            "wavetable.harmonic_tilt",
            self.harmonic_tilt,
            HARMONIC_TILT_MIN,
            HARMONIC_TILT_MAX,
        )?;
        validate_finite_in_range(
            "wavetable.odd_even_balance",
            self.odd_even_balance,
            ODD_EVEN_BALANCE_MIN,
            ODD_EVEN_BALANCE_MAX,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrainCloudParams {
    pub density_hz: f64,
    pub grain_size_ms: f64,
    pub position_norm: f64,
    pub position_spray: f64,
    pub pitch_semitones: f64,
    pub pitch_spray_cents: f64,
    pub pan_spread: f64,
    pub reverse_prob: f64,
    pub window_kind: GrainWindowKind,
    pub window_shape: f64,
    pub energy_norm: f64,
}

impl Default for GrainCloudParams {
    fn default() -> Self {
        Self {
            density_hz: DEFAULT_DENSITY_HZ,
            grain_size_ms: DEFAULT_GRAIN_SIZE_MS,
            position_norm: DEFAULT_POSITION_NORM,
            position_spray: DEFAULT_POSITION_SPRAY,
            pitch_semitones: DEFAULT_PITCH_SEMITONES,
            pitch_spray_cents: DEFAULT_PITCH_SPRAY_CENTS,
            pan_spread: DEFAULT_PAN_SPREAD,
            reverse_prob: DEFAULT_REVERSE_PROB,
            window_kind: GrainWindowKind::Hann,
            window_shape: DEFAULT_WINDOW_SHAPE,
            energy_norm: DEFAULT_ENERGY_NORM,
        }
    }
}

impl GrainCloudParams {
    pub fn sanitized(&self) -> Self {
        Self {
            density_hz: sanitize_finite_in_range(
                self.density_hz,
                DEFAULT_DENSITY_HZ,
                GRAIN_DENSITY_MIN_HZ,
                GRAIN_DENSITY_MAX_HZ,
            ),
            grain_size_ms: sanitize_finite_in_range(
                self.grain_size_ms,
                DEFAULT_GRAIN_SIZE_MS,
                GRAIN_SIZE_MIN_MS,
                GRAIN_SIZE_MAX_MS,
            ),
            position_norm: sanitize_finite_in_range(
                self.position_norm,
                DEFAULT_POSITION_NORM,
                GRAIN_POSITION_MIN,
                GRAIN_POSITION_MAX,
            ),
            position_spray: sanitize_finite_in_range(
                self.position_spray,
                DEFAULT_POSITION_SPRAY,
                GRAIN_POSITION_SPRAY_MIN,
                GRAIN_POSITION_SPRAY_MAX,
            ),
            pitch_semitones: sanitize_finite_in_range(
                self.pitch_semitones,
                DEFAULT_PITCH_SEMITONES,
                GRAIN_PITCH_MIN_SEMITONES,
                GRAIN_PITCH_MAX_SEMITONES,
            ),
            pitch_spray_cents: sanitize_finite_in_range(
                self.pitch_spray_cents,
                DEFAULT_PITCH_SPRAY_CENTS,
                GRAIN_PITCH_SPRAY_MIN_CENTS,
                GRAIN_PITCH_SPRAY_MAX_CENTS,
            ),
            pan_spread: sanitize_finite_in_range(
                self.pan_spread,
                DEFAULT_PAN_SPREAD,
                GRAIN_PAN_SPREAD_MIN,
                GRAIN_PAN_SPREAD_MAX,
            ),
            reverse_prob: sanitize_finite_in_range(
                self.reverse_prob,
                DEFAULT_REVERSE_PROB,
                GRAIN_REVERSE_PROB_MIN,
                GRAIN_REVERSE_PROB_MAX,
            ),
            window_kind: self.window_kind,
            window_shape: sanitize_finite_in_range(
                self.window_shape,
                DEFAULT_WINDOW_SHAPE,
                GRAIN_WINDOW_SHAPE_MIN,
                GRAIN_WINDOW_SHAPE_MAX,
            ),
            energy_norm: sanitize_finite_in_range(
                self.energy_norm,
                DEFAULT_ENERGY_NORM,
                GRAIN_ENERGY_NORM_MIN,
                GRAIN_ENERGY_NORM_MAX,
            ),
        }
    }

    pub fn validate(&self) -> Result<(), GranMorphModelError> {
        validate_finite_in_range(
            "grain_cloud.density_hz",
            self.density_hz,
            GRAIN_DENSITY_MIN_HZ,
            GRAIN_DENSITY_MAX_HZ,
        )?;
        validate_finite_in_range(
            "grain_cloud.grain_size_ms",
            self.grain_size_ms,
            GRAIN_SIZE_MIN_MS,
            GRAIN_SIZE_MAX_MS,
        )?;
        validate_finite_in_range(
            "grain_cloud.position_norm",
            self.position_norm,
            GRAIN_POSITION_MIN,
            GRAIN_POSITION_MAX,
        )?;
        validate_finite_in_range(
            "grain_cloud.position_spray",
            self.position_spray,
            GRAIN_POSITION_SPRAY_MIN,
            GRAIN_POSITION_SPRAY_MAX,
        )?;
        validate_finite_in_range(
            "grain_cloud.pitch_semitones",
            self.pitch_semitones,
            GRAIN_PITCH_MIN_SEMITONES,
            GRAIN_PITCH_MAX_SEMITONES,
        )?;
        validate_finite_in_range(
            "grain_cloud.pitch_spray_cents",
            self.pitch_spray_cents,
            GRAIN_PITCH_SPRAY_MIN_CENTS,
            GRAIN_PITCH_SPRAY_MAX_CENTS,
        )?;
        validate_finite_in_range(
            "grain_cloud.pan_spread",
            self.pan_spread,
            GRAIN_PAN_SPREAD_MIN,
            GRAIN_PAN_SPREAD_MAX,
        )?;
        validate_finite_in_range(
            "grain_cloud.reverse_prob",
            self.reverse_prob,
            GRAIN_REVERSE_PROB_MIN,
            GRAIN_REVERSE_PROB_MAX,
        )?;
        validate_finite_in_range(
            "grain_cloud.window_shape",
            self.window_shape,
            GRAIN_WINDOW_SHAPE_MIN,
            GRAIN_WINDOW_SHAPE_MAX,
        )?;
        validate_finite_in_range(
            "grain_cloud.energy_norm",
            self.energy_norm,
            GRAIN_ENERGY_NORM_MIN,
            GRAIN_ENERGY_NORM_MAX,
        )?;
        Ok(())
    }
}
