#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const INV_LN_2_F64: f64 = core::f64::consts::LOG2_E;
const LN_10_OVER_20_F64: f64 = core::f64::consts::LN_10 / 20.0;
const LANGEVIN_SMALL_X: f64 = 1.0e-2;
const LANGEVIN_LARGE_X: f64 = 20.0;
const DENOM_GUARD: f64 = 1.0e-9;
const MAX_MAG_RATIO: f64 = 0.9999;
const MAX_SLOPE_CLAMP: f64 = 250.0;
const DENORMAL_GUARD: f64 = 1.0e-24;
const NEWTON_MAX_ITERS: usize = 8;
const NEWTON_TOL: f64 = 1.0e-9;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MAX_BIAS_LEVEL: f64 = 2.0;
const MAX_DC_BLOCK_HZ: f64 = 40.0;
const MAX_OVERSAMPLE_STAGES: usize = 8;
const EXP_SAFE_LIMIT: f64 = 700.0;
const EXP_FLOOR_LIMIT: f64 = -708.0;

#[inline]
fn core_abs(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

#[inline]
fn core_signum(x: f64) -> f64 {
    if x.is_nan() {
        0.0
    } else if x.is_sign_negative() {
        -1.0
    } else {
        1.0
    }
}

#[inline]
fn core_floor(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let truncated = x as i64 as f64;
    if truncated > x {
        truncated - 1.0
    } else {
        truncated
    }
}

#[inline]
fn core_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    core_floor(x + 0.5)
}

#[inline]
fn core_exp(x: f64) -> f64 {
    if x.is_nan() {
        return 1.0;
    }
    if x <= EXP_FLOOR_LIMIT {
        return 0.0;
    }
    if x >= EXP_SAFE_LIMIT {
        return 1.0142320547350045e304;
    }
    let kf = core_round(x * INV_LN_2_F64);
    let k = (kf as i32).clamp(-1022, 1022);
    let r = x - (k as f64) * LN_2_F64;
    let mut poly = 1.0 / 479_001_600.0;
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
    let exp_bits = ((k + 1023) as u64) << 52;
    poly * f64::from_bits(exp_bits)
}

#[inline]
fn core_sinh(x: f64) -> f64 {
    let ax = core_abs(x);
    if ax < 1.0e-5 {
        let x2 = x * x;
        return x * (1.0 + x2 * (1.0 / 6.0 + x2 / 120.0));
    }
    let ep = core_exp(ax);
    let em = 1.0 / ep;
    let val = 0.5 * (ep - em);
    if x.is_sign_negative() { -val } else { val }
}

#[inline]
fn core_tanh(x: f64) -> f64 {
    if x > 20.0 {
        return 1.0;
    }
    if x < -20.0 {
        return -1.0;
    }
    let e2x = core_exp(2.0 * core_abs(x));
    let val = (e2x - 1.0) / (e2x + 1.0);
    if x.is_sign_negative() { -val } else { val }
}

#[inline]
fn core_sqrt(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(guess_bits);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    core_exp(db * LN_10_OVER_20_F64)
}

#[inline]
fn flush_denormal(x: f64) -> f64 {
    if core_abs(x) < DENORMAL_GUARD {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_sample(x: f64, counter: &mut u64) -> f64 {
    if x.is_finite() {
        flush_denormal(x)
    } else {
        *counter = counter.saturating_add(1);
        0.0
    }
}

#[inline]
pub fn langevin(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { -1.0 } else { 1.0 };
    }
    let ax = core_abs(x);
    if ax < LANGEVIN_SMALL_X {
        let x2 = x * x;
        x * ((1.0 / 3.0) + x2 * ((-1.0 / 45.0) + x2 * ((2.0 / 945.0) - x2 / 4725.0)))
    } else if ax > LANGEVIN_LARGE_X {
        core_signum(x) - (1.0 / x)
    } else {
        (1.0 / core_tanh(x)) - (1.0 / x)
    }
}

#[inline]
pub fn langevin_derivative(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = core_abs(x);
    if ax < LANGEVIN_SMALL_X {
        let x2 = x * x;
        (1.0 / 3.0) + x2 * ((-1.0 / 15.0) + x2 * ((2.0 / 189.0) - x2 / 675.0))
    } else if ax > LANGEVIN_LARGE_X {
        1.0 / (x * x)
    } else {
        let sh = core_sinh(ax);
        let term = if sh * sh > DENOM_GUARD {
            1.0 / (sh * sh)
        } else {
            0.0
        };
        let d = (1.0 / (ax * ax)) - term;
        d.clamp(0.0, 1.0 / 3.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TapeHysteresisError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidTrimDb,
    InvalidBiasLevel,
    InvalidWetMix,
    InvalidOversampleFactor,
    InvalidDcBlockCutoff,
    InvalidSaturation,
    InvalidPinning,
    InvalidShapeParameter,
    InvalidCouplingAlpha,
    InvalidReversibility,
    BufferLengthMismatch,
    EmptyLoopData,
    InsufficientLoopPoints,
    NonFiniteLoopData,
}

impl fmt::Display for TapeHysteresisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限数值且位于 8000 至 384000 Hz 之间",
            Self::InvalidDriveDb => "驱动增益无效：必须为有限数值且位于 -24 至 36 dB 之间",
            Self::InvalidTrimDb => "输出微调无效：必须为有限数值且位于 -24 至 24 dB 之间",
            Self::InvalidBiasLevel => "交流偏磁电平无效：必须为有限数值且位于 0 至 2 之间",
            Self::InvalidWetMix => "干湿比无效：必须为有限数值且位于 0 至 1 之间",
            Self::InvalidOversampleFactor => "过采样倍率无效：仅支持 1、2、4 或 8 倍过采样",
            Self::InvalidDcBlockCutoff => "直流阻断截止频率无效：必须为有限数值且位于 0 至 40 Hz 之间",
            Self::InvalidSaturation => "饱和磁化强度无效：必须为有限正数",
            Self::InvalidPinning => "畴壁钉扎系数无效：必须为有限正数",
            Self::InvalidShapeParameter => "无磁滞形状参数无效：必须为有限正数",
            Self::InvalidCouplingAlpha => "域间耦合系数无效：必须为有限非负数且小于 0.5",
            Self::InvalidReversibility => "可逆系数无效：必须为有限数值且位于 0 至 1 之间",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::EmptyLoopData => "磁滞回线测量数据不能为空",
            Self::InsufficientLoopPoints => "磁滞回线面积计算至少需要 3 个采样点",
            Self::NonFiniteLoopData => "磁滞回线数据包含非有限浮点值",
        };
        f.write_str(msg)
    }
}

impl Error for TapeHysteresisError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SolverMode {
    Euler,
    #[default]
    Rk4,
    NewtonRaphson,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TapeFormulaPreset {
    #[default]
    StudioOxide456,
    MasteringGp9,
    HighBiasChrome,
    VintageAcetate,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JilesAthertonParams {
    pub saturation_m_s: f64,
    pub domain_wall_pinning_k: f64,
    pub anhysteretic_shape_a: f64,
    pub coupling_alpha: f64,
    pub reversibility_c: f64,
}

impl Default for JilesAthertonParams {
    fn default() -> Self {
        Self::for_preset(TapeFormulaPreset::StudioOxide456)
    }
}

impl JilesAthertonParams {
    pub fn for_preset(preset: TapeFormulaPreset) -> Self {
        match preset {
            TapeFormulaPreset::StudioOxide456 => Self {
                saturation_m_s: 1.0,
                domain_wall_pinning_k: 0.47,
                anhysteretic_shape_a: 0.35,
                coupling_alpha: 0.016,
                reversibility_c: 0.18,
            },
            TapeFormulaPreset::MasteringGp9 => Self {
                saturation_m_s: 1.25,
                domain_wall_pinning_k: 0.38,
                anhysteretic_shape_a: 0.42,
                coupling_alpha: 0.012,
                reversibility_c: 0.25,
            },
            TapeFormulaPreset::HighBiasChrome => Self {
                saturation_m_s: 0.92,
                domain_wall_pinning_k: 0.31,
                anhysteretic_shape_a: 0.28,
                coupling_alpha: 0.021,
                reversibility_c: 0.30,
            },
            TapeFormulaPreset::VintageAcetate => Self {
                saturation_m_s: 0.85,
                domain_wall_pinning_k: 0.62,
                anhysteretic_shape_a: 0.33,
                coupling_alpha: 0.028,
                reversibility_c: 0.12,
            },
            TapeFormulaPreset::Custom => Self {
                saturation_m_s: 1.0,
                domain_wall_pinning_k: 0.45,
                anhysteretic_shape_a: 0.36,
                coupling_alpha: 0.015,
                reversibility_c: 0.20,
            },
        }
    }

    pub fn validate(&self) -> Result<(), TapeHysteresisError> {
        if !self.saturation_m_s.is_finite() || self.saturation_m_s <= 0.0 {
            return Err(TapeHysteresisError::InvalidSaturation);
        }
        if !self.domain_wall_pinning_k.is_finite() || self.domain_wall_pinning_k <= 0.0 {
            return Err(TapeHysteresisError::InvalidPinning);
        }
        if !self.anhysteretic_shape_a.is_finite() || self.anhysteretic_shape_a <= 0.0 {
            return Err(TapeHysteresisError::InvalidShapeParameter);
        }
        if !self.coupling_alpha.is_finite()
            || self.coupling_alpha < 0.0
            || self.coupling_alpha >= 0.5
        {
            return Err(TapeHysteresisError::InvalidCouplingAlpha);
        }
        if !self.reversibility_c.is_finite()
            || self.reversibility_c < 0.0
            || self.reversibility_c > 1.0
        {
            return Err(TapeHysteresisError::InvalidReversibility);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeHysteresisConfig {
    pub sample_rate_hz: f64,
    pub drive_db: f64,
    pub bias_level: f64,
    pub output_trim_db: f64,
    pub wet_mix: f64,
    pub oversample_factor: u8,
    pub dc_block_hz: f64,
    pub solver_mode: SolverMode,
    pub preset: TapeFormulaPreset,
    pub physics: JilesAthertonParams,
}

impl Default for TapeHysteresisConfig {
    fn default() -> Self {
        let preset = TapeFormulaPreset::StudioOxide456;
        Self {
            sample_rate_hz: 48_000.0,
            drive_db: 6.0,
            bias_level: 1.0,
            output_trim_db: 0.0,
            wet_mix: 1.0,
            oversample_factor: 2,
            dc_block_hz: 10.0,
            solver_mode: SolverMode::Rk4,
            preset,
            physics: JilesAthertonParams::for_preset(preset),
        }
    }
}

impl TapeHysteresisConfig {
    pub fn with_preset(preset: TapeFormulaPreset, sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            preset,
            physics: JilesAthertonParams::for_preset(preset),
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), TapeHysteresisError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TapeHysteresisError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(TapeHysteresisError::InvalidDriveDb);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(TapeHysteresisError::InvalidTrimDb);
        }
        if !self.bias_level.is_finite()
            || self.bias_level < 0.0
            || self.bias_level > MAX_BIAS_LEVEL
        {
            return Err(TapeHysteresisError::InvalidBiasLevel);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(TapeHysteresisError::InvalidWetMix);
        }
        if !matches!(self.oversample_factor, 1 | 2 | 4 | 8) {
            return Err(TapeHysteresisError::InvalidOversampleFactor);
        }
        if !self.dc_block_hz.is_finite()
            || self.dc_block_hz < 0.0
            || self.dc_block_hz > MAX_DC_BLOCK_HZ
        {
            return Err(TapeHysteresisError::InvalidDcBlockCutoff);
        }
        self.physics.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HysteresisStateSnapshot {
    pub magnetization: f64,
    pub prev_field: f64,
    pub anhysteretic: f64,
    pub effective_field: f64,
    pub last_slope: f64,
    pub non_finite_sanitized_count: u64,
    pub newton_fallback_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeHysteresisMetrics {
    pub peak_in: f64,
    pub peak_out: f64,
    pub rms_in: f64,
    pub rms_out: f64,
    pub max_magnetization_ratio: f64,
    pub dc_offset: f64,
    pub saturation_duty_ratio: f64,
    pub non_finite_sanitized_count: u64,
    pub newton_fallback_count: u64,
}

#[derive(Debug, Clone)]
struct DcBlocker {
    coeff: f64,
    x_prev: f64,
    y_prev: f64,
    enabled: bool,
}

impl DcBlocker {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            coeff: 0.995,
            x_prev: 0.0,
            y_prev: 0.0,
            enabled: false,
        };
        s.configure(cutoff_hz, sample_rate_hz);
        s
    }

    fn configure(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        if cutoff_hz <= 0.0 {
            self.enabled = false;
            self.coeff = 1.0;
        } else {
            self.enabled = true;
            let raw = 1.0 - (2.0 * PI_F64 * cutoff_hz / sample_rate_hz);
            self.coeff = raw.clamp(0.5, 0.99995);
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        if !self.enabled {
            return x;
        }
        let y = x - self.x_prev + self.coeff * self.y_prev;
        self.x_prev = flush_denormal(x);
        self.y_prev = flush_denormal(y);
        self.y_prev
    }
}

#[derive(Debug, Clone)]
pub struct TapeHysteresisProcessor {
    config: TapeHysteresisConfig,
    drive_gain: f64,
    trim_gain: f64,
    magnetization: f64,
    prev_field: f64,
    prev_raw_input: f64,
    last_anhysteretic: f64,
    last_effective_field: f64,
    last_slope: f64,
    dc_blocker: DcBlocker,
    aa_state_1: f64,
    aa_state_2: f64,
    aa_alpha: f64,
    non_finite_sanitized_count: u64,
    newton_fallback_count: u64,
}

impl TapeHysteresisProcessor {
    pub fn new(config: TapeHysteresisConfig) -> Result<Self, TapeHysteresisError> {
        config.validate()?;
        let drive_gain = db_to_linear(config.drive_db);
        let trim_gain = db_to_linear(config.output_trim_db);
        let aa_alpha = compute_aa_alpha(config.oversample_factor);
        let dc_blocker = DcBlocker::new(config.dc_block_hz, config.sample_rate_hz);
        Ok(Self {
            config,
            drive_gain,
            trim_gain,
            magnetization: 0.0,
            prev_field: 0.0,
            prev_raw_input: 0.0,
            last_anhysteretic: 0.0,
            last_effective_field: 0.0,
            last_slope: 0.0,
            dc_blocker,
            aa_state_1: 0.0,
            aa_state_2: 0.0,
            aa_alpha,
            non_finite_sanitized_count: 0,
            newton_fallback_count: 0,
        })
    }

    pub fn config(&self) -> TapeHysteresisConfig {
        self.config
    }

    pub fn set_config(&mut self, config: TapeHysteresisConfig) -> Result<(), TapeHysteresisError> {
        config.validate()?;
        self.config = config;
        self.drive_gain = db_to_linear(config.drive_db);
        self.trim_gain = db_to_linear(config.output_trim_db);
        self.aa_alpha = compute_aa_alpha(config.oversample_factor);
        self.dc_blocker
            .configure(config.dc_block_hz, config.sample_rate_hz);
        Ok(())
    }

    pub fn set_drive_db(&mut self, drive_db: f64) -> Result<(), TapeHysteresisError> {
        if !drive_db.is_finite() || drive_db < MIN_DRIVE_DB || drive_db > MAX_DRIVE_DB {
            return Err(TapeHysteresisError::InvalidDriveDb);
        }
        self.config.drive_db = drive_db;
        self.drive_gain = db_to_linear(drive_db);
        Ok(())
    }

    pub fn set_wet_mix(&mut self, wet_mix: f64) -> Result<(), TapeHysteresisError> {
        if !wet_mix.is_finite() || wet_mix < 0.0 || wet_mix > 1.0 {
            return Err(TapeHysteresisError::InvalidWetMix);
        }
        self.config.wet_mix = wet_mix;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.magnetization = 0.0;
        self.prev_field = 0.0;
        self.prev_raw_input = 0.0;
        self.last_anhysteretic = 0.0;
        self.last_effective_field = 0.0;
        self.last_slope = 0.0;
        self.aa_state_1 = 0.0;
        self.aa_state_2 = 0.0;
        self.dc_blocker.reset();
    }

    pub fn snapshot(&self) -> HysteresisStateSnapshot {
        HysteresisStateSnapshot {
            magnetization: self.magnetization,
            prev_field: self.prev_field,
            anhysteretic: self.last_anhysteretic,
            effective_field: self.last_effective_field,
            last_slope: self.last_slope,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
            newton_fallback_count: self.newton_fallback_count,
        }
    }

    #[inline]
    fn effective_params(&self) -> JilesAthertonParams {
        let p = self.config.physics;
        let bias = self.config.bias_level;
        let bias_scale = 0.5 + 0.5 * bias;
        let pin_scale = 1.0 / (0.65 + 0.35 * bias);
        JilesAthertonParams {
            saturation_m_s: p.saturation_m_s,
            domain_wall_pinning_k: (p.domain_wall_pinning_k * pin_scale).max(0.05),
            anhysteretic_shape_a: (p.anhysteretic_shape_a * bias_scale).max(0.05),
            coupling_alpha: p.coupling_alpha,
            reversibility_c: (p.reversibility_c + 0.08 * (bias - 1.0)).clamp(0.0, 0.98),
        }
    }

    #[inline]
    fn dm_dh(params: &JilesAthertonParams, h: f64, m: f64, delta: f64) -> (f64, f64, f64) {
        let h_eff = h + params.coupling_alpha * m;
        let norm = h_eff / params.anhysteretic_shape_a;
        let m_an = params.saturation_m_s * langevin(norm);
        let dm_an_dh = (params.saturation_m_s / params.anhysteretic_shape_a)
            * langevin_derivative(norm);
        let diff = m_an - m;
        let irr_slope = if delta * diff > 0.0 {
            let denom = params.domain_wall_pinning_k * delta - params.coupling_alpha * diff;
            if core_abs(denom) > DENOM_GUARD {
                diff / denom
            } else {
                0.0
            }
        } else {
            0.0
        };
        let total_denom = (1.0 - params.coupling_alpha * params.reversibility_c * dm_an_dh)
            .max(DENOM_GUARD);
        let slope = (((1.0 - params.reversibility_c) * irr_slope
            + params.reversibility_c * dm_an_dh)
            / total_denom)
            .clamp(0.0, MAX_SLOPE_CLAMP);
        (slope, m_an, h_eff)
    }

    #[inline]
    fn step_euler(&mut self, params: &JilesAthertonParams, h_target: f64) -> f64 {
        let dh = h_target - self.prev_field;
        if core_abs(dh) < 1.0e-15 {
            let (_, m_an, h_eff) = Self::dm_dh(params, h_target, self.magnetization, 1.0);
            self.last_anhysteretic = m_an;
            self.last_effective_field = h_eff;
            return self.magnetization;
        }
        let delta = if dh >= 0.0 { 1.0 } else { -1.0 };
        let (slope, m_an, h_eff) = Self::dm_dh(params, self.prev_field, self.magnetization, delta);
        let m_limit = params.saturation_m_s * MAX_MAG_RATIO;
        let m_next = (self.magnetization + slope * dh).clamp(-m_limit, m_limit);
        self.prev_field = h_target;
        self.magnetization = flush_denormal(m_next);
        self.last_anhysteretic = m_an;
        self.last_effective_field = h_eff;
        self.last_slope = slope;
        self.magnetization
    }

    #[inline]
    fn step_rk4(&mut self, params: &JilesAthertonParams, h_target: f64) -> f64 {
        let dh = h_target - self.prev_field;
        if core_abs(dh) < 1.0e-15 {
            let (_, m_an, h_eff) = Self::dm_dh(params, h_target, self.magnetization, 1.0);
            self.last_anhysteretic = m_an;
            self.last_effective_field = h_eff;
            return self.magnetization;
        }
        let delta = if dh >= 0.0 { 1.0 } else { -1.0 };
        let h0 = self.prev_field;
        let m0 = self.magnetization;
        let m_limit = params.saturation_m_s * MAX_MAG_RATIO;
        let (k1, _, _) = Self::dm_dh(params, h0, m0, delta);
        let (k2, _, _) = Self::dm_dh(
            params,
            h0 + 0.5 * dh,
            (m0 + 0.5 * dh * k1).clamp(-m_limit, m_limit),
            delta,
        );
        let (k3, _, _) = Self::dm_dh(
            params,
            h0 + 0.5 * dh,
            (m0 + 0.5 * dh * k2).clamp(-m_limit, m_limit),
            delta,
        );
        let (k4, m_an, h_eff) = Self::dm_dh(
            params,
            h_target,
            (m0 + dh * k3).clamp(-m_limit, m_limit),
            delta,
        );
        let blended_slope = (k1 + 2.0 * k2 + 2.0 * k3 + k4) / 6.0;
        let m_next = (m0 + dh * blended_slope).clamp(-m_limit, m_limit);
        self.prev_field = h_target;
        self.magnetization = flush_denormal(m_next);
        self.last_anhysteretic = m_an;
        self.last_effective_field = h_eff;
        self.last_slope = blended_slope;
        self.magnetization
    }

    #[inline]
    fn step_newton(&mut self, params: &JilesAthertonParams, h_target: f64) -> f64 {
        let dh = h_target - self.prev_field;
        if core_abs(dh) < 1.0e-15 {
            let (_, m_an, h_eff) = Self::dm_dh(params, h_target, self.magnetization, 1.0);
            self.last_anhysteretic = m_an;
            self.last_effective_field = h_eff;
            return self.magnetization;
        }
        let delta = if dh >= 0.0 { 1.0 } else { -1.0 };
        let h0 = self.prev_field;
        let m0 = self.magnetization;
        let m_limit = params.saturation_m_s * MAX_MAG_RATIO;
        let (slope0, _, _) = Self::dm_dh(params, h0, m0, delta);
        let mut m_est = (m0 + dh * slope0).clamp(-m_limit, m_limit);
        let mut converged = false;
        let mut last_slope = slope0;
        let mut last_an = self.last_anhysteretic;
        let mut last_he = self.last_effective_field;
        let mut iter = 0;
        while iter < NEWTON_MAX_ITERS {
            let (slope1, m_an, h_eff) = Self::dm_dh(params, h_target, m_est, delta);
            let f_val = m_est - m0 - 0.5 * dh * (slope0 + slope1);
            if core_abs(f_val) < NEWTON_TOL {
                converged = true;
                last_slope = 0.5 * (slope0 + slope1);
                last_an = m_an;
                last_he = h_eff;
                break;
            }
            let eps = 1.0e-5;
            let (slope1_p, _, _) = Self::dm_dh(
                params,
                h_target,
                (m_est + eps).clamp(-m_limit, m_limit),
                delta,
            );
            let df_dm = 1.0 - 0.5 * dh * ((slope1_p - slope1) / eps);
            let step = if core_abs(df_dm) > DENOM_GUARD {
                (f_val / df_dm).clamp(-0.5 * m_limit, 0.5 * m_limit)
            } else {
                0.5 * f_val
            };
            m_est = (m_est - step).clamp(-m_limit, m_limit);
            last_slope = 0.5 * (slope0 + slope1);
            last_an = m_an;
            last_he = h_eff;
            iter += 1;
        }
        if !converged {
            self.newton_fallback_count = self.newton_fallback_count.saturating_add(1);
            return self.step_rk4(params, h_target);
        }
        self.prev_field = h_target;
        self.magnetization = flush_denormal(m_est);
        self.last_anhysteretic = last_an;
        self.last_effective_field = last_he;
        self.last_slope = last_slope;
        self.magnetization
    }

    #[inline]
    fn step_hysteresis(&mut self, params: &JilesAthertonParams, h_target: f64) -> f64 {
        let out = match self.config.solver_mode {
            SolverMode::Euler => self.step_euler(params, h_target),
            SolverMode::Rk4 => self.step_rk4(params, h_target),
            SolverMode::NewtonRaphson => self.step_newton(params, h_target),
        };
        if !out.is_finite() {
            self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
            self.magnetization = 0.0;
            self.prev_field = 0.0;
            0.0
        } else {
            out
        }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let dry = sanitize_sample(input, &mut self.non_finite_sanitized_count);
        let os = self.config.oversample_factor as usize;
        let params = self.effective_params();
        let inv_m_s = 1.0 / params.saturation_m_s;
        let prev_in = self.prev_raw_input;
        let mut wet_out = 0.0;
        let steps = if os == 0 || os > MAX_OVERSAMPLE_STAGES {
            1
        } else {
            os
        };
        let mut i = 1;
        while i <= steps {
            let t = (i as f64) / (steps as f64);
            let interp = prev_in + (dry - prev_in) * t;
            let h = interp * self.drive_gain;
            let m = self.step_hysteresis(&params, h);
            let normalized = m * inv_m_s;
            if steps > 1 {
                self.aa_state_1 = flush_denormal(
                    self.aa_state_1 + self.aa_alpha * (normalized - self.aa_state_1),
                );
                self.aa_state_2 = flush_denormal(
                    self.aa_state_2 + self.aa_alpha * (self.aa_state_1 - self.aa_state_2),
                );
                wet_out = self.aa_state_2;
            } else {
                wet_out = normalized;
            }
            i += 1;
        }
        self.prev_raw_input = dry;
        let dc_clean = self.dc_blocker.process(wet_out);
        let trimmed = dc_clean * self.trim_gain;
        let mixed = dry * (1.0 - self.config.wet_mix) + trimmed * self.config.wet_mix;
        sanitize_sample(mixed, &mut self.non_finite_sanitized_count)
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<TapeHysteresisMetrics, TapeHysteresisError> {
        if input.len() != output.len() {
            return Err(TapeHysteresisError::BufferLengthMismatch);
        }
        let start_sanitized = self.non_finite_sanitized_count;
        let start_fallbacks = self.newton_fallback_count;
        let mut peak_in = 0.0;
        let mut peak_out = 0.0;
        let mut sum_sq_in = 0.0;
        let mut sum_sq_out = 0.0;
        let mut sum_out = 0.0;
        let mut max_mag_ratio = 0.0;
        let mut sat_count: usize = 0;
        let inv_m_s = 1.0 / self.config.physics.saturation_m_s;
        let mut idx = 0;
        while idx < input.len() {
            let x = input[idx];
            let x_safe = if x.is_finite() { x } else { 0.0 };
            let ax = core_abs(x_safe);
            if ax > peak_in {
                peak_in = ax;
            }
            sum_sq_in += x_safe * x_safe;
            let y = self.process_sample(x);
            output[idx] = y;
            let ay = core_abs(y);
            if ay > peak_out {
                peak_out = ay;
            }
            sum_sq_out += y * y;
            sum_out += y;
            let mag_ratio = core_abs(self.magnetization) * inv_m_s;
            if mag_ratio > max_mag_ratio {
                max_mag_ratio = mag_ratio;
            }
            if mag_ratio >= 0.85 {
                sat_count += 1;
            }
            idx += 1;
        }
        let n = input.len();
        let (rms_in, rms_out, dc_offset, saturation_duty_ratio) = if n > 0 {
            let inv_n = 1.0 / (n as f64);
            (
                core_sqrt(sum_sq_in * inv_n),
                core_sqrt(sum_sq_out * inv_n),
                sum_out * inv_n,
                (sat_count as f64) * inv_n,
            )
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
        Ok(TapeHysteresisMetrics {
            peak_in,
            peak_out,
            rms_in,
            rms_out,
            max_magnetization_ratio: max_mag_ratio,
            dc_offset,
            saturation_duty_ratio,
            non_finite_sanitized_count: self
                .non_finite_sanitized_count
                .saturating_sub(start_sanitized),
            newton_fallback_count: self.newton_fallback_count.saturating_sub(start_fallbacks),
        })
    }

    pub fn process_block_in_place(
        &mut self,
        buffer: &mut [f64],
    ) -> Result<TapeHysteresisMetrics, TapeHysteresisError> {
        let start_sanitized = self.non_finite_sanitized_count;
        let start_fallbacks = self.newton_fallback_count;
        let mut peak_in = 0.0;
        let mut peak_out = 0.0;
        let mut sum_sq_in = 0.0;
        let mut sum_sq_out = 0.0;
        let mut sum_out = 0.0;
        let mut max_mag_ratio = 0.0;
        let mut sat_count: usize = 0;
        let inv_m_s = 1.0 / self.config.physics.saturation_m_s;
        for sample in buffer.iter_mut() {
            let x = *sample;
            let x_safe = if x.is_finite() { x } else { 0.0 };
            let ax = core_abs(x_safe);
            if ax > peak_in {
                peak_in = ax;
            }
            sum_sq_in += x_safe * x_safe;
            let y = self.process_sample(x);
            *sample = y;
            let ay = core_abs(y);
            if ay > peak_out {
                peak_out = ay;
            }
            sum_sq_out += y * y;
            sum_out += y;
            let mag_ratio = core_abs(self.magnetization) * inv_m_s;
            if mag_ratio > max_mag_ratio {
                max_mag_ratio = mag_ratio;
            }
            if mag_ratio >= 0.85 {
                sat_count += 1;
            }
        }
        let n = buffer.len();
        let (rms_in, rms_out, dc_offset, saturation_duty_ratio) = if n > 0 {
            let inv_n = 1.0 / (n as f64);
            (
                core_sqrt(sum_sq_in * inv_n),
                core_sqrt(sum_sq_out * inv_n),
                sum_out * inv_n,
                (sat_count as f64) * inv_n,
            )
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
        Ok(TapeHysteresisMetrics {
            peak_in,
            peak_out,
            rms_in,
            rms_out,
            max_magnetization_ratio: max_mag_ratio,
            dc_offset,
            saturation_duty_ratio,
            non_finite_sanitized_count: self
                .non_finite_sanitized_count
                .saturating_sub(start_sanitized),
            newton_fallback_count: self.newton_fallback_count.saturating_sub(start_fallbacks),
        })
    }
}

#[inline]
fn compute_aa_alpha(oversample_factor: u8) -> f64 {
    match oversample_factor {
        1 => 1.0,
        2 => 0.72,
        4 => 0.45,
        8 => 0.25,
        _ => 1.0,
    }
}

#[derive(Debug, Clone)]
pub struct StereoTapeHysteresisProcessor {
    left: TapeHysteresisProcessor,
    right: TapeHysteresisProcessor,
}

impl StereoTapeHysteresisProcessor {
    pub fn new(config: TapeHysteresisConfig) -> Result<Self, TapeHysteresisError> {
        Ok(Self {
            left: TapeHysteresisProcessor::new(config)?,
            right: TapeHysteresisProcessor::new(config)?,
        })
    }

    pub fn set_config(&mut self, config: TapeHysteresisConfig) -> Result<(), TapeHysteresisError> {
        self.left.set_config(config)?;
        self.right.set_config(config)
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_stereo_sample(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        (
            self.left.process_sample(left_in),
            self.right.process_sample(right_in),
        )
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(TapeHysteresisMetrics, TapeHysteresisMetrics), TapeHysteresisError> {
        if left_in.len() != left_out.len()
            || right_in.len() != right_out.len()
            || left_in.len() != right_in.len()
        {
            return Err(TapeHysteresisError::BufferLengthMismatch);
        }
        let ml = self.left.process_block(left_in, left_out)?;
        let mr = self.right.process_block(right_in, right_out)?;
        Ok((ml, mr))
    }
}

pub fn measure_loop_area(field_h: &[f64], magnetization_m: &[f64]) -> Result<f64, TapeHysteresisError> {
    if field_h.len() != magnetization_m.len() {
        return Err(TapeHysteresisError::BufferLengthMismatch);
    }
    let n = field_h.len();
    if n == 0 {
        return Err(TapeHysteresisError::EmptyLoopData);
    }
    if n < 3 {
        return Err(TapeHysteresisError::InsufficientLoopPoints);
    }
    let mut sum = 0.0;
    let mut i = 0;
    while i < n {
        let j = (i + 1) % n;
        let hi = field_h[i];
        let hj = field_h[j];
        let mi = magnetization_m[i];
        let mj = magnetization_m[j];
        if !hi.is_finite() || !hj.is_finite() || !mi.is_finite() || !mj.is_finite() {
            return Err(TapeHysteresisError::NonFiniteLoopData);
        }
        sum += hi * mj - hj * mi;
        i += 1;
    }
    Ok(0.5 * core_abs(sum))
}

#[cfg(test)]
mod tests;
