use serde::{Deserialize, Serialize};

use super::error::{AnalogTapeDspError, validate_finite_range};

pub const MIN_INPUT_DRIVE_DB: f64 = -18.0;
pub const MAX_INPUT_DRIVE_DB: f64 = 24.0;
pub const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
pub const MAX_OUTPUT_TRIM_DB: f64 = 24.0;
pub const MIN_BIAS_TRIM: f64 = -1.0;
pub const MAX_BIAS_TRIM: f64 = 1.0;
pub const MIN_SATURATION_AMOUNT: f64 = 0.0;
pub const MAX_SATURATION_AMOUNT: f64 = 1.0;
pub const MIN_HEAD_BUMP_DB: f64 = -3.0;
pub const MAX_HEAD_BUMP_DB: f64 = 6.0;
pub const MIN_MODULATION_AMOUNT: f64 = 0.0;
pub const MAX_MODULATION_AMOUNT: f64 = 1.0;
pub const MIN_NOISE_LEVEL_DB: f64 = -96.0;
pub const MAX_NOISE_LEVEL_DB: f64 = -36.0;
pub const MIN_DRY_WET: f64 = 0.0;
pub const MAX_DRY_WET: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TapeSpeedIps {
    Ips7_5,
    Ips15,
    Ips30,
}

impl TapeSpeedIps {
    pub const fn ips_value(self) -> f64 {
        match self {
            Self::Ips7_5 => 7.5,
            Self::Ips15 => 15.0,
            Self::Ips30 => 30.0,
        }
    }

    pub const fn head_bump_freq_hz(self) -> f64 {
        match self {
            Self::Ips7_5 => 45.0,
            Self::Ips15 => 68.0,
            Self::Ips30 => 105.0,
        }
    }

    pub const fn gap_loss_cutoff_hz(self) -> f64 {
        match self {
            Self::Ips7_5 => 12_500.0,
            Self::Ips15 => 18_500.0,
            Self::Ips30 => 24_000.0,
        }
    }

    pub const fn hiss_speed_offset_db(self) -> f64 {
        match self {
            Self::Ips7_5 => 6.0,
            Self::Ips15 => 0.0,
            Self::Ips30 => -6.0,
        }
    }

    pub const fn wow_depth_pct(self) -> f64 {
        match self {
            Self::Ips7_5 => 0.24,
            Self::Ips15 => 0.14,
            Self::Ips30 => 0.08,
        }
    }

    pub const fn flutter_depth_pct(self) -> f64 {
        match self {
            Self::Ips7_5 => 0.14,
            Self::Ips15 => 0.08,
            Self::Ips30 => 0.05,
        }
    }

    pub const fn reel_angular_velocity_rad_s(self) -> f64 {
        match self {
            Self::Ips7_5 => 1.5,
            Self::Ips15 => 3.0,
            Self::Ips30 => 6.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TapeFormulaKind {
    Type456,
    TypeGp9,
    Type250,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TapeEqStandard {
    Nab,
    Ccir,
    Aes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TapeCalibrationLevel {
    RefMinus20Dbfs,
    RefMinus18Dbfs,
    RefMinus14Dbfs,
    RefMinus12Dbfs,
}

impl TapeCalibrationLevel {
    pub const fn reference_dbfs(self) -> f64 {
        match self {
            Self::RefMinus20Dbfs => -20.0,
            Self::RefMinus18Dbfs => -18.0,
            Self::RefMinus14Dbfs => -14.0,
            Self::RefMinus12Dbfs => -12.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TapeHumFrequency {
    Off,
    Hz50,
    Hz60,
}

impl TapeHumFrequency {
    pub const fn freq_hz(self) -> Option<f64> {
        match self {
            Self::Off => None,
            Self::Hz50 => Some(50.0),
            Self::Hz60 => Some(60.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TapeOversamplingMode {
    X1,
    X4,
}

impl TapeOversamplingMode {
    pub const fn factor(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X4 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeFormulaPhysics {
    pub saturation_ms: f64,
    pub coercivity_k: f64,
    pub reversibility_c: f64,
    pub domain_coupling_alpha: f64,
    pub anhysteretic_scale_a: f64,
    pub drive_scale: f64,
    pub bias_offset_scale: f64,
    pub head_bump_freq_hz: f64,
    pub head_bump_q: f64,
    pub gap_loss_cutoff_hz: f64,
    pub nominal_hiss_dbfs: f64,
    pub wow_depth_pct: f64,
    pub flutter_depth_pct: f64,
}

impl TapeFormulaPhysics {
    pub const fn for_combination(formula: TapeFormulaKind, speed: TapeSpeedIps) -> Self {
        let speed_drive_factor = match speed {
            TapeSpeedIps::Ips7_5 => 1.08,
            TapeSpeedIps::Ips15 => 1.0,
            TapeSpeedIps::Ips30 => 0.92,
        };
        let (ms, k, c, alpha, a, base_drive, base_hiss) = match formula {
            TapeFormulaKind::TypeGp9 => (1.35, 0.36, 0.88, 0.08, 0.36, 0.24, -76.0),
            TapeFormulaKind::Type456 => (1.15, 0.44, 0.82, 0.11, 0.30, 0.26, -72.0),
            TapeFormulaKind::Type250 => (1.0, 0.54, 0.78, 0.14, 0.28, 0.26, -68.0),
        };
        Self {
            saturation_ms: ms,
            coercivity_k: k,
            reversibility_c: c,
            domain_coupling_alpha: alpha,
            anhysteretic_scale_a: a,
            drive_scale: base_drive * speed_drive_factor,
            bias_offset_scale: 0.42 * a,
            head_bump_freq_hz: speed.head_bump_freq_hz(),
            head_bump_q: 1.25,
            gap_loss_cutoff_hz: speed.gap_loss_cutoff_hz(),
            nominal_hiss_dbfs: base_hiss + speed.hiss_speed_offset_db(),
            wow_depth_pct: speed.wow_depth_pct(),
            flutter_depth_pct: speed.flutter_depth_pct(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AnalogTapeConfig {
    pub speed: TapeSpeedIps,
    pub formula: TapeFormulaKind,
    pub eq_standard: TapeEqStandard,
    pub calibration: TapeCalibrationLevel,
    pub oversampling: TapeOversamplingMode,
    pub input_drive_db: f64,
    pub output_trim_db: f64,
    pub bias_trim: f64,
    pub saturation_amount: f64,
    pub head_bump_db: f64,
    pub wow_amount: f64,
    pub flutter_amount: f64,
    pub hiss_enabled: bool,
    pub hiss_level_db: f64,
    pub hum_frequency: TapeHumFrequency,
    pub hum_level_db: f64,
    pub dry_wet: f64,
    pub auto_gain_comp: bool,
    pub bypass: bool,
}

impl Default for AnalogTapeConfig {
    fn default() -> Self {
        Self {
            speed: TapeSpeedIps::Ips15,
            formula: TapeFormulaKind::Type456,
            eq_standard: TapeEqStandard::Nab,
            calibration: TapeCalibrationLevel::RefMinus18Dbfs,
            oversampling: TapeOversamplingMode::X4,
            input_drive_db: 0.0,
            output_trim_db: 0.0,
            bias_trim: 0.0,
            saturation_amount: 0.85,
            head_bump_db: 1.5,
            wow_amount: 0.15,
            flutter_amount: 0.10,
            hiss_enabled: true,
            hiss_level_db: -72.0,
            hum_frequency: TapeHumFrequency::Off,
            hum_level_db: -84.0,
            dry_wet: 1.0,
            auto_gain_comp: true,
            bypass: false,
        }
    }
}

impl AnalogTapeConfig {
    pub fn validate(&self) -> Result<(), AnalogTapeDspError> {
        validate_finite_range(
            "input_drive_db",
            self.input_drive_db,
            MIN_INPUT_DRIVE_DB,
            MAX_INPUT_DRIVE_DB,
        )?;
        validate_finite_range(
            "output_trim_db",
            self.output_trim_db,
            MIN_OUTPUT_TRIM_DB,
            MAX_OUTPUT_TRIM_DB,
        )?;
        validate_finite_range("bias_trim", self.bias_trim, MIN_BIAS_TRIM, MAX_BIAS_TRIM)?;
        validate_finite_range(
            "saturation_amount",
            self.saturation_amount,
            MIN_SATURATION_AMOUNT,
            MAX_SATURATION_AMOUNT,
        )?;
        validate_finite_range(
            "head_bump_db",
            self.head_bump_db,
            MIN_HEAD_BUMP_DB,
            MAX_HEAD_BUMP_DB,
        )?;
        validate_finite_range(
            "wow_amount",
            self.wow_amount,
            MIN_MODULATION_AMOUNT,
            MAX_MODULATION_AMOUNT,
        )?;
        validate_finite_range(
            "flutter_amount",
            self.flutter_amount,
            MIN_MODULATION_AMOUNT,
            MAX_MODULATION_AMOUNT,
        )?;
        validate_finite_range(
            "hiss_level_db",
            self.hiss_level_db,
            MIN_NOISE_LEVEL_DB,
            MAX_NOISE_LEVEL_DB,
        )?;
        validate_finite_range(
            "hum_level_db",
            self.hum_level_db,
            MIN_NOISE_LEVEL_DB,
            MAX_NOISE_LEVEL_DB,
        )?;
        validate_finite_range("dry_wet", self.dry_wet, MIN_DRY_WET, MAX_DRY_WET)?;
        Ok(())
    }

    pub const fn physics(&self) -> TapeFormulaPhysics {
        TapeFormulaPhysics::for_combination(self.formula, self.speed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct TapeMeterTelemetry {
    pub input_vu_l: f64,
    pub input_vu_r: f64,
    pub output_vu_l: f64,
    pub output_vu_r: f64,
    pub peak_dbfs_l: f64,
    pub peak_dbfs_r: f64,
    pub overload_l: bool,
    pub overload_r: bool,
    pub reel_angular_velocity_rad_s: f64,
}
