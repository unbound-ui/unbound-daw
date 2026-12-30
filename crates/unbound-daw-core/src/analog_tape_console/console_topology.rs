use serde::{Deserialize, Serialize};

use super::tape_formula::{ParameterCopySpec, TapeCalibrationLevel};

pub const MIN_CONSOLE_INPUT_GAIN_DB: f64 = -18.0;
pub const MAX_CONSOLE_INPUT_GAIN_DB: f64 = 24.0;
pub const MIN_CONSOLE_TRANSFORMER_DRIVE: f64 = 0.0;
pub const MAX_CONSOLE_TRANSFORMER_DRIVE: f64 = 1.0;
pub const MIN_CONSOLE_HPF_HZ: f64 = 16.0;
pub const MAX_CONSOLE_HPF_HZ: f64 = 350.0;
pub const MIN_CONSOLE_LPF_HZ: f64 = 3_000.0;
pub const MAX_CONSOLE_LPF_HZ: f64 = 22_000.0;

pub const MIN_CONSOLE_EQ_LOW_HZ: f64 = 20.0;
pub const MAX_CONSOLE_EQ_LOW_HZ: f64 = 600.0;
pub const MIN_CONSOLE_EQ_LOW_MID_HZ: f64 = 120.0;
pub const MAX_CONSOLE_EQ_LOW_MID_HZ: f64 = 3_500.0;
pub const MIN_CONSOLE_EQ_HIGH_MID_HZ: f64 = 600.0;
pub const MAX_CONSOLE_EQ_HIGH_MID_HZ: f64 = 10_000.0;
pub const MIN_CONSOLE_EQ_HIGH_HZ: f64 = 1_500.0;
pub const MAX_CONSOLE_EQ_HIGH_HZ: f64 = 20_000.0;

pub const MIN_CONSOLE_EQ_GAIN_DB: f64 = -18.0;
pub const MAX_CONSOLE_EQ_GAIN_DB: f64 = 18.0;
pub const MIN_CONSOLE_EQ_Q: f64 = 0.3;
pub const MAX_CONSOLE_EQ_Q: f64 = 12.0;

pub const MIN_CONSOLE_COMP_THRESHOLD_DB: f64 = -48.0;
pub const MAX_CONSOLE_COMP_THRESHOLD_DB: f64 = 0.0;
pub const MIN_CONSOLE_COMP_RATIO: f64 = 1.5;
pub const MAX_CONSOLE_COMP_RATIO: f64 = 20.0;
pub const MIN_CONSOLE_COMP_ATTACK_MS: f64 = 0.02;
pub const MAX_CONSOLE_COMP_ATTACK_MS: f64 = 50.0;
pub const MIN_CONSOLE_COMP_RELEASE_MS: f64 = 50.0;
pub const MAX_CONSOLE_COMP_RELEASE_MS: f64 = 3_000.0;
pub const MIN_CONSOLE_COMP_MAKEUP_DB: f64 = -12.0;
pub const MAX_CONSOLE_COMP_MAKEUP_DB: f64 = 24.0;
pub const MIN_CONSOLE_SIDECHAIN_HPF_HZ: f64 = 20.0;
pub const MAX_CONSOLE_SIDECHAIN_HPF_HZ: f64 = 400.0;
pub const MIN_CONSOLE_COMP_MIX: f64 = 0.0;
pub const MAX_CONSOLE_COMP_MIX: f64 = 1.0;

pub const MIN_CONSOLE_CROSSTALK_ISOLATION_DB: f64 = -70.0;
pub const MAX_CONSOLE_CROSSTALK_ISOLATION_DB: f64 = -42.0;
pub const MIN_CONSOLE_OUTPUT_TRIM_DB: f64 = -24.0;
pub const MAX_CONSOLE_OUTPUT_TRIM_DB: f64 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsoleTopologyKind {
    British4000,
    Classic1073,
    AmericanApi,
}

impl ConsoleTopologyKind {
    pub const ALL: [Self; 3] = [Self::British4000, Self::Classic1073, Self::AmericanApi];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::British4000 => "英式 4000 控台",
            Self::Classic1073 => "经典 1073 控台",
            Self::AmericanApi => "美式 API 控台",
        }
    }

    pub const fn summary_zh(self) -> &'static str {
        match self {
            Self::British4000 => "瞬态紧凑精准、均衡切峰利落，搭配前馈 VCA 压限，适合现代混音总线",
            Self::Classic1073 => "输入输出变压器低中频厚实温暖、感应式均衡圆润，适合人声与器乐染色",
            Self::AmericanApi => {
                "中频扎实有冲击力、比例 Q 均衡越提越聚焦，适合鼓组、吉他与节奏型分轨"
            }
        }
    }

    pub const fn default_eq_topology(self) -> ConsoleEqTopology {
        match self {
            Self::British4000 => ConsoleEqTopology::BritishBlack,
            Self::Classic1073 => ConsoleEqTopology::Inductor1073,
            Self::AmericanApi => ConsoleEqTopology::ProportionalQ,
        }
    }

    pub const fn default_comp_mode(self) -> ConsoleCompMode {
        match self {
            Self::British4000 => ConsoleCompMode::Vca,
            Self::Classic1073 => ConsoleCompMode::Optical,
            Self::AmericanApi => ConsoleCompMode::Fet,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsoleSignalOrder {
    PreFilterEqDyn,
    PreFilterDynEq,
}

impl ConsoleSignalOrder {
    pub const ALL: [Self; 2] = [Self::PreFilterEqDyn, Self::PreFilterDynEq];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PreFilterEqDyn => "均衡在前，压限在后",
            Self::PreFilterDynEq => "压限在前，均衡在后",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsoleCompMode {
    Vca,
    Optical,
    Fet,
}

impl ConsoleCompMode {
    pub const ALL: [Self; 3] = [Self::Vca, Self::Optical, Self::Fet];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Vca => "VCA 精准压限",
            Self::Optical => "光电顺滑压限",
            Self::Fet => "FET 高速冲击压限",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsoleEqTopology {
    BritishBlack,
    Inductor1073,
    ProportionalQ,
}

impl ConsoleEqTopology {
    pub const ALL: [Self; 3] = [Self::BritishBlack, Self::Inductor1073, Self::ProportionalQ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::BritishBlack => "英式紧凑均衡",
            Self::Inductor1073 => "感应式阶跃均衡",
            Self::ProportionalQ => "美式比例 Q 均衡",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsoleEqBandMode {
    Shelf,
    Bell,
}

impl ConsoleEqBandMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Shelf => "架式",
            Self::Bell => "钟形",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ConsoleTopologyProfile {
    pub topology: ConsoleTopologyKind,
    pub default_eq_topology: ConsoleEqTopology,
    pub default_comp_mode: ConsoleCompMode,
    pub transformer_even_harmonic_bias: f64,
    pub transformer_odd_harmonic_bias: f64,
    pub transformer_low_flux_cutoff_hz: f64,
    pub proportional_q_kappa: f64,
    pub nominal_crosstalk_isolation_db: f64,
    pub tolerance_gain_drift_db: f64,
    pub tolerance_freq_drift_pct: f64,
}

impl ConsoleTopologyProfile {
    pub const fn for_topology(topology: ConsoleTopologyKind) -> Self {
        match topology {
            ConsoleTopologyKind::British4000 => Self {
                topology,
                default_eq_topology: ConsoleEqTopology::BritishBlack,
                default_comp_mode: ConsoleCompMode::Vca,
                transformer_even_harmonic_bias: 0.12,
                transformer_odd_harmonic_bias: 0.18,
                transformer_low_flux_cutoff_hz: 65.0,
                proportional_q_kappa: 0.15,
                nominal_crosstalk_isolation_db: -62.0,
                tolerance_gain_drift_db: 0.08,
                tolerance_freq_drift_pct: 0.8,
            },
            ConsoleTopologyKind::Classic1073 => Self {
                topology,
                default_eq_topology: ConsoleEqTopology::Inductor1073,
                default_comp_mode: ConsoleCompMode::Optical,
                transformer_even_harmonic_bias: 0.48,
                transformer_odd_harmonic_bias: 0.28,
                transformer_low_flux_cutoff_hz: 145.0,
                proportional_q_kappa: 0.08,
                nominal_crosstalk_isolation_db: -54.0,
                tolerance_gain_drift_db: 0.14,
                tolerance_freq_drift_pct: 1.4,
            },
            ConsoleTopologyKind::AmericanApi => Self {
                topology,
                default_eq_topology: ConsoleEqTopology::ProportionalQ,
                default_comp_mode: ConsoleCompMode::Fet,
                transformer_even_harmonic_bias: 0.30,
                transformer_odd_harmonic_bias: 0.36,
                transformer_low_flux_cutoff_hz: 110.0,
                proportional_q_kappa: 0.85,
                nominal_crosstalk_isolation_db: -58.0,
                tolerance_gain_drift_db: 0.10,
                tolerance_freq_drift_pct: 1.0,
            },
        }
    }

    pub const fn all_profiles() -> [Self; 3] {
        [
            Self::for_topology(ConsoleTopologyKind::British4000),
            Self::for_topology(ConsoleTopologyKind::Classic1073),
            Self::for_topology(ConsoleTopologyKind::AmericanApi),
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsoleFilterParams {
    pub hpf_enabled: bool,
    pub hpf_freq_hz: f64,
    pub lpf_enabled: bool,
    pub lpf_freq_hz: f64,
}

impl Default for ConsoleFilterParams {
    fn default() -> Self {
        Self {
            hpf_enabled: false,
            hpf_freq_hz: 30.0,
            lpf_enabled: false,
            lpf_freq_hz: 18_000.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsoleEqBandParams {
    pub enabled: bool,
    pub mode: ConsoleEqBandMode,
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsoleEqParams {
    pub enabled: bool,
    pub low: ConsoleEqBandParams,
    pub low_mid: ConsoleEqBandParams,
    pub high_mid: ConsoleEqBandParams,
    pub high: ConsoleEqBandParams,
}

impl Default for ConsoleEqParams {
    fn default() -> Self {
        Self {
            enabled: true,
            low: ConsoleEqBandParams {
                enabled: true,
                mode: ConsoleEqBandMode::Shelf,
                freq_hz: 80.0,
                gain_db: 0.0,
                q: 0.7,
            },
            low_mid: ConsoleEqBandParams {
                enabled: true,
                mode: ConsoleEqBandMode::Bell,
                freq_hz: 400.0,
                gain_db: 0.0,
                q: 1.0,
            },
            high_mid: ConsoleEqBandParams {
                enabled: true,
                mode: ConsoleEqBandMode::Bell,
                freq_hz: 2_800.0,
                gain_db: 0.0,
                q: 1.2,
            },
            high: ConsoleEqBandParams {
                enabled: true,
                mode: ConsoleEqBandMode::Shelf,
                freq_hz: 10_000.0,
                gain_db: 0.0,
                q: 0.7,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsoleDynamicsParams {
    pub enabled: bool,
    pub mode: ConsoleCompMode,
    pub threshold_db: f64,
    pub ratio: f64,
    pub all_buttons_mode: bool,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub auto_release: bool,
    pub soft_knee: bool,
    pub makeup_gain_db: f64,
    pub sidechain_hpf_hz: f64,
    pub mix: f64,
}

impl ConsoleDynamicsParams {
    pub const fn for_mode(mode: ConsoleCompMode) -> Self {
        match mode {
            ConsoleCompMode::Vca => Self {
                enabled: true,
                mode,
                threshold_db: -16.0,
                ratio: 4.0,
                all_buttons_mode: false,
                attack_ms: 10.0,
                release_ms: 250.0,
                auto_release: true,
                soft_knee: true,
                makeup_gain_db: 0.0,
                sidechain_hpf_hz: 80.0,
                mix: 1.0,
            },
            ConsoleCompMode::Optical => Self {
                enabled: true,
                mode,
                threshold_db: -18.0,
                ratio: 3.0,
                all_buttons_mode: false,
                attack_ms: 12.0,
                release_ms: 600.0,
                auto_release: true,
                soft_knee: true,
                makeup_gain_db: 0.0,
                sidechain_hpf_hz: 60.0,
                mix: 1.0,
            },
            ConsoleCompMode::Fet => Self {
                enabled: true,
                mode,
                threshold_db: -14.0,
                ratio: 4.0,
                all_buttons_mode: false,
                attack_ms: 0.4,
                release_ms: 180.0,
                auto_release: false,
                soft_knee: false,
                makeup_gain_db: 0.0,
                sidechain_hpf_hz: 90.0,
                mix: 1.0,
            },
        }
    }
}

impl Default for ConsoleDynamicsParams {
    fn default() -> Self {
        Self::for_mode(ConsoleCompMode::Vca)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsoleStripParams {
    pub bypass: bool,
    pub topology: ConsoleTopologyKind,
    pub signal_order: ConsoleSignalOrder,
    pub eq_topology: ConsoleEqTopology,
    pub input_gain_db: f64,
    pub transformer_drive: f64,
    pub phase_invert: bool,
    pub filters: ConsoleFilterParams,
    pub eq: ConsoleEqParams,
    pub dynamics: ConsoleDynamicsParams,
    pub crosstalk_enabled: bool,
    pub crosstalk_isolation_db: f64,
    pub tolerance_drift_enabled: bool,
    pub calibration: TapeCalibrationLevel,
    pub output_trim_db: f64,
}

impl Default for ConsoleStripParams {
    fn default() -> Self {
        Self::for_topology(ConsoleTopologyKind::British4000)
    }
}

impl ConsoleStripParams {
    pub fn for_topology(topology: ConsoleTopologyKind) -> Self {
        let profile = ConsoleTopologyProfile::for_topology(topology);
        Self {
            bypass: false,
            topology,
            signal_order: ConsoleSignalOrder::PreFilterEqDyn,
            eq_topology: profile.default_eq_topology,
            input_gain_db: 0.0,
            transformer_drive: match topology {
                ConsoleTopologyKind::British4000 => 0.20,
                ConsoleTopologyKind::Classic1073 => 0.45,
                ConsoleTopologyKind::AmericanApi => 0.35,
            },
            phase_invert: false,
            filters: ConsoleFilterParams::default(),
            eq: ConsoleEqParams::default(),
            dynamics: ConsoleDynamicsParams::for_mode(profile.default_comp_mode),
            crosstalk_enabled: true,
            crosstalk_isolation_db: profile.nominal_crosstalk_isolation_db,
            tolerance_drift_enabled: true,
            calibration: TapeCalibrationLevel::RefMinus18Dbfs,
            output_trim_db: 0.0,
        }
    }

    pub const fn active_profile(&self) -> ConsoleTopologyProfile {
        ConsoleTopologyProfile::for_topology(self.topology)
    }
}

pub const CONSOLE_PARAMETER_COPY: [ParameterCopySpec; 14] = [
    ParameterCopySpec {
        id: "console.topology",
        label_zh: "控台架构",
        unit_zh: "",
    },
    ParameterCopySpec {
        id: "console.signal_order",
        label_zh: "处理顺序",
        unit_zh: "",
    },
    ParameterCopySpec {
        id: "console.input_gain_db",
        label_zh: "前级输入增益",
        unit_zh: "dB",
    },
    ParameterCopySpec {
        id: "console.transformer_drive",
        label_zh: "变压器磁通激励",
        unit_zh: "%",
    },
    ParameterCopySpec {
        id: "console.hpf_freq_hz",
        label_zh: "高通滤波频点",
        unit_zh: "Hz",
    },
    ParameterCopySpec {
        id: "console.lpf_freq_hz",
        label_zh: "低通滤波频点",
        unit_zh: "Hz",
    },
    ParameterCopySpec {
        id: "console.eq_low",
        label_zh: "低频均衡",
        unit_zh: "dB",
    },
    ParameterCopySpec {
        id: "console.eq_low_mid",
        label_zh: "低中频均衡",
        unit_zh: "dB",
    },
    ParameterCopySpec {
        id: "console.eq_high_mid",
        label_zh: "高中频均衡",
        unit_zh: "dB",
    },
    ParameterCopySpec {
        id: "console.eq_high",
        label_zh: "高频均衡",
        unit_zh: "dB",
    },
    ParameterCopySpec {
        id: "console.comp_threshold_db",
        label_zh: "压限阈值",
        unit_zh: "dB",
    },
    ParameterCopySpec {
        id: "console.comp_ratio",
        label_zh: "压缩比率",
        unit_zh: ":1",
    },
    ParameterCopySpec {
        id: "console.crosstalk_isolation_db",
        label_zh: "声道串扰隔离度",
        unit_zh: "dB",
    },
    ParameterCopySpec {
        id: "console.output_trim_db",
        label_zh: "控台输出修剪",
        unit_zh: "dB",
    },
];
