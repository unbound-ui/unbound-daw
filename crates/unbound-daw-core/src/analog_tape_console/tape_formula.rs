use serde::{Deserialize, Serialize};

pub const MIN_TAPE_INPUT_DRIVE_DB: f64 = -18.0;
pub const MAX_TAPE_INPUT_DRIVE_DB: f64 = 24.0;
pub const MIN_TAPE_OUTPUT_TRIM_DB: f64 = -24.0;
pub const MAX_TAPE_OUTPUT_TRIM_DB: f64 = 24.0;
pub const MIN_TAPE_BIAS_TRIM: f64 = -1.0;
pub const MAX_TAPE_BIAS_TRIM: f64 = 1.0;
pub const MIN_TAPE_SATURATION_AMOUNT: f64 = 0.0;
pub const MAX_TAPE_SATURATION_AMOUNT: f64 = 1.0;
pub const MIN_TAPE_HEAD_BUMP_DB: f64 = -3.0;
pub const MAX_TAPE_HEAD_BUMP_DB: f64 = 6.0;
pub const MIN_TAPE_WOW_AMOUNT: f64 = 0.0;
pub const MAX_TAPE_WOW_AMOUNT: f64 = 1.0;
pub const MIN_TAPE_FLUTTER_AMOUNT: f64 = 0.0;
pub const MAX_TAPE_FLUTTER_AMOUNT: f64 = 1.0;
pub const MIN_TAPE_HISS_LEVEL_DB: f64 = -96.0;
pub const MAX_TAPE_HISS_LEVEL_DB: f64 = -36.0;
pub const MIN_TAPE_HUM_LEVEL_DB: f64 = -96.0;
pub const MAX_TAPE_HUM_LEVEL_DB: f64 = -42.0;
pub const MIN_TAPE_DRY_WET: f64 = 0.0;
pub const MAX_TAPE_DRY_WET: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapeSpeedIps {
    Ips7_5,
    Ips15,
    Ips30,
}

impl TapeSpeedIps {
    pub const ALL: [Self; 3] = [Self::Ips7_5, Self::Ips15, Self::Ips30];

    pub const fn ips_value(self) -> f64 {
        match self {
            Self::Ips7_5 => 7.5,
            Self::Ips15 => 15.0,
            Self::Ips30 => 30.0,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Ips7_5 => "7.5 IPS 浓郁低频",
            Self::Ips15 => "15 IPS 黄金母带",
            Self::Ips30 => "30 IPS 宽频高动态",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Ips7_5 => "7.5 IPS",
            Self::Ips15 => "15 IPS",
            Self::Ips30 => "30 IPS",
        }
    }

    pub const fn recommended_eq_standard(self) -> TapeEqStandard {
        match self {
            Self::Ips7_5 | Self::Ips15 => TapeEqStandard::Nab,
            Self::Ips30 => TapeEqStandard::Aes,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapeFormulaKind {
    Type456,
    TypeGp9,
    Type250,
}

impl TapeFormulaKind {
    pub const ALL: [Self; 3] = [Self::Type456, Self::TypeGp9, Self::Type250];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Type456 => "456 经典暖声",
            Self::TypeGp9 => "GP9 高动态现代",
            Self::Type250 => "250 复古浓郁染色",
        }
    }

    pub const fn summary_zh(self) -> &'static str {
        match self {
            Self::Type456 => "均衡中低频厚度与顺滑磁带压缩，适合鼓总线与常规混音染色",
            Self::TypeGp9 => "高磁通余量、低底噪与清晰高频延伸，适合现代母带润色",
            Self::Type250 => "提早进入饱和并柔和收敛瞬态，呈现浓郁怀旧磁滞质感",
        }
    }

    pub const fn nominal_flux_headroom_db(self) -> f64 {
        match self {
            Self::Type250 => 3.0,
            Self::Type456 => 6.0,
            Self::TypeGp9 => 9.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapeEqStandard {
    Nab,
    Ccir,
    Aes,
}

impl TapeEqStandard {
    pub const ALL: [Self; 3] = [Self::Nab, Self::Ccir, Self::Aes];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Nab => "NAB 美标均衡",
            Self::Ccir => "CCIR 欧标通透",
            Self::Aes => "AES 高速母带",
        }
    }

    pub const fn low_time_constant_us(self) -> f64 {
        match self {
            Self::Nab => 3180.0,
            Self::Ccir => 0.0,
            Self::Aes => 0.0,
        }
    }

    pub const fn high_time_constant_us(self) -> f64 {
        match self {
            Self::Nab => 50.0,
            Self::Ccir => 35.0,
            Self::Aes => 17.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapeCalibrationLevel {
    RefMinus20Dbfs,
    RefMinus18Dbfs,
    RefMinus14Dbfs,
    RefMinus12Dbfs,
}

impl TapeCalibrationLevel {
    pub const ALL: [Self; 4] = [
        Self::RefMinus20Dbfs,
        Self::RefMinus18Dbfs,
        Self::RefMinus14Dbfs,
        Self::RefMinus12Dbfs,
    ];

    pub const fn reference_dbfs(self) -> f64 {
        match self {
            Self::RefMinus20Dbfs => -20.0,
            Self::RefMinus18Dbfs => -18.0,
            Self::RefMinus14Dbfs => -14.0,
            Self::RefMinus12Dbfs => -12.0,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::RefMinus20Dbfs => "0 VU = -20 dBFS（宽余量）",
            Self::RefMinus18Dbfs => "0 VU = -18 dBFS（标准校准）",
            Self::RefMinus14Dbfs => "0 VU = -14 dBFS（温热激励）",
            Self::RefMinus12Dbfs => "0 VU = -12 dBFS（高饱和激励）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HumFrequencyHz {
    Hz50,
    Hz60,
}

impl HumFrequencyHz {
    pub const fn hz(self) -> f64 {
        match self {
            Self::Hz50 => 50.0,
            Self::Hz60 => 60.0,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Hz50 => "50 Hz 电源工频",
            Self::Hz60 => "60 Hz 电源工频",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TapeFormulaProfile {
    pub formula: TapeFormulaKind,
    pub speed: TapeSpeedIps,
    pub saturation_knee_db: f64,
    pub hysteresis_coercivity: f64,
    pub hysteresis_reversibility: f64,
    pub domain_coupling_alpha: f64,
    pub nominal_bias_offset: f64,
    pub head_bump_freq_hz: f64,
    pub head_bump_gain_db: f64,
    pub gap_loss_cutoff_hz: f64,
    pub nominal_hiss_dbfs: f64,
    pub wow_depth_pct: f64,
    pub flutter_depth_pct: f64,
}

impl TapeFormulaProfile {
    pub const fn for_combination(formula: TapeFormulaKind, speed: TapeSpeedIps) -> Self {
        match (formula, speed) {
            (TapeFormulaKind::Type456, TapeSpeedIps::Ips7_5) => Self {
                formula,
                speed,
                saturation_knee_db: 4.5,
                hysteresis_coercivity: 0.42,
                hysteresis_reversibility: 0.24,
                domain_coupling_alpha: 0.016,
                nominal_bias_offset: 0.05,
                head_bump_freq_hz: 45.0,
                head_bump_gain_db: 2.2,
                gap_loss_cutoff_hz: 12_800.0,
                nominal_hiss_dbfs: -66.0,
                wow_depth_pct: 0.14,
                flutter_depth_pct: 0.11,
            },
            (TapeFormulaKind::Type456, TapeSpeedIps::Ips15) => Self {
                formula,
                speed,
                saturation_knee_db: 6.0,
                hysteresis_coercivity: 0.36,
                hysteresis_reversibility: 0.26,
                domain_coupling_alpha: 0.014,
                nominal_bias_offset: 0.0,
                head_bump_freq_hz: 68.0,
                head_bump_gain_db: 1.8,
                gap_loss_cutoff_hz: 17_200.0,
                nominal_hiss_dbfs: -73.0,
                wow_depth_pct: 0.08,
                flutter_depth_pct: 0.06,
            },
            (TapeFormulaKind::Type456, TapeSpeedIps::Ips30) => Self {
                formula,
                speed,
                saturation_knee_db: 7.2,
                hysteresis_coercivity: 0.30,
                hysteresis_reversibility: 0.29,
                domain_coupling_alpha: 0.012,
                nominal_bias_offset: -0.02,
                head_bump_freq_hz: 105.0,
                head_bump_gain_db: 1.1,
                gap_loss_cutoff_hz: 21_000.0,
                nominal_hiss_dbfs: -79.0,
                wow_depth_pct: 0.04,
                flutter_depth_pct: 0.03,
            },
            (TapeFormulaKind::TypeGp9, TapeSpeedIps::Ips7_5) => Self {
                formula,
                speed,
                saturation_knee_db: 7.5,
                hysteresis_coercivity: 0.28,
                hysteresis_reversibility: 0.34,
                domain_coupling_alpha: 0.011,
                nominal_bias_offset: 0.02,
                head_bump_freq_hz: 46.0,
                head_bump_gain_db: 1.7,
                gap_loss_cutoff_hz: 14_200.0,
                nominal_hiss_dbfs: -70.0,
                wow_depth_pct: 0.12,
                flutter_depth_pct: 0.09,
            },
            (TapeFormulaKind::TypeGp9, TapeSpeedIps::Ips15) => Self {
                formula,
                speed,
                saturation_knee_db: 9.0,
                hysteresis_coercivity: 0.24,
                hysteresis_reversibility: 0.36,
                domain_coupling_alpha: 0.009,
                nominal_bias_offset: 0.0,
                head_bump_freq_hz: 70.0,
                head_bump_gain_db: 1.3,
                gap_loss_cutoff_hz: 18_800.0,
                nominal_hiss_dbfs: -76.5,
                wow_depth_pct: 0.07,
                flutter_depth_pct: 0.05,
            },
            (TapeFormulaKind::TypeGp9, TapeSpeedIps::Ips30) => Self {
                formula,
                speed,
                saturation_knee_db: 10.5,
                hysteresis_coercivity: 0.20,
                hysteresis_reversibility: 0.40,
                domain_coupling_alpha: 0.008,
                nominal_bias_offset: -0.01,
                head_bump_freq_hz: 108.0,
                head_bump_gain_db: 0.8,
                gap_loss_cutoff_hz: 22_000.0,
                nominal_hiss_dbfs: -82.0,
                wow_depth_pct: 0.035,
                flutter_depth_pct: 0.025,
            },
            (TapeFormulaKind::Type250, TapeSpeedIps::Ips7_5) => Self {
                formula,
                speed,
                saturation_knee_db: 2.2,
                hysteresis_coercivity: 0.56,
                hysteresis_reversibility: 0.17,
                domain_coupling_alpha: 0.022,
                nominal_bias_offset: 0.09,
                head_bump_freq_hz: 44.0,
                head_bump_gain_db: 2.8,
                gap_loss_cutoff_hz: 11_400.0,
                nominal_hiss_dbfs: -62.0,
                wow_depth_pct: 0.18,
                flutter_depth_pct: 0.14,
            },
            (TapeFormulaKind::Type250, TapeSpeedIps::Ips15) => Self {
                formula,
                speed,
                saturation_knee_db: 3.4,
                hysteresis_coercivity: 0.49,
                hysteresis_reversibility: 0.19,
                domain_coupling_alpha: 0.019,
                nominal_bias_offset: 0.04,
                head_bump_freq_hz: 66.0,
                head_bump_gain_db: 2.3,
                gap_loss_cutoff_hz: 15_600.0,
                nominal_hiss_dbfs: -68.5,
                wow_depth_pct: 0.11,
                flutter_depth_pct: 0.08,
            },
            (TapeFormulaKind::Type250, TapeSpeedIps::Ips30) => Self {
                formula,
                speed,
                saturation_knee_db: 4.6,
                hysteresis_coercivity: 0.43,
                hysteresis_reversibility: 0.22,
                domain_coupling_alpha: 0.016,
                nominal_bias_offset: 0.01,
                head_bump_freq_hz: 102.0,
                head_bump_gain_db: 1.5,
                gap_loss_cutoff_hz: 19_200.0,
                nominal_hiss_dbfs: -74.5,
                wow_depth_pct: 0.055,
                flutter_depth_pct: 0.04,
            },
        }
    }

    pub const fn all_profiles() -> [Self; 9] {
        [
            Self::for_combination(TapeFormulaKind::Type456, TapeSpeedIps::Ips7_5),
            Self::for_combination(TapeFormulaKind::Type456, TapeSpeedIps::Ips15),
            Self::for_combination(TapeFormulaKind::Type456, TapeSpeedIps::Ips30),
            Self::for_combination(TapeFormulaKind::TypeGp9, TapeSpeedIps::Ips7_5),
            Self::for_combination(TapeFormulaKind::TypeGp9, TapeSpeedIps::Ips15),
            Self::for_combination(TapeFormulaKind::TypeGp9, TapeSpeedIps::Ips30),
            Self::for_combination(TapeFormulaKind::Type250, TapeSpeedIps::Ips7_5),
            Self::for_combination(TapeFormulaKind::Type250, TapeSpeedIps::Ips15),
            Self::for_combination(TapeFormulaKind::Type250, TapeSpeedIps::Ips30),
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TapeMachineParams {
    pub bypass: bool,
    pub speed: TapeSpeedIps,
    pub formula: TapeFormulaKind,
    pub eq_standard: TapeEqStandard,
    pub calibration: TapeCalibrationLevel,
    pub input_drive_db: f64,
    pub output_trim_db: f64,
    pub bias_trim: f64,
    pub saturation_amount: f64,
    pub head_bump_db: f64,
    pub wow_amount: f64,
    pub flutter_amount: f64,
    pub noise_enabled: bool,
    pub hiss_level_db: f64,
    pub hum_level_db: f64,
    pub hum_freq: HumFrequencyHz,
    pub dry_wet: f64,
    pub auto_gain_comp: bool,
}

impl Default for TapeMachineParams {
    fn default() -> Self {
        Self::for_formula_and_speed(TapeFormulaKind::Type456, TapeSpeedIps::Ips15)
    }
}

impl TapeMachineParams {
    pub const fn for_formula_and_speed(formula: TapeFormulaKind, speed: TapeSpeedIps) -> Self {
        let profile = TapeFormulaProfile::for_combination(formula, speed);
        Self {
            bypass: false,
            speed,
            formula,
            eq_standard: speed.recommended_eq_standard(),
            calibration: TapeCalibrationLevel::RefMinus18Dbfs,
            input_drive_db: 0.0,
            output_trim_db: 0.0,
            bias_trim: 0.0,
            saturation_amount: 0.45,
            head_bump_db: 0.0,
            wow_amount: 0.15,
            flutter_amount: 0.10,
            noise_enabled: true,
            hiss_level_db: profile.nominal_hiss_dbfs,
            hum_level_db: MIN_TAPE_HUM_LEVEL_DB,
            hum_freq: HumFrequencyHz::Hz50,
            dry_wet: 1.0,
            auto_gain_comp: true,
        }
    }

    pub const fn active_profile(&self) -> TapeFormulaProfile {
        TapeFormulaProfile::for_combination(self.formula, self.speed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParameterCopySpec {
    pub id: &'static str,
    pub label_zh: &'static str,
    pub unit_zh: &'static str,
}

pub const TAPE_PARAMETER_COPY: [ParameterCopySpec; 12] = [
    ParameterCopySpec {
        id: "tape.speed",
        label_zh: "走带速度",
        unit_zh: "IPS",
    },
    ParameterCopySpec {
        id: "tape.formula",
        label_zh: "磁带配方",
        unit_zh: "",
    },
    ParameterCopySpec {
        id: "tape.eq_standard",
        label_zh: "预加重标准",
        unit_zh: "",
    },
    ParameterCopySpec {
        id: "tape.calibration",
        label_zh: "基准电平校准",
        unit_zh: "dBFS",
    },
    ParameterCopySpec {
        id: "tape.input_drive_db",
        label_zh: "输入激励",
        unit_zh: "dB",
    },
    ParameterCopySpec {
        id: "tape.output_trim_db",
        label_zh: "输出修剪",
        unit_zh: "dB",
    },
    ParameterCopySpec {
        id: "tape.bias_trim",
        label_zh: "偏磁微调",
        unit_zh: "",
    },
    ParameterCopySpec {
        id: "tape.saturation_amount",
        label_zh: "磁滞饱和度",
        unit_zh: "%",
    },
    ParameterCopySpec {
        id: "tape.head_bump_db",
        label_zh: "磁头低频共振",
        unit_zh: "dB",
    },
    ParameterCopySpec {
        id: "tape.wow_amount",
        label_zh: "慢速抖晃",
        unit_zh: "%",
    },
    ParameterCopySpec {
        id: "tape.flutter_amount",
        label_zh: "快速颤动",
        unit_zh: "%",
    },
    ParameterCopySpec {
        id: "tape.hiss_level_db",
        label_zh: "磁带嘶声底噪",
        unit_zh: "dBFS",
    },
];
