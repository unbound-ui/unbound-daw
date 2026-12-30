use serde::{Deserialize, Serialize};

use super::{TapeConsoleModelError, sanitize_f32_clamped, validate_f32_range};

pub const MIN_BIAS_TRIM_DB: f32 = -3.0;
pub const MAX_BIAS_TRIM_DB: f32 = 3.0;
pub const DEFAULT_BIAS_TRIM_DB: f32 = 0.0;

pub const MIN_HEAD_GAP_UM: f32 = 1.5;
pub const MAX_HEAD_GAP_UM: f32 = 6.0;
pub const DEFAULT_HEAD_GAP_UM: f32 = 2.5;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum TapeFormula {
    #[default]
    Formula456,
    Formula900,
    FormulaGp9,
    Formula250,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TapeFormulaPhysics {
    pub saturation_magnetization_ms: f32,
    pub domain_density_a: f32,
    pub pinning_k: f32,
    pub reversibility_c: f32,
    pub coupling_alpha: f32,
    pub nominal_flux_nwb_m: f32,
    pub high_freq_rolloff_hz: f32,
    pub noise_floor_dbfs: f32,
}

impl TapeFormula {
    pub const ALL: [Self; 4] = [
        Self::Formula456,
        Self::Formula900,
        Self::FormulaGp9,
        Self::Formula250,
    ];

    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Formula456 => 0,
            Self::Formula900 => 1,
            Self::FormulaGp9 => 2,
            Self::Formula250 => 3,
        }
    }

    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Formula456 => "456",
            Self::Formula900 => "900",
            Self::FormulaGp9 => "GP9",
            Self::Formula250 => "250",
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Formula456 => "456 经典暖厚",
            Self::Formula900 => "900 高输出净空",
            Self::FormulaGp9 => "GP9 现代高磁通",
            Self::Formula250 => "250 复古软饱和",
        }
    }

    #[must_use]
    pub const fn nominal_boost_db(self) -> f32 {
        match self {
            Self::Formula456 => 3.0,
            Self::Formula900 => 6.0,
            Self::FormulaGp9 => 9.0,
            Self::Formula250 => 0.0,
        }
    }

    #[must_use]
    pub const fn physics(self) -> TapeFormulaPhysics {
        match self {
            Self::Formula456 => TapeFormulaPhysics {
                saturation_magnetization_ms: 1.15,
                domain_density_a: 0.42,
                pinning_k: 0.45,
                reversibility_c: 0.28,
                coupling_alpha: 0.015,
                nominal_flux_nwb_m: 250.0,
                high_freq_rolloff_hz: 18500.0,
                noise_floor_dbfs: -66.0,
            },
            Self::Formula900 => TapeFormulaPhysics {
                saturation_magnetization_ms: 1.38,
                domain_density_a: 0.48,
                pinning_k: 0.42,
                reversibility_c: 0.32,
                coupling_alpha: 0.012,
                nominal_flux_nwb_m: 355.0,
                high_freq_rolloff_hz: 19800.0,
                noise_floor_dbfs: -70.0,
            },
            Self::FormulaGp9 => TapeFormulaPhysics {
                saturation_magnetization_ms: 1.62,
                domain_density_a: 0.56,
                pinning_k: 0.38,
                reversibility_c: 0.36,
                coupling_alpha: 0.010,
                nominal_flux_nwb_m: 510.0,
                high_freq_rolloff_hz: 21500.0,
                noise_floor_dbfs: -74.0,
            },
            Self::Formula250 => TapeFormulaPhysics {
                saturation_magnetization_ms: 0.92,
                domain_density_a: 0.34,
                pinning_k: 0.52,
                reversibility_c: 0.22,
                coupling_alpha: 0.022,
                nominal_flux_nwb_m: 185.0,
                high_freq_rolloff_hz: 16200.0,
                noise_floor_dbfs: -62.0,
            },
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum TapeSpeedIps {
    Ips7_5,
    #[default]
    Ips15,
    Ips30,
}

impl TapeSpeedIps {
    pub const ALL: [Self; 3] = [Self::Ips7_5, Self::Ips15, Self::Ips30];

    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Ips7_5 => 0,
            Self::Ips15 => 1,
            Self::Ips30 => 2,
        }
    }

    #[must_use]
    pub const fn ips_value(self) -> f32 {
        match self {
            Self::Ips7_5 => 7.5,
            Self::Ips15 => 15.0,
            Self::Ips30 => 30.0,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Ips7_5 => "7.5 IPS 复古低速",
            Self::Ips15 => "15 IPS 录音棚标准",
            Self::Ips30 => "30 IPS 高保真母带",
        }
    }

    #[must_use]
    pub const fn head_bump_center_hz(self) -> f32 {
        match self {
            Self::Ips7_5 => 55.0,
            Self::Ips15 => 85.0,
            Self::Ips30 => 130.0,
        }
    }

    #[must_use]
    pub const fn head_bump_gain_db(self) -> f32 {
        match self {
            Self::Ips7_5 => 3.8,
            Self::Ips15 => 2.6,
            Self::Ips30 => 1.8,
        }
    }

    #[must_use]
    pub const fn head_bump_q(self) -> f32 {
        match self {
            Self::Ips7_5 => 1.45,
            Self::Ips15 => 1.25,
            Self::Ips30 => 1.05,
        }
    }

    #[must_use]
    pub const fn gap_loss_cutoff_hz(self) -> f32 {
        match self {
            Self::Ips7_5 => 14500.0,
            Self::Ips15 => 19000.0,
            Self::Ips30 => 24000.0,
        }
    }

    #[must_use]
    pub const fn noise_floor_offset_db(self) -> f32 {
        match self {
            Self::Ips7_5 => 2.5,
            Self::Ips15 => 0.0,
            Self::Ips30 => -2.0,
        }
    }

    #[must_use]
    pub fn effective_rolloff_hz(self, formula: TapeFormula, head_gap_um: f32) -> f32 {
        let gap = sanitize_f32_clamped(
            head_gap_um,
            MIN_HEAD_GAP_UM,
            MAX_HEAD_GAP_UM,
            DEFAULT_HEAD_GAP_UM,
        );
        let gap_factor = (DEFAULT_HEAD_GAP_UM / gap).clamp(0.65, 1.35);
        let formula_limit = formula.physics().high_freq_rolloff_hz;
        let speed_limit = self.gap_loss_cutoff_hz() * gap_factor;
        formula_limit.min(speed_limit).clamp(8000.0, 24000.0)
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
pub enum TapeEqStandard {
    #[default]
    Nab,
    Ccir,
    Aes,
}

impl TapeEqStandard {
    pub const ALL: [Self; 3] = [Self::Nab, Self::Ccir, Self::Aes];

    #[must_use]
    pub const fn tag(self) -> u8 {
        match self {
            Self::Nab => 0,
            Self::Ccir => 1,
            Self::Aes => 2,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Nab => "NAB 美标均衡",
            Self::Ccir => "CCIR 欧标均衡",
            Self::Aes => "AES 母带均衡",
        }
    }

    #[must_use]
    pub const fn time_constants_us(self) -> (f32, f32) {
        match self {
            Self::Nab => (3180.0, 50.0),
            Self::Ccir => (0.0, 35.0),
            Self::Aes => (0.0, 17.5),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BiasCalibration {
    pub bias_trim_db: f32,
    pub head_gap_um: f32,
    pub calibration_eq_curve: TapeEqStandard,
}

impl Default for BiasCalibration {
    fn default() -> Self {
        Self {
            bias_trim_db: DEFAULT_BIAS_TRIM_DB,
            head_gap_um: DEFAULT_HEAD_GAP_UM,
            calibration_eq_curve: TapeEqStandard::default(),
        }
    }
}

impl BiasCalibration {
    #[must_use]
    pub fn sanitized(&self) -> Self {
        let mut next = *self;
        next.sanitize_in_place();
        next
    }

    pub fn sanitize_in_place(&mut self) {
        self.bias_trim_db = sanitize_f32_clamped(
            self.bias_trim_db,
            MIN_BIAS_TRIM_DB,
            MAX_BIAS_TRIM_DB,
            DEFAULT_BIAS_TRIM_DB,
        );
        self.head_gap_um = sanitize_f32_clamped(
            self.head_gap_um,
            MIN_HEAD_GAP_UM,
            MAX_HEAD_GAP_UM,
            DEFAULT_HEAD_GAP_UM,
        );
    }

    pub fn validate(&self) -> Result<(), TapeConsoleModelError> {
        validate_f32_range(
            "bias_calibration.bias_trim_db",
            self.bias_trim_db,
            MIN_BIAS_TRIM_DB,
            MAX_BIAS_TRIM_DB,
        )?;
        validate_f32_range(
            "bias_calibration.head_gap_um",
            self.head_gap_um,
            MIN_HEAD_GAP_UM,
            MAX_HEAD_GAP_UM,
        )?;
        Ok(())
    }
}
