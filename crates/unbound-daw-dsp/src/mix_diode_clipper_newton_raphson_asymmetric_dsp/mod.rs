#![cfg_attr(not(test), no_std)]

use core::fmt;

const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;

const DEFAULT_SERIES_RESISTANCE_OHM: f64 = 2_200.0;
const MIN_SERIES_RESISTANCE_OHM: f64 = 10.0;
const MAX_SERIES_RESISTANCE_OHM: f64 = 1_000_000.0;

const DEFAULT_SHUNT_CAPACITANCE_F: f64 = 10.0e-9;
const MIN_SHUNT_CAPACITANCE_F: f64 = 1.0e-12;
const MAX_SHUNT_CAPACITANCE_F: f64 = 1.0e-3;

const DEFAULT_THERMAL_VOLTAGE_V: f64 = 0.025_85;
const MIN_THERMAL_VOLTAGE_V: f64 = 0.005;
const MAX_THERMAL_VOLTAGE_V: f64 = 0.1;

const SILICON_IS_A: f64 = 2.52e-9;
const SILICON_ETA: f64 = 1.752;

const GERMANIUM_IS_A: f64 = 2.0e-6;
const GERMANIUM_ETA: f64 = 1.3;

const LED_IS_A: f64 = 1.0e-18;
const LED_ETA: f64 = 2.0;

const MIN_IDEALITY_FACTOR: f64 = 0.5;
const MAX_IDEALITY_FACTOR: f64 = 6.0;
const MAX_SERIES_COUNT: u8 = 8;

const DEFAULT_TOLERANCE_A: f64 = 1.0e-9;
const MIN_TOLERANCE_A: f64 = 1.0e-13;
const MAX_TOLERANCE_A: f64 = 1.0e-3;

const DEFAULT_MAX_ITERATIONS: usize = 32;
const MAX_ALLOWED_ITERATIONS: usize = 256;

const DEFAULT_DC_BLOCKER_CUTOFF_HZ: f64 = 15.0;
const MIN_DC_BLOCKER_CUTOFF_HZ: f64 = 0.5;

const EXP_CLAMP_POS: f64 = 40.0;
const EXP_CLAMP_NEG: f64 = -60.0;
const MAX_LINE_SEARCH_HALVINGS: usize = 16;

const LN2_HI: f64 = 6.931_471_803_691_238e-1;
const LN2_LO: f64 = 1.908_214_929_270_587_7e-10;
const INV_LN2: f64 = 1.442_695_040_888_963_4;

pub(crate) fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    if x < -700.0 {
        return 0.0;
    }
    let kf = x * INV_LN2;
    let k = if kf >= 0.0 {
        (kf + 0.5) as i64
    } else {
        (kf - 0.5) as i64
    };
    let kd = k as f64;
    let r = (x - kd * LN2_HI) - kd * LN2_LO;

    let mut poly = 1.0 / 6_227_020_800.0;
    poly = poly * r + 1.0 / 479_001_600.0;
    poly = poly * r + 1.0 / 39_916_800.0;
    poly = poly * r + 1.0 / 3_628_800.0;
    poly = poly * r + 1.0 / 362_880.0;
    poly = poly * r + 1.0 / 40_320.0;
    poly = poly * r + 1.0 / 5_040.0;
    poly = poly * r + 1.0 / 720.0;
    poly = poly * r + 1.0 / 120.0;
    poly = poly * r + 1.0 / 24.0;
    poly = poly * r + 1.0 / 6.0;
    poly = poly * r + 0.5;
    poly = poly * r + 1.0;
    poly = poly * r + 1.0;

    let scale_bits = ((k + 1023) as u64) << 52;
    poly * f64::from_bits(scale_bits)
}

fn safe_diode_exp_and_deriv(arg: f64) -> (f64, f64) {
    if arg <= EXP_CLAMP_NEG {
        (0.0, 0.0)
    } else if arg >= EXP_CLAMP_POS {
        let base = exp_f64(EXP_CLAMP_POS);
        let value = base * (1.0 + (arg - EXP_CLAMP_POS));
        (value, base)
    } else {
        let value = exp_f64(arg);
        (value, value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiodeClipperError {
    InvalidSampleRate,
    InvalidResistance,
    InvalidCapacitance,
    InvalidThermalVoltage,
    InvalidSaturationCurrent,
    InvalidIdealityFactor,
    InvalidSeriesCount,
    InvalidTolerance,
    InvalidMaxIterations,
    InvalidGain,
    InvalidMix,
    InvalidDcBlockerCutoff,
}

impl DiodeClipperError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于合法范围内",
            Self::InvalidResistance => "串联电阻必须为有限正数且位于合法范围内",
            Self::InvalidCapacitance => "并联电容必须为有限正数且位于合法范围内",
            Self::InvalidThermalVoltage => "热电压必须为有限正数且位于合法范围内",
            Self::InvalidSaturationCurrent => "二极管反向饱和电流必须为有限正数",
            Self::InvalidIdealityFactor => "二极管理想因子必须为有限正数且位于合法范围内",
            Self::InvalidSeriesCount => "串联二极管数量必须至少为 1 且不超过允许上限",
            Self::InvalidTolerance => "牛顿迭代收敛容差必须为有限正数且位于合法范围内",
            Self::InvalidMaxIterations => "牛顿迭代最大步数必须至少为 1 且不超过允许上限",
            Self::InvalidGain => "增益参数必须为有限非负数",
            Self::InvalidMix => "干湿混合比必须位于零到一的闭区间内",
            Self::InvalidDcBlockerCutoff => "直流抑制截止频率必须为有限正数且低于奈奎斯特频率",
        }
    }
}

impl fmt::Display for DiodeClipperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiodeMaterial {
    Silicon,
    Germanium,
    Led,
    Custom {
        saturation_current_a: f64,
        ideality_factor: f64,
    },
}

impl DiodeMaterial {
    pub fn saturation_current_a(self) -> f64 {
        match self {
            Self::Silicon => SILICON_IS_A,
            Self::Germanium => GERMANIUM_IS_A,
            Self::Led => LED_IS_A,
            Self::Custom {
                saturation_current_a,
                ..
            } => saturation_current_a,
        }
    }

    pub fn ideality_factor(self) -> f64 {
        match self {
            Self::Silicon => SILICON_ETA,
            Self::Germanium => GERMANIUM_ETA,
            Self::Led => LED_ETA,
            Self::Custom {
                ideality_factor, ..
            } => ideality_factor,
        }
    }

    pub fn validate(self) -> Result<(), DiodeClipperError> {
        let is_a = self.saturation_current_a();
        if !is_a.is_finite() || is_a <= 0.0 || is_a > 1.0 {
            return Err(DiodeClipperError::InvalidSaturationCurrent);
        }
        let eta = self.ideality_factor();
        if !eta.is_finite() || !(MIN_IDEALITY_FACTOR..=MAX_IDEALITY_FACTOR).contains(&eta) {
            return Err(DiodeClipperError::InvalidIdealityFactor);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiodeBranch {
    pub material: DiodeMaterial,
    pub series_count: u8,
}

impl DiodeBranch {
    pub fn new(material: DiodeMaterial, series_count: u8) -> Result<Self, DiodeClipperError> {
        let branch = Self {
            material,
            series_count,
        };
        branch.validate()?;
        Ok(branch)
    }

    pub fn validate(self) -> Result<(), DiodeClipperError> {
        self.material.validate()?;
        if self.series_count == 0 || self.series_count > MAX_SERIES_COUNT {
            return Err(DiodeClipperError::InvalidSeriesCount);
        }
        Ok(())
    }

    pub fn thermal_scale(self, thermal_voltage_v: f64) -> f64 {
        f64::from(self.series_count) * self.material.ideality_factor() * thermal_voltage_v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsymmetricPreset {
    SymmetricSilicon,
    AsymmetricSiliconTwoToOne,
    SiliconGermanium,
    LedSilicon,
    LedGermanium,
}

impl AsymmetricPreset {
    pub fn branches(self) -> (DiodeBranch, DiodeBranch) {
        match self {
            Self::SymmetricSilicon => (
                DiodeBranch {
                    material: DiodeMaterial::Silicon,
                    series_count: 1,
                },
                DiodeBranch {
                    material: DiodeMaterial::Silicon,
                    series_count: 1,
                },
            ),
            Self::AsymmetricSiliconTwoToOne => (
                DiodeBranch {
                    material: DiodeMaterial::Silicon,
                    series_count: 2,
                },
                DiodeBranch {
                    material: DiodeMaterial::Silicon,
                    series_count: 1,
                },
            ),
            Self::SiliconGermanium => (
                DiodeBranch {
                    material: DiodeMaterial::Silicon,
                    series_count: 1,
                },
                DiodeBranch {
                    material: DiodeMaterial::Germanium,
                    series_count: 1,
                },
            ),
            Self::LedSilicon => (
                DiodeBranch {
                    material: DiodeMaterial::Led,
                    series_count: 1,
                },
                DiodeBranch {
                    material: DiodeMaterial::Silicon,
                    series_count: 1,
                },
            ),
            Self::LedGermanium => (
                DiodeBranch {
                    material: DiodeMaterial::Led,
                    series_count: 1,
                },
                DiodeBranch {
                    material: DiodeMaterial::Germanium,
                    series_count: 2,
                },
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiodeClipperConfig {
    pub sample_rate_hz: f64,
    pub series_resistance_ohm: f64,
    pub shunt_capacitance_f: f64,
    pub thermal_voltage_v: f64,
    pub positive_branch: DiodeBranch,
    pub negative_branch: DiodeBranch,
    pub tolerance_a: f64,
    pub max_iterations: usize,
    pub input_gain: f64,
    pub output_gain: f64,
    pub wet_mix: f64,
    pub dc_blocker_enabled: bool,
    pub dc_blocker_cutoff_hz: f64,
}

impl Default for DiodeClipperConfig {
    fn default() -> Self {
        let (positive_branch, negative_branch) =
            AsymmetricPreset::AsymmetricSiliconTwoToOne.branches();
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            series_resistance_ohm: DEFAULT_SERIES_RESISTANCE_OHM,
            shunt_capacitance_f: DEFAULT_SHUNT_CAPACITANCE_F,
            thermal_voltage_v: DEFAULT_THERMAL_VOLTAGE_V,
            positive_branch,
            negative_branch,
            tolerance_a: DEFAULT_TOLERANCE_A,
            max_iterations: DEFAULT_MAX_ITERATIONS,
            input_gain: 4.0,
            output_gain: 1.0,
            wet_mix: 1.0,
            dc_blocker_enabled: true,
            dc_blocker_cutoff_hz: DEFAULT_DC_BLOCKER_CUTOFF_HZ,
        }
    }
}

impl DiodeClipperConfig {
    pub fn with_preset(
        sample_rate_hz: f64,
        preset: AsymmetricPreset,
    ) -> Result<Self, DiodeClipperError> {
        let (positive_branch, negative_branch) = preset.branches();
        let config = Self {
            sample_rate_hz,
            positive_branch,
            negative_branch,
            ..Self::default()
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), DiodeClipperError> {
        if !self.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz)
        {
            return Err(DiodeClipperError::InvalidSampleRate);
        }
        if !self.series_resistance_ohm.is_finite()
            || !(MIN_SERIES_RESISTANCE_OHM..=MAX_SERIES_RESISTANCE_OHM)
                .contains(&self.series_resistance_ohm)
        {
            return Err(DiodeClipperError::InvalidResistance);
        }
        if !self.shunt_capacitance_f.is_finite()
            || !(MIN_SHUNT_CAPACITANCE_F..=MAX_SHUNT_CAPACITANCE_F)
                .contains(&self.shunt_capacitance_f)
        {
            return Err(DiodeClipperError::InvalidCapacitance);
        }
        if !self.thermal_voltage_v.is_finite()
            || !(MIN_THERMAL_VOLTAGE_V..=MAX_THERMAL_VOLTAGE_V).contains(&self.thermal_voltage_v)
        {
            return Err(DiodeClipperError::InvalidThermalVoltage);
        }
        self.positive_branch.validate()?;
        self.negative_branch.validate()?;
        if !self.tolerance_a.is_finite()
            || !(MIN_TOLERANCE_A..=MAX_TOLERANCE_A).contains(&self.tolerance_a)
        {
            return Err(DiodeClipperError::InvalidTolerance);
        }
        if self.max_iterations == 0 || self.max_iterations > MAX_ALLOWED_ITERATIONS {
            return Err(DiodeClipperError::InvalidMaxIterations);
        }
        if !self.input_gain.is_finite()
            || self.input_gain < 0.0
            || !self.output_gain.is_finite()
            || self.output_gain < 0.0
        {
            return Err(DiodeClipperError::InvalidGain);
        }
        if !self.wet_mix.is_finite() || !(0.0..=1.0).contains(&self.wet_mix) {
            return Err(DiodeClipperError::InvalidMix);
        }
        let nyquist = 0.5 * self.sample_rate_hz;
        if !self.dc_blocker_cutoff_hz.is_finite()
            || self.dc_blocker_cutoff_hz < MIN_DC_BLOCKER_CUTOFF_HZ
            || self.dc_blocker_cutoff_hz >= nyquist * 0.25
        {
            return Err(DiodeClipperError::InvalidDcBlockerCutoff);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SolverStats {
    pub total_samples: u64,
    pub total_iterations: u64,
    pub max_iterations_used: usize,
    pub non_converged_count: u64,
    pub non_finite_input_count: u64,
    pub last_iterations: usize,
    pub last_residual: f64,
}

impl SolverStats {
    pub fn average_iterations(&self) -> f64 {
        if self.total_samples == 0 {
            0.0
        } else {
            self.total_iterations as f64 / self.total_samples as f64
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DcBlocker {
    pole: f64,
    norm_gain: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    pub fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Result<Self, DiodeClipperError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(DiodeClipperError::InvalidSampleRate);
        }
        let nyquist = 0.5 * sample_rate_hz;
        if !cutoff_hz.is_finite()
            || cutoff_hz < MIN_DC_BLOCKER_CUTOFF_HZ
            || cutoff_hz >= nyquist * 0.25
        {
            return Err(DiodeClipperError::InvalidDcBlockerCutoff);
        }
        let pole = exp_f64(-core::f64::consts::TAU * cutoff_hz / sample_rate_hz);
        let norm_gain = 0.5 * (1.0 + pole);
        Ok(Self {
            pole,
            norm_gain,
            prev_in: 0.0,
            prev_out: 0.0,
        })
    }

    pub fn pole(&self) -> f64 {
        self.pole
    }

    pub fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = if input.is_finite() { input } else { 0.0 };
        let y = self.norm_gain * (x - self.prev_in) + self.pole * self.prev_out;
        if y.is_finite() {
            self.prev_in = x;
            self.prev_out = y;
            y
        } else {
            self.reset();
            0.0
        }
    }
}

#[derive(Clone, Debug)]
pub struct DiodeClipper {
    config: DiodeClipperConfig,
    g_c: f64,
    g_r: f64,
    g_lin: f64,
    pos_is: f64,
    pos_inv_vt: f64,
    neg_is: f64,
    neg_inv_vt: f64,
    cap_history: f64,
    last_voltage: f64,
    dc_blocker: DcBlocker,
    stats: SolverStats,
}

impl DiodeClipper {
    pub fn new(config: DiodeClipperConfig) -> Result<Self, DiodeClipperError> {
        config.validate()?;
        let dc_blocker = DcBlocker::new(config.sample_rate_hz, config.dc_blocker_cutoff_hz)?;
        let g_c = 2.0 * config.sample_rate_hz * config.shunt_capacitance_f;
        let g_r = 1.0 / config.series_resistance_ohm;
        let pos_is = config.positive_branch.material.saturation_current_a();
        let pos_inv_vt = 1.0
            / config
                .positive_branch
                .thermal_scale(config.thermal_voltage_v);
        let neg_is = config.negative_branch.material.saturation_current_a();
        let neg_inv_vt = 1.0
            / config
                .negative_branch
                .thermal_scale(config.thermal_voltage_v);

        Ok(Self {
            config,
            g_c,
            g_r,
            g_lin: g_c + g_r,
            pos_is,
            pos_inv_vt,
            neg_is,
            neg_inv_vt,
            cap_history: 0.0,
            last_voltage: 0.0,
            dc_blocker,
            stats: SolverStats::default(),
        })
    }

    pub fn config(&self) -> &DiodeClipperConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: DiodeClipperConfig) -> Result<(), DiodeClipperError> {
        config.validate()?;
        let dc_blocker = DcBlocker::new(config.sample_rate_hz, config.dc_blocker_cutoff_hz)?;
        self.g_c = 2.0 * config.sample_rate_hz * config.shunt_capacitance_f;
        self.g_r = 1.0 / config.series_resistance_ohm;
        self.g_lin = self.g_c + self.g_r;
        self.pos_is = config.positive_branch.material.saturation_current_a();
        self.pos_inv_vt = 1.0
            / config
                .positive_branch
                .thermal_scale(config.thermal_voltage_v);
        self.neg_is = config.negative_branch.material.saturation_current_a();
        self.neg_inv_vt = 1.0
            / config
                .negative_branch
                .thermal_scale(config.thermal_voltage_v);
        self.dc_blocker = DcBlocker {
            pole: dc_blocker.pole,
            norm_gain: dc_blocker.norm_gain,
            prev_in: self.dc_blocker.prev_in,
            prev_out: self.dc_blocker.prev_out,
        };
        self.config = config;
        Ok(())
    }

    pub fn stats(&self) -> SolverStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats = SolverStats::default();
    }

    pub fn reset(&mut self) {
        self.cap_history = 0.0;
        self.last_voltage = 0.0;
        self.dc_blocker.reset();
    }

    pub fn diode_current_and_conductance(&self, voltage: f64) -> (f64, f64) {
        let (exp_p, dexp_p) = safe_diode_exp_and_deriv(voltage * self.pos_inv_vt);
        let (exp_n, dexp_n) = safe_diode_exp_and_deriv(-voltage * self.neg_inv_vt);

        let i_pos = self.pos_is * (exp_p - 1.0);
        let i_neg = -self.neg_is * (exp_n - 1.0);
        let g_pos = self.pos_is * self.pos_inv_vt * dexp_p;
        let g_neg = self.neg_is * self.neg_inv_vt * dexp_n;

        (i_pos + i_neg, g_pos + g_neg)
    }

    fn eval_residual_and_jacobian(&self, voltage: f64, rhs: f64) -> (f64, f64) {
        let (i_d, g_d) = self.diode_current_and_conductance(voltage);
        let residual = self.g_lin * voltage + i_d - rhs;
        let jacobian = self.g_lin + g_d;
        (residual, jacobian)
    }

    fn solve_node_voltage(&mut self, driven_input: f64) -> f64 {
        let rhs = self.g_r * driven_input + self.cap_history;
        let mut v = if self.last_voltage.is_finite() {
            self.last_voltage
        } else {
            0.0
        };

        let (mut residual, mut jacobian) = self.eval_residual_and_jacobian(v, rhs);
        let mut abs_res = residual.abs();
        let mut best_v = v;
        let mut best_abs_res = abs_res;
        let mut iterations = 0usize;
        let mut converged = abs_res <= self.config.tolerance_a;

        while !converged && iterations < self.config.max_iterations {
            iterations += 1;
            if !jacobian.is_finite() || jacobian <= 0.0 {
                break;
            }

            let mut step = -residual / jacobian;
            if !step.is_finite() {
                break;
            }

            let mut accepted = false;
            for _ in 0..MAX_LINE_SEARCH_HALVINGS {
                let candidate = v + step;
                if candidate.is_finite() {
                    let (cand_res, cand_jac) = self.eval_residual_and_jacobian(candidate, rhs);
                    let cand_abs = cand_res.abs();
                    if cand_abs.is_finite() && cand_abs < abs_res {
                        v = candidate;
                        residual = cand_res;
                        jacobian = cand_jac;
                        abs_res = cand_abs;
                        if abs_res < best_abs_res {
                            best_v = v;
                            best_abs_res = abs_res;
                        }
                        accepted = true;
                        break;
                    }
                }
                step *= 0.5;
            }

            if abs_res <= self.config.tolerance_a {
                converged = true;
                break;
            }

            if !accepted {
                break;
            }
        }

        self.stats.total_samples = self.stats.total_samples.saturating_add(1);
        self.stats.total_iterations = self
            .stats
            .total_iterations
            .saturating_add(iterations as u64);
        if iterations > self.stats.max_iterations_used {
            self.stats.max_iterations_used = iterations;
        }
        self.stats.last_iterations = iterations;
        self.stats.last_residual = best_abs_res;
        if !converged {
            self.stats.non_converged_count = self.stats.non_converged_count.saturating_add(1);
        }

        if best_v.is_finite() { best_v } else { 0.0 }
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let dry = if input.is_finite() {
            input
        } else {
            self.stats.non_finite_input_count = self.stats.non_finite_input_count.saturating_add(1);
            0.0
        };

        let driven = dry * self.config.input_gain;
        let driven_safe = if driven.is_finite() { driven } else { 0.0 };

        let node_v = self.solve_node_voltage(driven_safe);
        let i_c = self.g_c * node_v - self.cap_history;
        let next_history = self.g_c * node_v + i_c;
        if next_history.is_finite() {
            self.cap_history = next_history;
            self.last_voltage = node_v;
        } else {
            self.cap_history = 0.0;
            self.last_voltage = 0.0;
        }

        let shaped = if self.config.dc_blocker_enabled {
            self.dc_blocker.process_sample(node_v)
        } else {
            node_v
        };

        let wet = shaped * self.config.output_gain;
        let out = dry * (1.0 - self.config.wet_mix) + wet * self.config.wet_mix;
        if out.is_finite() { out } else { 0.0 }
    }

    pub fn process_block(&mut self, samples: &mut [f64]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_f32_block(&mut self, samples: &mut [f32]) {
        for sample in samples.iter_mut() {
            let out = self.process_sample(f64::from(*sample));
            *sample = if out.is_finite() { out as f32 } else { 0.0 };
        }
    }
}

#[derive(Clone, Debug)]
pub struct StereoDiodeClipper {
    left: DiodeClipper,
    right: DiodeClipper,
}

impl StereoDiodeClipper {
    pub fn new(config: DiodeClipperConfig) -> Result<Self, DiodeClipperError> {
        Ok(Self {
            left: DiodeClipper::new(config)?,
            right: DiodeClipper::new(config)?,
        })
    }

    pub fn set_config(&mut self, config: DiodeClipperConfig) -> Result<(), DiodeClipperError> {
        config.validate()?;
        self.left.set_config(config)?;
        self.right.set_config(config)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn stats(&self) -> (SolverStats, SolverStats) {
        (self.left.stats(), self.right.stats())
    }

    pub fn process_stereo_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_stereo_blocks(&mut self, left: &mut [f64], right: &mut [f64]) {
        let count = left.len().min(right.len());
        for idx in 0..count {
            left[idx] = self.left.process_sample(left[idx]);
            right[idx] = self.right.process_sample(right[idx]);
        }
    }
}

#[cfg(test)]
mod tests;
