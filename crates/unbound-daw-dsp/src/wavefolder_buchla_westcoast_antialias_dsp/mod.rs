#![cfg_attr(not(test), no_std)]

#[cfg(test)]
mod tests;

use core::fmt;

const BUCHLA_CELL_COUNT: usize = 5;
const MAX_FOLD_STAGES: usize = 3;
const SMOOTHER_COUNT: usize = 8;
const IDX_DRIVE: usize = 0;
const IDX_BIAS: usize = 1;
const IDX_DEPTH: usize = 2;
const IDX_SPREAD: usize = 3;
const IDX_CLIP: usize = 4;
const IDX_OUT: usize = 5;
const IDX_MIX: usize = 6;
const IDX_STEREO: usize = 7;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const BIAS_SCALE_FACTOR: f64 = 0.85;
const STAGE_CASCADE_GAIN: f64 = 1.15;
const DC_ESTIMATOR_HZ: f64 = 2.5;
const SMOOTHER_SETTLE_EPS: f64 = 1.0e-9;

const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const SQRT_2: f64 = core::f64::consts::SQRT_2;

const EXP_COEFFS: [f64; 13] = [
    1.0 / 479_001_600.0,
    1.0 / 39_916_800.0,
    1.0 / 3_628_800.0,
    1.0 / 362_880.0,
    1.0 / 40_320.0,
    1.0 / 5_040.0,
    1.0 / 720.0,
    1.0 / 120.0,
    1.0 / 24.0,
    1.0 / 6.0,
    0.5,
    1.0,
    1.0,
];

const LN_COEFFS: [f64; 8] = [
    1.0 / 15.0,
    1.0 / 13.0,
    1.0 / 11.0,
    1.0 / 9.0,
    1.0 / 7.0,
    1.0 / 5.0,
    1.0 / 3.0,
    1.0,
];

const SIN_COEFFS: [f64; 10] = [
    1.0 / 121_645_100_408_832_000.0,
    1.0 / 355_687_428_096_000.0,
    1.0 / 1_307_674_368_000.0,
    1.0 / 6_227_020_800.0,
    1.0 / 39_916_800.0,
    1.0 / 362_880.0,
    1.0 / 5_040.0,
    1.0 / 120.0,
    1.0 / 6.0,
    1.0,
];

#[inline]
pub fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

#[inline]
pub fn copysign_f64(mag: f64, sign_src: f64) -> f64 {
    let mag_bits = mag.to_bits() & 0x7fff_ffff_ffff_ffff;
    let sign_bit = sign_src.to_bits() & 0x8000_0000_0000_0000;
    f64::from_bits(mag_bits | sign_bit)
}

#[inline]
pub fn flush_denormal(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[inline]
pub fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x.clamp(-64.0, 64.0)
    }
}

#[inline]
fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

#[inline]
pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

#[inline]
pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_nan() {
            1.0
        } else if x > 0.0 {
            f64::MAX
        } else {
            0.0
        };
    }
    if x < -708.0 {
        return 0.0;
    }
    if x > 709.0 {
        return f64::MAX;
    }
    let k = round_to_i64(x / LN_2);
    let r = x - (k as f64) * LN_2;
    let mut p = EXP_COEFFS[0];
    let mut i = 1;
    while i < EXP_COEFFS.len() {
        p = p * r + EXP_COEFFS[i];
        i += 1;
    }
    p * f64::from_bits(((k + 1023) as u64) << 52)
}

#[inline]
pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -708.0;
    }
    let bits = x.to_bits();
    let mut k = (((bits >> 52) & 0x7ff) as i64) - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut poly = LN_COEFFS[0];
    let mut i = 1;
    while i < LN_COEFFS.len() {
        poly = poly * t2 + LN_COEFFS[i];
        i += 1;
    }
    (k as f64) * LN_2 + 2.0 * t * poly
}

#[inline]
pub fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_nan() {
            0.0
        } else {
            copysign_f64(1.0, x)
        };
    }
    let a = abs_f64(x);
    if a >= 20.0 {
        return copysign_f64(1.0, x);
    }
    let e = exp_f64(-2.0 * a);
    copysign_f64((1.0 - e) / (1.0 + e), x)
}

#[inline]
pub fn ln_cosh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let a = abs_f64(x);
    if a >= 30.0 {
        return a - LN_2;
    }
    a + ln_f64(0.5 * (1.0 + exp_f64(-2.0 * a)))
}

#[inline]
pub fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let cycles = round_to_i64(x / TAU) as f64;
    let mut r = x - cycles * TAU;
    if r > FRAC_PI_2 {
        r = PI - r;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
    }
    let r2 = r * r;
    let mut p = SIN_COEFFS[0];
    let mut i = 1;
    while i < SIN_COEFFS.len() {
        p = -p * r2 + SIN_COEFFS[i];
        i += 1;
    }
    r * p
}

#[inline]
pub fn cos_f64(x: f64) -> f64 {
    sin_f64(x + FRAC_PI_2)
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    exp_f64(db * (LN_10 / 20.0))
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    20.0 * ln_f64(abs_f64(linear).max(1.0e-12)) / LN_10
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavefolderError {
    InvalidSampleRate,
    InvalidDrive,
    InvalidSymmetryBias,
    InvalidFoldDepth,
    InvalidCellSpread,
    InvalidSoftClipDrive,
    InvalidOutputGain,
    InvalidDryWet,
    InvalidDcBlockerCutoff,
    InvalidSmoothingMs,
    InvalidAdaaEpsilon,
    InvalidFoldStages,
    InvalidStereoSpread,
    MismatchedStereoBuffers,
    OddInterleavedLength,
    EmptyAudioBuffer,
}

impl WavefolderError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于有效范围内",
            Self::InvalidDrive => "输入驱动增益必须为有限数值且位于有效范围内",
            Self::InvalidSymmetryBias => "不对称直流偏置必须为有限数值且位于负一至正一之间",
            Self::InvalidFoldDepth => "折叠深度必须为有限数值且位于有效范围内",
            Self::InvalidCellSpread => "折叠细胞阈值扩展系数必须为有限数值且位于有效范围内",
            Self::InvalidSoftClipDrive => "终级软削波驱动必须为有限数值且位于有效范围内",
            Self::InvalidOutputGain => "输出增益必须为有限数值且位于有效范围内",
            Self::InvalidDryWet => "干湿比混合系数必须为有限数值且位于零至一之间",
            Self::InvalidDcBlockerCutoff => "输出隔直滤波器截止频率必须为有限数值且位于有效范围内",
            Self::InvalidSmoothingMs => "参数平滑时间常数必须为有限数值且位于有效范围内",
            Self::InvalidAdaaEpsilon => "抗混叠极小差分退化阈值必须为有限数值且位于有效范围内",
            Self::InvalidFoldStages => "串联折叠级数必须位于一级至三级之间",
            Self::InvalidStereoSpread => "立体声不对称展宽偏置必须为有限数值且位于有效范围内",
            Self::MismatchedStereoBuffers => "立体声左右声道缓冲区长度必须完全一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
            Self::EmptyAudioBuffer => "输入音频缓冲区不能为空",
        }
    }
}

impl fmt::Display for WavefolderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoftClipCurve {
    Algebraic,
    CubicSoft,
    HyperbolicTanh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AntialiasMode {
    Off,
    FirstOrderAdaa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuchlaCellVoicing {
    Classic259,
    AggressiveWestCoast,
    WarmHarmonic,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoldingCellSpec {
    pub threshold: f64,
    pub weight: f64,
}

impl FoldingCellSpec {
    fn new(threshold: f64, weight: f64) -> Self {
        Self { threshold, weight }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuchlaParallelCellBank {
    pub direct_gain: f64,
    pub cells: [FoldingCellSpec; BUCHLA_CELL_COUNT],
}

impl BuchlaParallelCellBank {
    fn from_pairs(direct_gain: f64, p: [(f64, f64); BUCHLA_CELL_COUNT]) -> Self {
        Self {
            direct_gain,
            cells: [
                FoldingCellSpec::new(p[0].0, p[0].1),
                FoldingCellSpec::new(p[1].0, p[1].1),
                FoldingCellSpec::new(p[2].0, p[2].1),
                FoldingCellSpec::new(p[3].0, p[3].1),
                FoldingCellSpec::new(p[4].0, p[4].1),
            ],
        }
    }

    pub fn from_voicing(voicing: BuchlaCellVoicing) -> Self {
        match voicing {
            BuchlaCellVoicing::Classic259 => Self::from_pairs(
                1.0,
                [
                    (0.22, -2.15),
                    (0.52, 2.30),
                    (0.86, -2.25),
                    (1.24, 2.15),
                    (1.68, -1.95),
                ],
            ),
            BuchlaCellVoicing::AggressiveWestCoast => Self::from_pairs(
                1.15,
                [
                    (0.16, -2.50),
                    (0.38, 2.75),
                    (0.66, -2.70),
                    (0.98, 2.55),
                    (1.35, -2.35),
                ],
            ),
            BuchlaCellVoicing::WarmHarmonic => Self::from_pairs(
                0.95,
                [
                    (0.30, -1.75),
                    (0.68, 1.85),
                    (1.10, -1.80),
                    (1.56, 1.70),
                    (2.05, -1.55),
                ],
            ),
        }
    }

    #[inline]
    pub fn eval_cell(x: f64, threshold: f64) -> f64 {
        if x > threshold {
            x - threshold
        } else if x < -threshold {
            x + threshold
        } else {
            0.0
        }
    }

    #[inline]
    pub fn eval_cell_antiderivative(x: f64, threshold: f64) -> f64 {
        if x > threshold {
            let d = x - threshold;
            0.5 * d * d
        } else if x < -threshold {
            let d = x + threshold;
            0.5 * d * d
        } else {
            0.0
        }
    }

    #[inline]
    pub fn eval_bank(&self, x: f64, depth: f64, spread: f64) -> f64 {
        let mut cell_sum = 0.0;
        let mut idx = 0;
        while idx < BUCHLA_CELL_COUNT {
            let cell = self.cells[idx];
            cell_sum += cell.weight * Self::eval_cell(x, cell.threshold * spread);
            idx += 1;
        }
        self.direct_gain * x + depth * cell_sum
    }

    #[inline]
    pub fn eval_bank_antiderivative(&self, x: f64, depth: f64, spread: f64) -> f64 {
        let mut cell_sum = 0.0;
        let mut idx = 0;
        while idx < BUCHLA_CELL_COUNT {
            let cell = self.cells[idx];
            cell_sum += cell.weight * Self::eval_cell_antiderivative(x, cell.threshold * spread);
            idx += 1;
        }
        0.5 * self.direct_gain * x * x + depth * cell_sum
    }

    #[inline]
    pub fn count_active_cells(&self, x: f64, spread: f64) -> u32 {
        let ax = abs_f64(x);
        let mut count = 0u32;
        let mut idx = 0;
        while idx < BUCHLA_CELL_COUNT {
            if ax > self.cells[idx].threshold * spread {
                count += 1;
            }
            idx += 1;
        }
        count
    }
}

#[inline]
pub fn eval_soft_clip(x: f64, curve: SoftClipCurve) -> f64 {
    match curve {
        SoftClipCurve::Algebraic => x / sqrt_f64(1.0 + x * x),
        SoftClipCurve::CubicSoft => {
            if x >= 1.0 {
                1.0
            } else if x <= -1.0 {
                -1.0
            } else {
                1.5 * x - 0.5 * x * x * x
            }
        }
        SoftClipCurve::HyperbolicTanh => tanh_f64(x),
    }
}

#[inline]
pub fn eval_soft_clip_antiderivative(x: f64, curve: SoftClipCurve) -> f64 {
    match curve {
        SoftClipCurve::Algebraic => sqrt_f64(1.0 + x * x) - 1.0,
        SoftClipCurve::CubicSoft => {
            let ax = abs_f64(x);
            if ax >= 1.0 {
                ax - 0.375
            } else {
                let x2 = x * x;
                0.75 * x2 - 0.125 * x2 * x2
            }
        }
        SoftClipCurve::HyperbolicTanh => ln_cosh_f64(x),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuchlaWavefolderConfig {
    pub sample_rate_hz: f64,
    pub drive: f64,
    pub symmetry_bias: f64,
    pub fold_depth: f64,
    pub cell_spread: f64,
    pub soft_clip_drive: f64,
    pub output_gain: f64,
    pub dry_wet: f64,
    pub dc_blocker_hz: f64,
    pub smoothing_ms: f64,
    pub adaa_epsilon: f64,
    pub fold_stages: usize,
    pub stereo_symmetry_spread: f64,
    pub voicing: BuchlaCellVoicing,
    pub soft_clip_curve: SoftClipCurve,
    pub antialias_mode: AntialiasMode,
    pub dc_blocker_enabled: bool,
    pub align_dry_half_sample: bool,
}

impl Default for BuchlaWavefolderConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            drive: 4.0,
            symmetry_bias: 0.0,
            fold_depth: 1.0,
            cell_spread: 1.0,
            soft_clip_drive: 1.25,
            output_gain: 0.85,
            dry_wet: 1.0,
            dc_blocker_hz: 12.0,
            smoothing_ms: 10.0,
            adaa_epsilon: 1.0e-5,
            fold_stages: 1,
            stereo_symmetry_spread: 0.0,
            voicing: BuchlaCellVoicing::Classic259,
            soft_clip_curve: SoftClipCurve::Algebraic,
            antialias_mode: AntialiasMode::FirstOrderAdaa,
            dc_blocker_enabled: true,
            align_dry_half_sample: true,
        }
    }
}

#[inline]
fn check_range(val: f64, min: f64, max: f64, err: WavefolderError) -> Result<(), WavefolderError> {
    if !val.is_finite() || val < min || val > max {
        Err(err)
    } else {
        Ok(())
    }
}

impl BuchlaWavefolderConfig {
    pub fn validate(&self) -> Result<(), WavefolderError> {
        use WavefolderError as E;
        check_range(
            self.sample_rate_hz,
            8_000.0,
            384_000.0,
            E::InvalidSampleRate,
        )?;
        check_range(self.drive, 0.25, 32.0, E::InvalidDrive)?;
        check_range(self.symmetry_bias, -1.0, 1.0, E::InvalidSymmetryBias)?;
        check_range(self.fold_depth, 0.0, 1.5, E::InvalidFoldDepth)?;
        check_range(self.cell_spread, 0.4, 2.5, E::InvalidCellSpread)?;
        check_range(self.soft_clip_drive, 0.25, 12.0, E::InvalidSoftClipDrive)?;
        check_range(self.output_gain, 0.0, 4.0, E::InvalidOutputGain)?;
        check_range(self.dry_wet, 0.0, 1.0, E::InvalidDryWet)?;
        check_range(self.dc_blocker_hz, 2.0, 80.0, E::InvalidDcBlockerCutoff)?;
        check_range(self.smoothing_ms, 0.1, 250.0, E::InvalidSmoothingMs)?;
        check_range(self.adaa_epsilon, 1.0e-8, 1.0e-2, E::InvalidAdaaEpsilon)?;
        check_range(
            self.stereo_symmetry_spread,
            -0.5,
            0.5,
            E::InvalidStereoSpread,
        )?;
        if self.fold_stages < 1 || self.fold_stages > MAX_FOLD_STAGES {
            return Err(E::InvalidFoldStages);
        }
        Ok(())
    }

    fn param_array(&self) -> [f64; SMOOTHER_COUNT] {
        [
            self.drive,
            self.symmetry_bias,
            self.fold_depth,
            self.cell_spread,
            self.soft_clip_drive,
            self.output_gain,
            self.dry_wet,
            self.stereo_symmetry_spread,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavefolderPreset {
    SubtleWarmth,
    Buchla259Classic,
    WestCoastLead,
    AsymmetricGrowl,
    ExtremeFold,
}

impl WavefolderPreset {
    pub fn to_config(self, sample_rate_hz: f64) -> BuchlaWavefolderConfig {
        let base = BuchlaWavefolderConfig {
            sample_rate_hz,
            ..BuchlaWavefolderConfig::default()
        };
        match self {
            Self::SubtleWarmth => BuchlaWavefolderConfig {
                drive: 1.6,
                symmetry_bias: 0.08,
                fold_depth: 0.55,
                cell_spread: 1.25,
                soft_clip_drive: 1.0,
                output_gain: 0.9,
                dry_wet: 0.6,
                voicing: BuchlaCellVoicing::WarmHarmonic,
                soft_clip_curve: SoftClipCurve::CubicSoft,
                ..base
            },
            Self::Buchla259Classic => BuchlaWavefolderConfig {
                drive: 4.2,
                soft_clip_drive: 1.3,
                ..base
            },
            Self::WestCoastLead => BuchlaWavefolderConfig {
                drive: 6.5,
                symmetry_bias: 0.22,
                fold_depth: 1.1,
                cell_spread: 0.9,
                soft_clip_drive: 1.8,
                output_gain: 0.8,
                fold_stages: 2,
                stereo_symmetry_spread: 0.08,
                soft_clip_curve: SoftClipCurve::HyperbolicTanh,
                ..base
            },
            Self::AsymmetricGrowl => BuchlaWavefolderConfig {
                drive: 5.0,
                symmetry_bias: 0.55,
                fold_depth: 1.05,
                cell_spread: 0.95,
                soft_clip_drive: 2.2,
                output_gain: 0.78,
                fold_stages: 2,
                stereo_symmetry_spread: 0.12,
                voicing: BuchlaCellVoicing::AggressiveWestCoast,
                soft_clip_curve: SoftClipCurve::HyperbolicTanh,
                ..base
            },
            Self::ExtremeFold => BuchlaWavefolderConfig {
                drive: 12.0,
                symmetry_bias: -0.3,
                fold_depth: 1.25,
                cell_spread: 0.75,
                soft_clip_drive: 2.8,
                output_gain: 0.72,
                fold_stages: 3,
                stereo_symmetry_spread: 0.15,
                voicing: BuchlaCellVoicing::AggressiveWestCoast,
                ..base
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    pub fn new(initial: f64, sample_rate_hz: f64, smoothing_ms: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: Self::compute_coeff(sample_rate_hz, smoothing_ms),
        }
    }

    #[inline]
    fn compute_coeff(sample_rate_hz: f64, smoothing_ms: f64) -> f64 {
        let tau_samples = (smoothing_ms * 0.001) * sample_rate_hz;
        if tau_samples <= 1.0e-6 {
            1.0
        } else {
            1.0 - exp_f64(-1.0 / tau_samples)
        }
    }

    pub fn configure(&mut self, sample_rate_hz: f64, smoothing_ms: f64) {
        self.coeff = Self::compute_coeff(sample_rate_hz, smoothing_ms);
    }

    #[inline]
    pub fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    #[inline]
    pub fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    pub fn next_sample(&mut self) -> f64 {
        let diff = self.target - self.current;
        if abs_f64(diff) <= SMOOTHER_SETTLE_EPS {
            self.current = self.target;
        } else {
            self.current += self.coeff * diff;
        }
        self.current
    }

    #[inline]
    pub fn current(&self) -> f64 {
        self.current
    }

    #[inline]
    pub fn target(&self) -> f64 {
        self.target
    }

    #[inline]
    pub fn is_settled(&self) -> bool {
        abs_f64(self.target - self.current) <= SMOOTHER_SETTLE_EPS
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Adaa1FoldStage {
    prev_x: f64,
    has_prev: bool,
    fallback_count: u64,
}

impl Adaa1FoldStage {
    pub fn reset(&mut self) {
        self.prev_x = 0.0;
        self.has_prev = false;
        self.fallback_count = 0;
    }

    pub fn fallback_count(&self) -> u64 {
        self.fallback_count
    }

    #[inline]
    pub fn process_sample(
        &mut self,
        x: f64,
        bank: &BuchlaParallelCellBank,
        depth: f64,
        spread: f64,
        mode: AntialiasMode,
        epsilon: f64,
    ) -> f64 {
        let out = match mode {
            AntialiasMode::Off => bank.eval_bank(x, depth, spread),
            AntialiasMode::FirstOrderAdaa => {
                if !self.has_prev {
                    self.has_prev = true;
                    self.prev_x = x;
                    return bank.eval_bank(x, depth, spread);
                }
                let dx = x - self.prev_x;
                if abs_f64(dx) < epsilon {
                    self.fallback_count = self.fallback_count.saturating_add(1);
                    bank.eval_bank(0.5 * (x + self.prev_x), depth, spread)
                } else {
                    let f1_curr = bank.eval_bank_antiderivative(x, depth, spread);
                    let f1_prev = bank.eval_bank_antiderivative(self.prev_x, depth, spread);
                    (f1_curr - f1_prev) / dx
                }
            }
        };
        self.prev_x = x;
        self.has_prev = true;
        flush_denormal(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Adaa1SoftClipStage {
    prev_u: f64,
    has_prev: bool,
    fallback_count: u64,
}

impl Adaa1SoftClipStage {
    pub fn reset(&mut self) {
        self.prev_u = 0.0;
        self.has_prev = false;
        self.fallback_count = 0;
    }

    pub fn fallback_count(&self) -> u64 {
        self.fallback_count
    }

    #[inline]
    pub fn process_sample(
        &mut self,
        x: f64,
        drive: f64,
        curve: SoftClipCurve,
        mode: AntialiasMode,
        epsilon: f64,
    ) -> f64 {
        let u = x * drive;
        let out = match mode {
            AntialiasMode::Off => eval_soft_clip(u, curve),
            AntialiasMode::FirstOrderAdaa => {
                if !self.has_prev {
                    self.has_prev = true;
                    self.prev_u = u;
                    return eval_soft_clip(u, curve);
                }
                let du = u - self.prev_u;
                if abs_f64(du) < epsilon {
                    self.fallback_count = self.fallback_count.saturating_add(1);
                    eval_soft_clip(0.5 * (u + self.prev_u), curve)
                } else {
                    let s1_curr = eval_soft_clip_antiderivative(u, curve);
                    let s1_prev = eval_soft_clip_antiderivative(self.prev_u, curve);
                    (s1_curr - s1_prev) / du
                }
            }
        };
        self.prev_u = u;
        self.has_prev = true;
        flush_denormal(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlocker {
    pole: f64,
    prev_x: f64,
    prev_y: f64,
}

impl DcBlocker {
    pub fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        Self {
            pole: Self::compute_pole(sample_rate_hz, cutoff_hz),
            prev_x: 0.0,
            prev_y: 0.0,
        }
    }

    #[inline]
    fn compute_pole(sample_rate_hz: f64, cutoff_hz: f64) -> f64 {
        exp_f64(-(TAU * cutoff_hz / sample_rate_hz)).clamp(0.9, 0.999_95)
    }

    pub fn configure(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        self.pole = Self::compute_pole(sample_rate_hz, cutoff_hz);
    }

    pub fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    pub fn pole(&self) -> f64 {
        self.pole
    }

    #[inline]
    pub fn process_sample(&mut self, x: f64) -> f64 {
        let y = flush_denormal(x - self.prev_x + self.pole * self.prev_y);
        self.prev_x = x;
        self.prev_y = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BuchlaWavefolderChannel {
    fold_stages: [Adaa1FoldStage; MAX_FOLD_STAGES],
    soft_clip: Adaa1SoftClipStage,
    dc_blocker: DcBlocker,
    dc_est_coeff: f64,
    dc_est_state: f64,
    prev_dry: f64,
    has_prev_dry: bool,
}

impl BuchlaWavefolderChannel {
    pub fn new(sample_rate_hz: f64, dc_blocker_hz: f64) -> Self {
        Self {
            fold_stages: [Adaa1FoldStage::default(); MAX_FOLD_STAGES],
            soft_clip: Adaa1SoftClipStage::default(),
            dc_blocker: DcBlocker::new(sample_rate_hz, dc_blocker_hz),
            dc_est_coeff: Self::dc_coeff(sample_rate_hz),
            dc_est_state: 0.0,
            prev_dry: 0.0,
            has_prev_dry: false,
        }
    }

    #[inline]
    fn dc_coeff(sample_rate_hz: f64) -> f64 {
        (1.0 - exp_f64(-(TAU * DC_ESTIMATOR_HZ / sample_rate_hz))).clamp(1.0e-6, 0.25)
    }

    pub fn configure(&mut self, sample_rate_hz: f64, dc_blocker_hz: f64) {
        self.dc_blocker.configure(sample_rate_hz, dc_blocker_hz);
        self.dc_est_coeff = Self::dc_coeff(sample_rate_hz);
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_FOLD_STAGES {
            self.fold_stages[i].reset();
            i += 1;
        }
        self.soft_clip.reset();
        self.dc_blocker.reset();
        self.dc_est_state = 0.0;
        self.prev_dry = 0.0;
        self.has_prev_dry = false;
    }

    pub fn total_adaa_fallbacks(&self) -> u64 {
        let mut total = self.soft_clip.fallback_count();
        let mut i = 0;
        while i < MAX_FOLD_STAGES {
            total = total.saturating_add(self.fold_stages[i].fallback_count());
            i += 1;
        }
        total
    }

    pub fn dc_estimate(&self) -> f64 {
        self.dc_est_state
    }

    #[inline]
    fn process_internal(
        &mut self,
        input: f64,
        p: &[f64; SMOOTHER_COUNT],
        bias_offset: f64,
        bank: &BuchlaParallelCellBank,
        cfg: &BuchlaWavefolderConfig,
    ) -> (f64, u32) {
        let clean_in = sanitize_sample(input);
        let aligned_dry =
            if cfg.align_dry_half_sample && cfg.antialias_mode == AntialiasMode::FirstOrderAdaa {
                if self.has_prev_dry {
                    0.5 * (clean_in + self.prev_dry)
                } else {
                    clean_in
                }
            } else {
                clean_in
            };
        self.prev_dry = clean_in;
        self.has_prev_dry = true;

        let effective_bias = (p[IDX_BIAS] + bias_offset).clamp(-1.0, 1.0);
        let bias_voltage = effective_bias * BIAS_SCALE_FACTOR;
        let mut signal = clean_in * p[IDX_DRIVE] + bias_voltage;
        let mut active_cells = 0u32;

        let mut stage_idx = 0;
        while stage_idx < cfg.fold_stages {
            if stage_idx > 0 {
                signal = signal * STAGE_CASCADE_GAIN + bias_voltage * 0.35;
            }
            active_cells =
                active_cells.saturating_add(bank.count_active_cells(signal, p[IDX_SPREAD]));
            signal = self.fold_stages[stage_idx].process_sample(
                signal,
                bank,
                p[IDX_DEPTH],
                p[IDX_SPREAD],
                cfg.antialias_mode,
                cfg.adaa_epsilon,
            );
            stage_idx += 1;
        }

        let saturated = self.soft_clip.process_sample(
            signal,
            p[IDX_CLIP],
            cfg.soft_clip_curve,
            cfg.antialias_mode,
            cfg.adaa_epsilon,
        );
        let blocked = if cfg.dc_blocker_enabled {
            self.dc_blocker.process_sample(saturated)
        } else {
            saturated
        };
        let wet = blocked * p[IDX_OUT];
        let mixed = flush_denormal(aligned_dry * (1.0 - p[IDX_MIX]) + wet * p[IDX_MIX]);
        self.dc_est_state =
            flush_denormal(self.dc_est_state + self.dc_est_coeff * (mixed - self.dc_est_state));
        (mixed, active_cells)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WavefolderBlockMetrics {
    pub frames_processed: usize,
    pub peak_input: f64,
    pub peak_output: f64,
    pub rms_output_left: f64,
    pub rms_output_right: f64,
    pub dc_offset_left: f64,
    pub dc_offset_right: f64,
    pub adaa_fallback_count: u64,
    pub fold_cell_activations: u64,
}

#[derive(Debug, Clone)]
pub struct BuchlaWavefolderStereoProcessor {
    config: BuchlaWavefolderConfig,
    bank: BuchlaParallelCellBank,
    smoothers: [OnePoleSmoother; SMOOTHER_COUNT],
    left: BuchlaWavefolderChannel,
    right: BuchlaWavefolderChannel,
    bypass: bool,
}

impl BuchlaWavefolderStereoProcessor {
    pub fn new(config: BuchlaWavefolderConfig) -> Result<Self, WavefolderError> {
        config.validate()?;
        let vals = config.param_array();
        let mut smoothers =
            [OnePoleSmoother::new(0.0, config.sample_rate_hz, config.smoothing_ms); SMOOTHER_COUNT];
        let mut i = 0;
        while i < SMOOTHER_COUNT {
            smoothers[i].snap(vals[i]);
            i += 1;
        }
        Ok(Self {
            bank: BuchlaParallelCellBank::from_voicing(config.voicing),
            smoothers,
            left: BuchlaWavefolderChannel::new(config.sample_rate_hz, config.dc_blocker_hz),
            right: BuchlaWavefolderChannel::new(config.sample_rate_hz, config.dc_blocker_hz),
            config,
            bypass: false,
        })
    }

    pub fn from_preset(
        preset: WavefolderPreset,
        sample_rate_hz: f64,
    ) -> Result<Self, WavefolderError> {
        Self::new(preset.to_config(sample_rate_hz))
    }

    pub fn config(&self) -> BuchlaWavefolderConfig {
        self.config
    }

    pub fn cell_bank(&self) -> BuchlaParallelCellBank {
        self.bank
    }

    pub fn set_config(&mut self, config: BuchlaWavefolderConfig) -> Result<(), WavefolderError> {
        config.validate()?;
        self.bank = BuchlaParallelCellBank::from_voicing(config.voicing);
        let vals = config.param_array();
        let mut i = 0;
        while i < SMOOTHER_COUNT {
            self.smoothers[i].configure(config.sample_rate_hz, config.smoothing_ms);
            self.smoothers[i].set_target(vals[i]);
            i += 1;
        }
        self.left
            .configure(config.sample_rate_hz, config.dc_blocker_hz);
        self.right
            .configure(config.sample_rate_hz, config.dc_blocker_hz);
        self.config = config;
        Ok(())
    }

    pub fn set_drive(&mut self, drive: f64) -> Result<(), WavefolderError> {
        check_range(drive, 0.25, 32.0, WavefolderError::InvalidDrive)?;
        self.config.drive = drive;
        self.smoothers[IDX_DRIVE].set_target(drive);
        Ok(())
    }

    pub fn set_symmetry_bias(&mut self, bias: f64) -> Result<(), WavefolderError> {
        check_range(bias, -1.0, 1.0, WavefolderError::InvalidSymmetryBias)?;
        self.config.symmetry_bias = bias;
        self.smoothers[IDX_BIAS].set_target(bias);
        Ok(())
    }

    pub fn set_dry_wet(&mut self, dry_wet: f64) -> Result<(), WavefolderError> {
        check_range(dry_wet, 0.0, 1.0, WavefolderError::InvalidDryWet)?;
        self.config.dry_wet = dry_wet;
        self.smoothers[IDX_MIX].set_target(dry_wet);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypass
    }

    pub fn reset(&mut self) {
        let vals = self.config.param_array();
        let mut i = 0;
        while i < SMOOTHER_COUNT {
            self.smoothers[i].configure(self.config.sample_rate_hz, self.config.smoothing_ms);
            self.smoothers[i].snap(vals[i]);
            i += 1;
        }
        self.left.reset();
        self.right.reset();
    }

    pub fn total_adaa_fallbacks(&self) -> u64 {
        self.left
            .total_adaa_fallbacks()
            .saturating_add(self.right.total_adaa_fallbacks())
    }

    pub fn dc_estimates(&self) -> (f64, f64) {
        (self.left.dc_estimate(), self.right.dc_estimate())
    }

    pub fn smoothers_settled(&self) -> bool {
        let mut i = 0;
        while i < SMOOTHER_COUNT {
            if !self.smoothers[i].is_settled() {
                return false;
            }
            i += 1;
        }
        true
    }

    #[inline]
    fn next_params(&mut self) -> [f64; SMOOTHER_COUNT] {
        let mut out = [0.0; SMOOTHER_COUNT];
        let mut i = 0;
        while i < SMOOTHER_COUNT {
            out[i] = self.smoothers[i].next_sample();
            i += 1;
        }
        out
    }

    #[inline]
    fn process_stereo_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64, u64) {
        let in_l = sanitize_sample(left_in);
        let in_r = sanitize_sample(right_in);
        let p = self.next_params();
        if self.bypass {
            return (in_l, in_r, 0);
        }
        let (out_l, act_l) =
            self.left
                .process_internal(in_l, &p, -p[IDX_STEREO], &self.bank, &self.config);
        let (out_r, act_r) =
            self.right
                .process_internal(in_r, &p, p[IDX_STEREO], &self.bank, &self.config);
        (out_l, out_r, (act_l as u64).saturating_add(act_r as u64))
    }

    #[inline]
    pub fn process_sample_stereo(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let (l, r, _) = self.process_stereo_frame(left_in, right_in);
        (l, r)
    }

    fn build_metrics(
        &self,
        frames: usize,
        peak_in: f64,
        peak_out: f64,
        sq_l: f64,
        sq_r: f64,
        fb0: u64,
        acts: u64,
    ) -> WavefolderBlockMetrics {
        let inv_n = 1.0 / (frames as f64);
        WavefolderBlockMetrics {
            frames_processed: frames,
            peak_input: peak_in,
            peak_output: peak_out,
            rms_output_left: sqrt_f64(sq_l * inv_n),
            rms_output_right: sqrt_f64(sq_r * inv_n),
            dc_offset_left: self.left.dc_estimate(),
            dc_offset_right: self.right.dc_estimate(),
            adaa_fallback_count: self.total_adaa_fallbacks().saturating_sub(fb0),
            fold_cell_activations: acts,
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<WavefolderBlockMetrics, WavefolderError> {
        if left.len() != right.len() {
            return Err(WavefolderError::MismatchedStereoBuffers);
        }
        if left.is_empty() {
            return Err(WavefolderError::EmptyAudioBuffer);
        }
        let fb0 = self.total_adaa_fallbacks();
        let (mut pin, mut pout, mut sql, mut sqr, mut acts) =
            (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0u64);
        let mut i = 0;
        while i < left.len() {
            let (il, ir) = (sanitize_sample(left[i]), sanitize_sample(right[i]));
            let (ol, or, a) = self.process_stereo_frame(il, ir);
            left[i] = ol;
            right[i] = or;
            pin = pin.max(abs_f64(il)).max(abs_f64(ir));
            pout = pout.max(abs_f64(ol)).max(abs_f64(or));
            sql += ol * ol;
            sqr += or * or;
            acts = acts.saturating_add(a);
            i += 1;
        }
        Ok(self.build_metrics(left.len(), pin, pout, sql, sqr, fb0, acts))
    }

    pub fn process_interleaved_stereo(
        &mut self,
        interleaved: &mut [f64],
    ) -> Result<WavefolderBlockMetrics, WavefolderError> {
        if interleaved.is_empty() {
            return Err(WavefolderError::EmptyAudioBuffer);
        }
        if !interleaved.len().is_multiple_of(2) {
            return Err(WavefolderError::OddInterleavedLength);
        }
        let frames = interleaved.len() / 2;
        let fb0 = self.total_adaa_fallbacks();
        let (mut pin, mut pout, mut sql, mut sqr, mut acts) =
            (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0u64);
        let mut f = 0;
        while f < frames {
            let idx = f * 2;
            let (il, ir) = (
                sanitize_sample(interleaved[idx]),
                sanitize_sample(interleaved[idx + 1]),
            );
            let (ol, or, a) = self.process_stereo_frame(il, ir);
            interleaved[idx] = ol;
            interleaved[idx + 1] = or;
            pin = pin.max(abs_f64(il)).max(abs_f64(ir));
            pout = pout.max(abs_f64(ol)).max(abs_f64(or));
            sql += ol * ol;
            sqr += or * or;
            acts = acts.saturating_add(a);
            f += 1;
        }
        Ok(self.build_metrics(frames, pin, pout, sql, sqr, fb0, acts))
    }

    pub fn process_block_f32_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<WavefolderBlockMetrics, WavefolderError> {
        if left.len() != right.len() {
            return Err(WavefolderError::MismatchedStereoBuffers);
        }
        if left.is_empty() {
            return Err(WavefolderError::EmptyAudioBuffer);
        }
        let fb0 = self.total_adaa_fallbacks();
        let (mut pin, mut pout, mut sql, mut sqr, mut acts) =
            (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0u64);
        let mut i = 0;
        while i < left.len() {
            let (il, ir) = (
                sanitize_sample(left[i] as f64),
                sanitize_sample(right[i] as f64),
            );
            let (ol, or, a) = self.process_stereo_frame(il, ir);
            left[i] = ol as f32;
            right[i] = or as f32;
            pin = pin.max(abs_f64(il)).max(abs_f64(ir));
            pout = pout.max(abs_f64(ol)).max(abs_f64(or));
            sql += ol * ol;
            sqr += or * or;
            acts = acts.saturating_add(a);
            i += 1;
        }
        Ok(self.build_metrics(left.len(), pin, pout, sql, sqr, fb0, acts))
    }
}
