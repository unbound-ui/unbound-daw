use serde::{Deserialize, Serialize};

use super::error::{ConsoleStripError, validate_finite_range};

pub const MIN_DRIVE_DB: f64 = -12.0;
pub const MAX_DRIVE_DB: f64 = 24.0;
pub const MIN_TRIM_DB: f64 = -24.0;
pub const MAX_TRIM_DB: f64 = 24.0;
pub const MIN_HPF_HZ: f64 = 16.0;
pub const MAX_HPF_HZ: f64 = 350.0;
pub const MIN_LPF_HZ: f64 = 3_000.0;
pub const MAX_LPF_HZ: f64 = 22_000.0;
pub const MIN_EQ_FREQ_HZ: f64 = 20.0;
pub const MAX_EQ_FREQ_HZ: f64 = 20_000.0;
pub const MIN_EQ_GAIN_DB: f64 = -18.0;
pub const MAX_EQ_GAIN_DB: f64 = 18.0;
pub const MIN_EQ_Q: f64 = 0.3;
pub const MAX_EQ_Q: f64 = 12.0;
pub const MIN_THRESHOLD_DB: f64 = -60.0;
pub const MAX_THRESHOLD_DB: f64 = 0.0;
pub const MIN_RATIO: f64 = 1.0;
pub const MAX_RATIO: f64 = 20.0;
pub const MIN_ATTACK_MS: f64 = 0.02;
pub const MAX_ATTACK_MS: f64 = 100.0;
pub const MIN_RELEASE_MS: f64 = 20.0;
pub const MAX_RELEASE_MS: f64 = 3_000.0;
pub const MIN_KNEE_DB: f64 = 0.0;
pub const MAX_KNEE_DB: f64 = 24.0;
pub const MIN_SIDECHAIN_HPF_HZ: f64 = 20.0;
pub const MAX_SIDECHAIN_HPF_HZ: f64 = 400.0;
pub const MIN_MAKEUP_GAIN_DB: f64 = -12.0;
pub const MAX_MAKEUP_GAIN_DB: f64 = 24.0;
pub const MIN_GATE_THRESHOLD_DB: f64 = -80.0;
pub const MAX_GATE_THRESHOLD_DB: f64 = 0.0;
pub const MIN_GATE_RANGE_DB: f64 = -80.0;
pub const MAX_GATE_RANGE_DB: f64 = 0.0;
pub const MIN_GATE_ATTACK_MS: f64 = 0.05;
pub const MAX_GATE_ATTACK_MS: f64 = 50.0;
pub const MIN_GATE_RELEASE_MS: f64 = 10.0;
pub const MAX_GATE_RELEASE_MS: f64 = 2_000.0;
pub const MIN_CROSSTALK_ISOLATION_DB: f64 = -70.0;
pub const MAX_CROSSTALK_ISOLATION_DB: f64 = -42.0;
pub const ORDER_CROSSFADE_FRAMES: usize = 64;
pub const DEFAULT_CONSOLE_STRIP_SEED: u64 = 0xC050_1E57_4950_0001;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsoleTopologyKind {
    British4000,
    Classic1073,
    AmericanApi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsoleSignalOrder {
    PreFilterEqDyn,
    PreFilterDynEq,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsoleCompMode {
    Vca,
    Optical,
    Fet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsoleEqTopology {
    BritishBlack,
    Inductor1073,
    ProportionalQ,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsoleCalibrationLevel {
    RefMinus20Dbfs,
    RefMinus18Dbfs,
    RefMinus14Dbfs,
    RefMinus12Dbfs,
}

impl ConsoleCalibrationLevel {
    pub const fn reference_dbfs(self) -> f64 {
        match self {
            Self::RefMinus20Dbfs => -20.0,
            Self::RefMinus18Dbfs => -18.0,
            Self::RefMinus14Dbfs => -14.0,
            Self::RefMinus12Dbfs => -12.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EqBandShape {
    Bell,
    LowShelf,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FetRatioStep {
    Ratio4,
    Ratio8,
    Ratio12,
    Ratio20,
    AllButtons,
}

impl FetRatioStep {
    pub const fn effective_ratio(self) -> f64 {
        match self {
            Self::Ratio4 => 4.0,
            Self::Ratio8 => 8.0,
            Self::Ratio12 => 12.0,
            Self::Ratio20 => 20.0,
            Self::AllButtons => 16.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TransformerConfig {
    pub enabled: bool,
    pub drive_db: f64,
    pub input_trim_db: f64,
}

impl TransformerConfig {
    pub fn validate(&self) -> Result<(), ConsoleStripError> {
        validate_finite_range(
            "transformer.drive_db",
            self.drive_db,
            MIN_DRIVE_DB,
            MAX_DRIVE_DB,
        )?;
        validate_finite_range(
            "transformer.input_trim_db",
            self.input_trim_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FilterSectionConfig {
    pub hpf_enabled: bool,
    pub hpf_freq_hz: f64,
    pub lpf_enabled: bool,
    pub lpf_freq_hz: f64,
}

impl FilterSectionConfig {
    pub fn validate(&self) -> Result<(), ConsoleStripError> {
        validate_finite_range(
            "filters.hpf_freq_hz",
            self.hpf_freq_hz,
            MIN_HPF_HZ,
            MAX_HPF_HZ,
        )?;
        validate_finite_range(
            "filters.lpf_freq_hz",
            self.lpf_freq_hz,
            MIN_LPF_HZ,
            MAX_LPF_HZ,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EqBandConfig {
    pub enabled: bool,
    pub freq_hz: f64,
    pub gain_db: f64,
    pub q: f64,
    pub shape: EqBandShape,
}

impl EqBandConfig {
    pub fn validate(&self, prefix: &'static str) -> Result<(), ConsoleStripError> {
        let (freq_name, gain_name, q_name) = match prefix {
            "eq.low" => ("eq.low.freq_hz", "eq.low.gain_db", "eq.low.q"),
            "eq.low_mid" => ("eq.low_mid.freq_hz", "eq.low_mid.gain_db", "eq.low_mid.q"),
            "eq.high_mid" => (
                "eq.high_mid.freq_hz",
                "eq.high_mid.gain_db",
                "eq.high_mid.q",
            ),
            _ => ("eq.high.freq_hz", "eq.high.gain_db", "eq.high.q"),
        };
        validate_finite_range(freq_name, self.freq_hz, MIN_EQ_FREQ_HZ, MAX_EQ_FREQ_HZ)?;
        validate_finite_range(gain_name, self.gain_db, MIN_EQ_GAIN_DB, MAX_EQ_GAIN_DB)?;
        validate_finite_range(q_name, self.q, MIN_EQ_Q, MAX_EQ_Q)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ConsoleEqConfig {
    pub enabled: bool,
    pub topology: ConsoleEqTopology,
    pub low: EqBandConfig,
    pub low_mid: EqBandConfig,
    pub high_mid: EqBandConfig,
    pub high: EqBandConfig,
}

impl ConsoleEqConfig {
    pub fn validate(&self) -> Result<(), ConsoleStripError> {
        self.low.validate("eq.low")?;
        self.low_mid.validate("eq.low_mid")?;
        self.high_mid.validate("eq.high_mid")?;
        self.high.validate("eq.high")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DynamicsConfig {
    pub enabled: bool,
    pub mode: ConsoleCompMode,
    pub threshold_db: f64,
    pub ratio: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub knee_db: f64,
    pub auto_release: bool,
    pub fet_ratio: FetRatioStep,
    pub sidechain_hpf_enabled: bool,
    pub sidechain_hpf_hz: f64,
    pub makeup_gain_db: f64,
    pub mix: f64,
    pub gate_enabled: bool,
    pub gate_threshold_db: f64,
    pub gate_range_db: f64,
    pub gate_attack_ms: f64,
    pub gate_release_ms: f64,
}

impl DynamicsConfig {
    pub fn validate(&self) -> Result<(), ConsoleStripError> {
        validate_finite_range(
            "dynamics.threshold_db",
            self.threshold_db,
            MIN_THRESHOLD_DB,
            MAX_THRESHOLD_DB,
        )?;
        validate_finite_range("dynamics.ratio", self.ratio, MIN_RATIO, MAX_RATIO)?;
        validate_finite_range(
            "dynamics.attack_ms",
            self.attack_ms,
            MIN_ATTACK_MS,
            MAX_ATTACK_MS,
        )?;
        validate_finite_range(
            "dynamics.release_ms",
            self.release_ms,
            MIN_RELEASE_MS,
            MAX_RELEASE_MS,
        )?;
        validate_finite_range("dynamics.knee_db", self.knee_db, MIN_KNEE_DB, MAX_KNEE_DB)?;
        validate_finite_range(
            "dynamics.sidechain_hpf_hz",
            self.sidechain_hpf_hz,
            MIN_SIDECHAIN_HPF_HZ,
            MAX_SIDECHAIN_HPF_HZ,
        )?;
        validate_finite_range(
            "dynamics.makeup_gain_db",
            self.makeup_gain_db,
            MIN_MAKEUP_GAIN_DB,
            MAX_MAKEUP_GAIN_DB,
        )?;
        validate_finite_range("dynamics.mix", self.mix, 0.0, 1.0)?;
        validate_finite_range(
            "dynamics.gate_threshold_db",
            self.gate_threshold_db,
            MIN_GATE_THRESHOLD_DB,
            MAX_GATE_THRESHOLD_DB,
        )?;
        validate_finite_range(
            "dynamics.gate_range_db",
            self.gate_range_db,
            MIN_GATE_RANGE_DB,
            MAX_GATE_RANGE_DB,
        )?;
        validate_finite_range(
            "dynamics.gate_attack_ms",
            self.gate_attack_ms,
            MIN_GATE_ATTACK_MS,
            MAX_GATE_ATTACK_MS,
        )?;
        validate_finite_range(
            "dynamics.gate_release_ms",
            self.gate_release_ms,
            MIN_GATE_RELEASE_MS,
            MAX_GATE_RELEASE_MS,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CrosstalkConfig {
    pub enabled: bool,
    pub isolation_10khz_db: f64,
    pub tolerance_drift_enabled: bool,
}

impl CrosstalkConfig {
    pub fn validate(&self) -> Result<(), ConsoleStripError> {
        validate_finite_range(
            "crosstalk.isolation_10khz_db",
            self.isolation_10khz_db,
            MIN_CROSSTALK_ISOLATION_DB,
            MAX_CROSSTALK_ISOLATION_DB,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ConsoleStripConfig {
    pub topology: ConsoleTopologyKind,
    pub signal_order: ConsoleSignalOrder,
    pub calibration: ConsoleCalibrationLevel,
    pub transformer: TransformerConfig,
    pub filters: FilterSectionConfig,
    pub eq: ConsoleEqConfig,
    pub dynamics: DynamicsConfig,
    pub crosstalk: CrosstalkConfig,
    pub output_trim_db: f64,
    pub bypass: bool,
    pub seed: u64,
}

impl ConsoleStripConfig {
    pub const fn for_topology(topology: ConsoleTopologyKind) -> Self {
        let (eq_topology, comp_mode, isolation_db, drive_db) = match topology {
            ConsoleTopologyKind::British4000 => (
                ConsoleEqTopology::BritishBlack,
                ConsoleCompMode::Vca,
                -60.0,
                0.0,
            ),
            ConsoleTopologyKind::Classic1073 => (
                ConsoleEqTopology::Inductor1073,
                ConsoleCompMode::Optical,
                -52.0,
                3.0,
            ),
            ConsoleTopologyKind::AmericanApi => (
                ConsoleEqTopology::ProportionalQ,
                ConsoleCompMode::Fet,
                -56.0,
                2.0,
            ),
        };
        let attack_ms = match comp_mode {
            ConsoleCompMode::Vca => 3.0,
            ConsoleCompMode::Optical => 10.0,
            ConsoleCompMode::Fet => 0.15,
        };
        let release_ms = match comp_mode {
            ConsoleCompMode::Vca => 200.0,
            ConsoleCompMode::Optical => 1_000.0,
            ConsoleCompMode::Fet => 120.0,
        };
        Self {
            topology,
            signal_order: ConsoleSignalOrder::PreFilterEqDyn,
            calibration: ConsoleCalibrationLevel::RefMinus18Dbfs,
            transformer: TransformerConfig {
                enabled: true,
                drive_db,
                input_trim_db: 0.0,
            },
            filters: FilterSectionConfig {
                hpf_enabled: false,
                hpf_freq_hz: 30.0,
                lpf_enabled: false,
                lpf_freq_hz: 18_000.0,
            },
            eq: ConsoleEqConfig {
                enabled: true,
                topology: eq_topology,
                low: EqBandConfig {
                    enabled: true,
                    freq_hz: 80.0,
                    gain_db: 0.0,
                    q: 0.707,
                    shape: EqBandShape::LowShelf,
                },
                low_mid: EqBandConfig {
                    enabled: true,
                    freq_hz: 400.0,
                    gain_db: 0.0,
                    q: 1.0,
                    shape: EqBandShape::Bell,
                },
                high_mid: EqBandConfig {
                    enabled: true,
                    freq_hz: 2_500.0,
                    gain_db: 0.0,
                    q: 1.0,
                    shape: EqBandShape::Bell,
                },
                high: EqBandConfig {
                    enabled: true,
                    freq_hz: 10_000.0,
                    gain_db: 0.0,
                    q: 0.707,
                    shape: EqBandShape::HighShelf,
                },
            },
            dynamics: DynamicsConfig {
                enabled: true,
                mode: comp_mode,
                threshold_db: -18.0,
                ratio: 4.0,
                attack_ms,
                release_ms,
                knee_db: 0.0,
                auto_release: false,
                fet_ratio: FetRatioStep::Ratio4,
                sidechain_hpf_enabled: false,
                sidechain_hpf_hz: 80.0,
                makeup_gain_db: 0.0,
                mix: 1.0,
                gate_enabled: false,
                gate_threshold_db: -50.0,
                gate_range_db: -40.0,
                gate_attack_ms: 0.5,
                gate_release_ms: 150.0,
            },
            crosstalk: CrosstalkConfig {
                enabled: true,
                isolation_10khz_db: isolation_db,
                tolerance_drift_enabled: true,
            },
            output_trim_db: 0.0,
            bypass: false,
            seed: DEFAULT_CONSOLE_STRIP_SEED,
        }
    }

    pub fn validate(&self) -> Result<(), ConsoleStripError> {
        self.transformer.validate()?;
        self.filters.validate()?;
        self.eq.validate()?;
        self.dynamics.validate()?;
        self.crosstalk.validate()?;
        validate_finite_range(
            "output_trim_db",
            self.output_trim_db,
            MIN_TRIM_DB,
            MAX_TRIM_DB,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ConsoleStripTelemetry {
    pub input_peak_dbfs: [f64; 2],
    pub output_peak_dbfs: [f64; 2],
    pub input_vu: [f64; 2],
    pub output_vu: [f64; 2],
    pub gain_reduction_db: f64,
    pub peak_gain_reduction_db: f64,
    pub gate_reduction_db: f64,
    pub transformer_saturation: f64,
}

impl ConsoleStripTelemetry {
    pub const fn silent() -> Self {
        Self {
            input_peak_dbfs: [-120.0, -120.0],
            output_peak_dbfs: [-120.0, -120.0],
            input_vu: [-20.0, -20.0],
            output_vu: [-20.0, -20.0],
            gain_reduction_db: 0.0,
            peak_gain_reduction_db: 0.0,
            gate_reduction_db: 0.0,
            transformer_saturation: 0.0,
        }
    }
}
