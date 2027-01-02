use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_TRIM_DB: f64 = -60.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_DOWNMIX_DB: f64 = -24.0;
const MAX_DOWNMIX_DB: f64 = 0.0;
const DEFAULT_CENTER_DOWNMIX_DB: f64 = -3.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const EPSILON_POWER: f64 = 1.0e-6;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const MAX_AUTOMATION_POINTS: usize = 16_384;
const MAX_PRESETS: usize = 256;
const FRAC_1_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const INV_SQRT_3: f64 = 0.577_350_269_189_625_8;
const ONE_THIRD: f64 = 1.0 / 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LcrChannel {
    Left,
    Center,
    Right,
}

impl LcrChannel {
    pub fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Center => 1,
            Self::Right => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左声道",
            Self::Center => "中置声道",
            Self::Right => "右声道",
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::Left, Self::Center, Self::Right]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LcrPanLaw {
    ConstantPower,
    EqualGainLinear,
    Compensated4p5Db,
}

impl LcrPanLaw {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ConstantPower => "等功率声像律（-3 dB）",
            Self::EqualGainLinear => "等增益线性声像律（-6 dB）",
            Self::Compensated4p5Db => "折中补偿声像律（-4.5 dB）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CenterRoutingMode {
    DiscreteCenter,
    PhantomOnly,
    HybridCenterPct,
}

impl CenterRoutingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DiscreteCenter => "独立物理中置",
            Self::PhantomOnly => "纯虚像中置",
            Self::HybridCenterPct => "中置比例混合分配",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DivergenceLaw {
    ConstantPower,
    LinearBlend,
    SmoothCosine,
}

impl DivergenceLaw {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ConstantPower => "等功率发散曲线",
            Self::LinearBlend => "线性幅度发散曲线",
            Self::SmoothCosine => "平滑余弦发散曲线",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LcrPannerError {
    NonFiniteParameter {
        field: &'static str,
    },
    OutOfRangeParameter {
        field: &'static str,
        value_bits: u64,
        min_desc: &'static str,
        max_desc: &'static str,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBlockLength {
        expected: usize,
        actual: usize,
    },
    EmptyPresetName,
    PresetNameTooLong {
        length: usize,
    },
    PresetLimitExceeded {
        max_allowed: usize,
    },
    DuplicateAutomationOffset {
        sample_offset: u64,
    },
    AutomationLimitExceeded {
        max_allowed: usize,
    },
    EmptyAutomationLane,
    NonFiniteAudioSample {
        channel: LcrChannel,
        frame_index: usize,
    },
    PresetNotFound {
        name: String,
    },
    DownmixCoefficientInvalid {
        center_db_bits: u64,
    },
    EnergyConservationViolation {
        delta_milli: u64,
    },
}

impl LcrPannerError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteParameter { .. } => "声像参数包含非法数值（NaN 或无穷大）",
            Self::OutOfRangeParameter { .. } => "声像参数超出允许范围",
            Self::InvalidSampleRate { .. } => "采样率超出支持范围（8000 Hz 至 384000 Hz）",
            Self::InvalidBlockLength { .. } => "音频块输入输出缓冲长度不一致",
            Self::EmptyPresetName => "预设名称不能为空",
            Self::PresetNameTooLong { .. } => "预设名称长度超出上限",
            Self::PresetLimitExceeded { .. } => "预设数量超出注册表上限",
            Self::DuplicateAutomationOffset { .. } => "自动化曲线存在重复采样偏移点",
            Self::AutomationLimitExceeded { .. } => "自动化控制点数量超出上限",
            Self::EmptyAutomationLane => "自动化曲线不包含任何控制点",
            Self::NonFiniteAudioSample { .. } => "音频采样包含非法数值（NaN 或无穷大）",
            Self::PresetNotFound { .. } => "未找到指定的 LCR 声像预设",
            Self::DownmixCoefficientInvalid { .. } => "LCR 下混中置衰减系数非法或超出范围",
            Self::EnergyConservationViolation { .. } => "LCR 能量守恒校验未通过",
        }
    }
}

impl fmt::Display for LcrPannerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for LcrPannerError {}

fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else if value == 0.0 {
        0.0
    } else {
        value
    }
}

fn db_to_linear(db: f64) -> f64 {
    let clean = sanitize_f64(db);
    (10.0_f64).powf(clean / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    let clean = sanitize_f64(linear).abs();
    if clean <= DENORMAL_THRESHOLD {
        -120.0
    } else {
        20.0 * clean.log10()
    }
}

fn fnv1a_feed_bytes(state: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *state ^= u64::from(*byte);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_feed_f64(state: &mut u64, value: f64) {
    let normalized = sanitize_f64(value);
    fnv1a_feed_bytes(state, &normalized.to_le_bytes());
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LcrGains {
    pub left: f64,
    pub center: f64,
    pub right: f64,
}

impl LcrGains {
    pub fn zero() -> Self {
        Self {
            left: 0.0,
            center: 0.0,
            right: 0.0,
        }
    }

    pub fn is_finite(self) -> bool {
        self.left.is_finite() && self.center.is_finite() && self.right.is_finite()
    }

    pub fn total_power(self) -> f64 {
        sanitize_f64(self.left * self.left + self.center * self.center + self.right * self.right)
    }

    pub fn total_amplitude(self) -> f64 {
        sanitize_f64(self.left.abs() + self.center.abs() + self.right.abs())
    }

    pub fn energy_db(self) -> f64 {
        let p = self.total_power();
        if p <= DENORMAL_THRESHOLD {
            -120.0
        } else {
            10.0 * p.log10()
        }
    }

    pub fn channel_gain(self, channel: LcrChannel) -> f64 {
        match channel {
            LcrChannel::Left => self.left,
            LcrChannel::Center => self.center,
            LcrChannel::Right => self.right,
        }
    }

    pub fn to_array(self) -> [f64; 3] {
        [self.left, self.center, self.right]
    }

    pub fn dominant_channel(self) -> LcrChannel {
        let l = self.left.abs();
        let c = self.center.abs();
        let r = self.right.abs();
        if c >= l && c >= r {
            LcrChannel::Center
        } else if l >= r {
            LcrChannel::Left
        } else {
            LcrChannel::Right
        }
    }

    pub fn phantom_balance(self) -> f64 {
        let denom = self.left.abs() + self.right.abs();
        if denom <= DENORMAL_THRESHOLD {
            0.0
        } else {
            sanitize_f64((self.right.abs() - self.left.abs()) / denom)
        }
    }

    pub fn normalize_power(self, target_power: f64) -> Self {
        if target_power <= DENORMAL_THRESHOLD {
            return Self::zero();
        }
        let current = self.total_power();
        if current <= DENORMAL_THRESHOLD {
            return Self::zero();
        }
        let scale = (target_power / current).sqrt();
        Self {
            left: sanitize_f64(self.left * scale),
            center: sanitize_f64(self.center * scale),
            right: sanitize_f64(self.right * scale),
        }
    }

    pub fn normalize_amplitude(self, target_amp: f64) -> Self {
        if target_amp <= DENORMAL_THRESHOLD {
            return Self::zero();
        }
        let current = self.total_amplitude();
        if current <= DENORMAL_THRESHOLD {
            return Self::zero();
        }
        let scale = target_amp / current;
        Self {
            left: sanitize_f64(self.left * scale),
            center: sanitize_f64(self.center * scale),
            right: sanitize_f64(self.right * scale),
        }
    }

    pub fn fingerprint(self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        fnv1a_feed_f64(&mut h, self.left);
        fnv1a_feed_f64(&mut h, self.center);
        fnv1a_feed_f64(&mut h, self.right);
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LcrFrame {
    pub left: f64,
    pub center: f64,
    pub right: f64,
}

impl LcrFrame {
    pub fn zero() -> Self {
        Self {
            left: 0.0,
            center: 0.0,
            right: 0.0,
        }
    }

    pub fn sanitized(self) -> Self {
        Self {
            left: sanitize_f64(self.left),
            center: sanitize_f64(self.center),
            right: sanitize_f64(self.right),
        }
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            left: sanitize_f64(self.left + other.left),
            center: sanitize_f64(self.center + other.center),
            right: sanitize_f64(self.right + other.right),
        }
    }

    pub fn downmix_stereo(self, center_downmix_db: f64) -> Result<[f64; 2], LcrPannerError> {
        if !center_downmix_db.is_finite() {
            return Err(LcrPannerError::DownmixCoefficientInvalid {
                center_db_bits: center_downmix_db.to_bits(),
            });
        }
        if !(MIN_DOWNMIX_DB..=MAX_DOWNMIX_DB).contains(&center_downmix_db) {
            return Err(LcrPannerError::DownmixCoefficientInvalid {
                center_db_bits: center_downmix_db.to_bits(),
            });
        }
        let c_gain = db_to_linear(center_downmix_db);
        let lo = sanitize_f64(self.left + self.center * c_gain);
        let ro = sanitize_f64(self.right + self.center * c_gain);
        Ok([lo, ro])
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LcrPannerParams {
    pub pan: f64,
    pub divergence: f64,
    pub center_pct: f64,
    pub input_trim_db: f64,
    pub pan_law: LcrPanLaw,
    pub center_mode: CenterRoutingMode,
    pub divergence_law: DivergenceLaw,
    pub invert_center_polarity: bool,
}

impl Default for LcrPannerParams {
    fn default() -> Self {
        Self {
            pan: 0.0,
            divergence: 0.0,
            center_pct: 100.0,
            input_trim_db: 0.0,
            pan_law: LcrPanLaw::ConstantPower,
            center_mode: CenterRoutingMode::HybridCenterPct,
            divergence_law: DivergenceLaw::ConstantPower,
            invert_center_polarity: false,
        }
    }
}

impl LcrPannerParams {
    pub fn validate(self) -> Result<Self, LcrPannerError> {
        if !self.pan.is_finite() {
            return Err(LcrPannerError::NonFiniteParameter { field: "pan" });
        }
        if !(-1.0..=1.0).contains(&self.pan) {
            return Err(LcrPannerError::OutOfRangeParameter {
                field: "pan",
                value_bits: self.pan.to_bits(),
                min_desc: "-1.0",
                max_desc: "1.0",
            });
        }
        if !self.divergence.is_finite() {
            return Err(LcrPannerError::NonFiniteParameter {
                field: "divergence",
            });
        }
        if !(0.0..=1.0).contains(&self.divergence) {
            return Err(LcrPannerError::OutOfRangeParameter {
                field: "divergence",
                value_bits: self.divergence.to_bits(),
                min_desc: "0.0",
                max_desc: "1.0",
            });
        }
        if !self.center_pct.is_finite() {
            return Err(LcrPannerError::NonFiniteParameter {
                field: "center_pct",
            });
        }
        if !(0.0..=100.0).contains(&self.center_pct) {
            return Err(LcrPannerError::OutOfRangeParameter {
                field: "center_pct",
                value_bits: self.center_pct.to_bits(),
                min_desc: "0.0",
                max_desc: "100.0",
            });
        }
        if !self.input_trim_db.is_finite() {
            return Err(LcrPannerError::NonFiniteParameter {
                field: "input_trim_db",
            });
        }
        if !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&self.input_trim_db) {
            return Err(LcrPannerError::OutOfRangeParameter {
                field: "input_trim_db",
                value_bits: self.input_trim_db.to_bits(),
                min_desc: "-60.0",
                max_desc: "24.0",
            });
        }
        Ok(Self {
            pan: sanitize_f64(self.pan),
            divergence: sanitize_f64(self.divergence),
            center_pct: sanitize_f64(self.center_pct),
            input_trim_db: sanitize_f64(self.input_trim_db),
            pan_law: self.pan_law,
            center_mode: self.center_mode,
            divergence_law: self.divergence_law,
            invert_center_polarity: self.invert_center_polarity,
        })
    }

    pub fn effective_center_ratio(self) -> f64 {
        match self.center_mode {
            CenterRoutingMode::PhantomOnly => 0.0,
            CenterRoutingMode::DiscreteCenter => 1.0,
            CenterRoutingMode::HybridCenterPct => sanitize_f64(self.center_pct / 100.0),
        }
    }

    pub fn fingerprint(self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        fnv1a_feed_f64(&mut h, self.pan);
        fnv1a_feed_f64(&mut h, self.divergence);
        fnv1a_feed_f64(&mut h, self.center_pct);
        fnv1a_feed_f64(&mut h, self.input_trim_db);
        let law_tag = match self.pan_law {
            LcrPanLaw::ConstantPower => 1_u8,
            LcrPanLaw::EqualGainLinear => 2_u8,
            LcrPanLaw::Compensated4p5Db => 3_u8,
        };
        let mode_tag = match self.center_mode {
            CenterRoutingMode::DiscreteCenter => 1_u8,
            CenterRoutingMode::PhantomOnly => 2_u8,
            CenterRoutingMode::HybridCenterPct => 3_u8,
        };
        let div_tag = match self.divergence_law {
            DivergenceLaw::ConstantPower => 1_u8,
            DivergenceLaw::LinearBlend => 2_u8,
            DivergenceLaw::SmoothCosine => 3_u8,
        };
        let inv_tag = if self.invert_center_polarity {
            1_u8
        } else {
            0_u8
        };
        fnv1a_feed_bytes(&mut h, &[law_tag, mode_tag, div_tag, inv_tag]);
        h
    }
}

fn compute_pair_weights(t: f64, pan_law: LcrPanLaw) -> (f64, f64) {
    let clamped = t.clamp(0.0, 1.0);
    match pan_law {
        LcrPanLaw::ConstantPower => {
            let angle = clamped * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        LcrPanLaw::EqualGainLinear => (1.0 - clamped, clamped),
        LcrPanLaw::Compensated4p5Db => {
            let angle = clamped * FRAC_PI_2;
            let cp_a = angle.cos();
            let cp_b = angle.sin();
            let ln_a = 1.0 - clamped;
            let ln_b = clamped;
            let a = (cp_a * ln_a).sqrt();
            let b = (cp_b * ln_b).sqrt();
            (sanitize_f64(a), sanitize_f64(b))
        }
    }
}

fn compute_divergence_alpha(divergence: f64, law: DivergenceLaw) -> f64 {
    let d = divergence.clamp(0.0, 1.0);
    match law {
        DivergenceLaw::ConstantPower => d,
        DivergenceLaw::LinearBlend => d,
        DivergenceLaw::SmoothCosine => {
            let angle = d * FRAC_PI_2;
            let s = angle.sin();
            sanitize_f64(s * s)
        }
    }
}

fn compute_base_lcr_gains(pan: f64, pan_law: LcrPanLaw) -> LcrGains {
    if pan <= 0.0 {
        let t = -pan;
        let (c_w, l_w) = compute_pair_weights(t, pan_law);
        LcrGains {
            left: sanitize_f64(l_w),
            center: sanitize_f64(c_w),
            right: 0.0,
        }
    } else {
        let t = pan;
        let (c_w, r_w) = compute_pair_weights(t, pan_law);
        LcrGains {
            left: 0.0,
            center: sanitize_f64(c_w),
            right: sanitize_f64(r_w),
        }
    }
}

fn apply_center_split(base: LcrGains, center_ratio: f64, pan_law: LcrPanLaw) -> LcrGains {
    let ratio = center_ratio.clamp(0.0, 1.0);
    let discrete_c = base.center * ratio;
    let spilled_c = base.center * (1.0 - ratio);
    if spilled_c <= DENORMAL_THRESHOLD {
        return LcrGains {
            left: sanitize_f64(base.left),
            center: sanitize_f64(discrete_c),
            right: sanitize_f64(base.right),
        };
    }
    match pan_law {
        LcrPanLaw::ConstantPower => {
            let left_power = base.left * base.left + 0.5 * spilled_c * spilled_c;
            let right_power = base.right * base.right + 0.5 * spilled_c * spilled_c;
            let mut result = LcrGains {
                left: sanitize_f64(left_power.sqrt()),
                center: sanitize_f64(discrete_c),
                right: sanitize_f64(right_power.sqrt()),
            };
            let target_power = base.total_power();
            if result.total_power() > DENORMAL_THRESHOLD {
                result = result.normalize_power(target_power);
            }
            result
        }
        LcrPanLaw::EqualGainLinear => LcrGains {
            left: sanitize_f64(base.left + 0.5 * spilled_c),
            center: sanitize_f64(discrete_c),
            right: sanitize_f64(base.right + 0.5 * spilled_c),
        },
        LcrPanLaw::Compensated4p5Db => {
            let phantom_each = spilled_c * (0.5 * (FRAC_1_SQRT_2 + 0.5));
            LcrGains {
                left: sanitize_f64(base.left + phantom_each),
                center: sanitize_f64(discrete_c),
                right: sanitize_f64(base.right + phantom_each),
            }
        }
    }
}

fn apply_divergence_spread(
    focused: LcrGains,
    divergence: f64,
    law: DivergenceLaw,
    pan_law: LcrPanLaw,
) -> LcrGains {
    let alpha = compute_divergence_alpha(divergence, law);
    if alpha <= DENORMAL_THRESHOLD {
        return focused;
    }
    match pan_law {
        LcrPanLaw::ConstantPower => {
            let target_power = focused.total_power();
            if target_power <= DENORMAL_THRESHOLD {
                return LcrGains::zero();
            }
            let uniform = target_power.sqrt() * INV_SQRT_3;
            let l_sq = focused.left * focused.left * (1.0 - alpha) + uniform * uniform * alpha;
            let c_sq = focused.center * focused.center * (1.0 - alpha) + uniform * uniform * alpha;
            let r_sq = focused.right * focused.right * (1.0 - alpha) + uniform * uniform * alpha;
            LcrGains {
                left: sanitize_f64(l_sq.max(0.0).sqrt()),
                center: sanitize_f64(c_sq.max(0.0).sqrt()),
                right: sanitize_f64(r_sq.max(0.0).sqrt()),
            }
        }
        LcrPanLaw::EqualGainLinear => {
            let target_amp = focused.total_amplitude();
            let uniform = target_amp * ONE_THIRD;
            LcrGains {
                left: sanitize_f64(focused.left * (1.0 - alpha) + uniform * alpha),
                center: sanitize_f64(focused.center * (1.0 - alpha) + uniform * alpha),
                right: sanitize_f64(focused.right * (1.0 - alpha) + uniform * alpha),
            }
        }
        LcrPanLaw::Compensated4p5Db => {
            let target_power = focused.total_power();
            let uniform_p = target_power.sqrt() * INV_SQRT_3;
            let l = focused.left * (1.0 - alpha) + uniform_p * alpha;
            let c = focused.center * (1.0 - alpha) + uniform_p * alpha;
            let r = focused.right * (1.0 - alpha) + uniform_p * alpha;
            LcrGains {
                left: sanitize_f64(l),
                center: sanitize_f64(c),
                right: sanitize_f64(r),
            }
        }
    }
}

pub fn compute_lcr_gains(params: LcrPannerParams) -> Result<LcrGains, LcrPannerError> {
    let valid = params.validate()?;
    let base = compute_base_lcr_gains(valid.pan, valid.pan_law);
    let center_ratio = valid.effective_center_ratio();
    let split = apply_center_split(base, center_ratio, valid.pan_law);
    let spread =
        apply_divergence_spread(split, valid.divergence, valid.divergence_law, valid.pan_law);
    let trim = db_to_linear(valid.input_trim_db);
    let center_sign = if valid.invert_center_polarity {
        -1.0
    } else {
        1.0
    };
    Ok(LcrGains {
        left: sanitize_f64(spread.left * trim),
        center: sanitize_f64(spread.center * trim * center_sign),
        right: sanitize_f64(spread.right * trim),
    })
}

pub fn compute_lcr_gains_db(params: LcrPannerParams) -> Result<[f64; 3], LcrPannerError> {
    let g = compute_lcr_gains(params)?;
    Ok([
        linear_to_db(g.left),
        linear_to_db(g.center),
        linear_to_db(g.right),
    ])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StereoInputMode {
    SumToMono,
    DualPan { left_pan: f64, right_pan: f64 },
    MidSideSplit { width: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoToLcrReport {
    pub left_bus_gains: LcrGains,
    pub right_bus_gains: LcrGains,
    pub combined_gains: LcrGains,
    pub power_conservation_ratio: f64,
}

pub fn compute_stereo_lcr_matrix(
    mode: StereoInputMode,
    base_params: LcrPannerParams,
) -> Result<StereoToLcrReport, LcrPannerError> {
    let valid = base_params.validate()?;
    let (left_bus_gains, right_bus_gains) = match mode {
        StereoInputMode::SumToMono => {
            let g = compute_lcr_gains(valid)?;
            let half = LcrGains {
                left: sanitize_f64(g.left * FRAC_1_SQRT_2),
                center: sanitize_f64(g.center * FRAC_1_SQRT_2),
                right: sanitize_f64(g.right * FRAC_1_SQRT_2),
            };
            (half, half)
        }
        StereoInputMode::DualPan {
            left_pan,
            right_pan,
        } => {
            let mut lp = valid;
            lp.pan = left_pan;
            let mut rp = valid;
            rp.pan = right_pan;
            (compute_lcr_gains(lp)?, compute_lcr_gains(rp)?)
        }
        StereoInputMode::MidSideSplit { width } => {
            if !width.is_finite() {
                return Err(LcrPannerError::NonFiniteParameter { field: "width" });
            }
            if !(0.0..=1.0).contains(&width) {
                return Err(LcrPannerError::OutOfRangeParameter {
                    field: "width",
                    value_bits: width.to_bits(),
                    min_desc: "0.0",
                    max_desc: "1.0",
                });
            }
            let mut lp = valid;
            lp.pan = -width;
            let mut rp = valid;
            rp.pan = width;
            (compute_lcr_gains(lp)?, compute_lcr_gains(rp)?)
        }
    };
    let combined = LcrGains {
        left: sanitize_f64(left_bus_gains.left + right_bus_gains.left),
        center: sanitize_f64(left_bus_gains.center + right_bus_gains.center),
        right: sanitize_f64(left_bus_gains.right + right_bus_gains.right),
    };
    let trim_lin = db_to_linear(valid.input_trim_db);
    let expected_power = match mode {
        StereoInputMode::SumToMono => trim_lin * trim_lin,
        StereoInputMode::DualPan { .. } | StereoInputMode::MidSideSplit { .. } => {
            2.0 * trim_lin * trim_lin
        }
    };
    let actual_power = left_bus_gains.total_power() + right_bus_gains.total_power();
    let ratio = if expected_power <= DENORMAL_THRESHOLD {
        0.0
    } else {
        sanitize_f64(actual_power / expected_power)
    };
    Ok(StereoToLcrReport {
        left_bus_gains,
        right_bus_gains,
        combined_gains: combined,
        power_conservation_ratio: ratio,
    })
}

pub fn process_mono_sample(sample: f64, gains: LcrGains) -> Result<LcrFrame, LcrPannerError> {
    if !sample.is_finite() {
        return Err(LcrPannerError::NonFiniteAudioSample {
            channel: LcrChannel::Center,
            frame_index: 0,
        });
    }
    let clean = sanitize_f64(sample);
    Ok(LcrFrame {
        left: sanitize_f64(clean * gains.left),
        center: sanitize_f64(clean * gains.center),
        right: sanitize_f64(clean * gains.right),
    })
}

pub fn process_stereo_sample(
    left_in: f64,
    right_in: f64,
    matrix: StereoToLcrReport,
) -> Result<LcrFrame, LcrPannerError> {
    if !left_in.is_finite() {
        return Err(LcrPannerError::NonFiniteAudioSample {
            channel: LcrChannel::Left,
            frame_index: 0,
        });
    }
    if !right_in.is_finite() {
        return Err(LcrPannerError::NonFiniteAudioSample {
            channel: LcrChannel::Right,
            frame_index: 0,
        });
    }
    let l = sanitize_f64(left_in);
    let r = sanitize_f64(right_in);
    Ok(LcrFrame {
        left: sanitize_f64(l * matrix.left_bus_gains.left + r * matrix.right_bus_gains.left),
        center: sanitize_f64(l * matrix.left_bus_gains.center + r * matrix.right_bus_gains.center),
        right: sanitize_f64(l * matrix.left_bus_gains.right + r * matrix.right_bus_gains.right),
    })
}

pub fn process_mono_block(
    input: &[f64],
    out_left: &mut [f64],
    out_center: &mut [f64],
    out_right: &mut [f64],
    params: LcrPannerParams,
) -> Result<LcrGains, LcrPannerError> {
    let n = input.len();
    if out_left.len() != n || out_center.len() != n || out_right.len() != n {
        let actual = out_left.len().min(out_center.len()).min(out_right.len());
        return Err(LcrPannerError::InvalidBlockLength {
            expected: n,
            actual,
        });
    }
    let gains = compute_lcr_gains(params)?;
    for (idx, sample) in input.iter().copied().enumerate() {
        if !sample.is_finite() {
            return Err(LcrPannerError::NonFiniteAudioSample {
                channel: LcrChannel::Center,
                frame_index: idx,
            });
        }
        let s = sanitize_f64(sample);
        out_left[idx] = sanitize_f64(s * gains.left);
        out_center[idx] = sanitize_f64(s * gains.center);
        out_right[idx] = sanitize_f64(s * gains.right);
    }
    Ok(gains)
}

pub fn process_stereo_block(
    in_left: &[f64],
    in_right: &[f64],
    out_left: &mut [f64],
    out_center: &mut [f64],
    out_right: &mut [f64],
    mode: StereoInputMode,
    base_params: LcrPannerParams,
) -> Result<StereoToLcrReport, LcrPannerError> {
    let n = in_left.len();
    if in_right.len() != n || out_left.len() != n || out_center.len() != n || out_right.len() != n {
        let actual = in_right
            .len()
            .min(out_left.len())
            .min(out_center.len())
            .min(out_right.len());
        return Err(LcrPannerError::InvalidBlockLength {
            expected: n,
            actual,
        });
    }
    let matrix = compute_stereo_lcr_matrix(mode, base_params)?;
    for idx in 0..n {
        let l = in_left[idx];
        let r = in_right[idx];
        if !l.is_finite() {
            return Err(LcrPannerError::NonFiniteAudioSample {
                channel: LcrChannel::Left,
                frame_index: idx,
            });
        }
        if !r.is_finite() {
            return Err(LcrPannerError::NonFiniteAudioSample {
                channel: LcrChannel::Right,
                frame_index: idx,
            });
        }
        let cl = sanitize_f64(l);
        let cr = sanitize_f64(r);
        out_left[idx] =
            sanitize_f64(cl * matrix.left_bus_gains.left + cr * matrix.right_bus_gains.left);
        out_center[idx] =
            sanitize_f64(cl * matrix.left_bus_gains.center + cr * matrix.right_bus_gains.center);
        out_right[idx] =
            sanitize_f64(cl * matrix.left_bus_gains.right + cr * matrix.right_bus_gains.right);
    }
    Ok(matrix)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LcrDownmixSpec {
    pub center_downmix_db: f64,
    pub apply_energy_trim: bool,
}

impl Default for LcrDownmixSpec {
    fn default() -> Self {
        Self {
            center_downmix_db: DEFAULT_CENTER_DOWNMIX_DB,
            apply_energy_trim: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LcrDownmixCheckResult {
    pub stereo_output: [f64; 2],
    pub lcr_power: f64,
    pub stereo_power: f64,
    pub power_delta_db: f64,
}

pub fn evaluate_downmix_compatibility(
    gains: LcrGains,
    spec: LcrDownmixSpec,
) -> Result<LcrDownmixCheckResult, LcrPannerError> {
    let frame = LcrFrame {
        left: gains.left,
        center: gains.center,
        right: gains.right,
    };
    let mut stereo = frame.downmix_stereo(spec.center_downmix_db)?;
    let lcr_power = gains.total_power();
    if spec.apply_energy_trim {
        let raw_stereo_power = stereo[0] * stereo[0] + stereo[1] * stereo[1];
        if raw_stereo_power > DENORMAL_THRESHOLD && lcr_power > DENORMAL_THRESHOLD {
            let scale = (lcr_power / raw_stereo_power).sqrt();
            stereo[0] = sanitize_f64(stereo[0] * scale);
            stereo[1] = sanitize_f64(stereo[1] * scale);
        }
    }
    let stereo_power = sanitize_f64(stereo[0] * stereo[0] + stereo[1] * stereo[1]);
    let delta_db = if lcr_power <= DENORMAL_THRESHOLD || stereo_power <= DENORMAL_THRESHOLD {
        0.0
    } else {
        sanitize_f64(10.0 * (stereo_power / lcr_power).log10())
    };
    Ok(LcrDownmixCheckResult {
        stereo_output: stereo,
        lcr_power,
        stereo_power,
        power_delta_db: delta_db,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct LcrAutomationLane {
    sample_rate_hz: u32,
    points: BTreeMap<u64, LcrPannerParams>,
}

impl LcrAutomationLane {
    pub fn new(sample_rate_hz: u32) -> Result<Self, LcrPannerError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(LcrPannerError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            sample_rate_hz,
            points: BTreeMap::new(),
        })
    }

    pub fn default_48k() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            points: BTreeMap::new(),
        }
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    pub fn insert_point(
        &mut self,
        sample_offset: u64,
        params: LcrPannerParams,
    ) -> Result<(), LcrPannerError> {
        if self.points.len() >= MAX_AUTOMATION_POINTS {
            return Err(LcrPannerError::AutomationLimitExceeded {
                max_allowed: MAX_AUTOMATION_POINTS,
            });
        }
        if self.points.contains_key(&sample_offset) {
            return Err(LcrPannerError::DuplicateAutomationOffset { sample_offset });
        }
        let valid = params.validate()?;
        self.points.insert(sample_offset, valid);
        Ok(())
    }

    pub fn sample_params_at(&self, sample_offset: u64) -> Result<LcrPannerParams, LcrPannerError> {
        if self.points.is_empty() {
            return Err(LcrPannerError::EmptyAutomationLane);
        }
        if let Some(exact) = self.points.get(&sample_offset) {
            return Ok(*exact);
        }
        let prev = self.points.range(..sample_offset).next_back();
        let next = self.points.range(sample_offset..).next();
        match (prev, next) {
            (None, Some((_, p))) => Ok(*p),
            (Some((_, p)), None) => Ok(*p),
            (Some((t0, p0)), Some((t1, p1))) => {
                let span = t1.saturating_sub(*t0);
                if span == 0 {
                    return Ok(*p0);
                }
                let alpha = (sample_offset.saturating_sub(*t0) as f64) / (span as f64);
                let inv = 1.0 - alpha;
                Ok(LcrPannerParams {
                    pan: sanitize_f64(p0.pan * inv + p1.pan * alpha),
                    divergence: sanitize_f64(p0.divergence * inv + p1.divergence * alpha),
                    center_pct: sanitize_f64(p0.center_pct * inv + p1.center_pct * alpha),
                    input_trim_db: sanitize_f64(p0.input_trim_db * inv + p1.input_trim_db * alpha),
                    pan_law: p0.pan_law,
                    center_mode: p0.center_mode,
                    divergence_law: p0.divergence_law,
                    invert_center_polarity: p0.invert_center_polarity,
                })
            }
            (None, None) => Err(LcrPannerError::EmptyAutomationLane),
        }
    }

    pub fn evaluate_gains_trajectory(
        &self,
        start_offset: u64,
        frame_count: usize,
        step_frames: usize,
    ) -> Result<Vec<(u64, LcrGains)>, LcrPannerError> {
        if self.points.is_empty() {
            return Err(LcrPannerError::EmptyAutomationLane);
        }
        let stride = step_frames.max(1);
        let mut out = Vec::new();
        let mut rel = 0usize;
        while rel < frame_count {
            let offset = start_offset.saturating_add(rel as u64);
            let params = self.sample_params_at(offset)?;
            let gains = compute_lcr_gains(params)?;
            out.push((offset, gains));
            rel = rel.saturating_add(stride);
        }
        Ok(out)
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        fnv1a_feed_bytes(&mut h, &self.sample_rate_hz.to_le_bytes());
        for (offset, params) in &self.points {
            fnv1a_feed_bytes(&mut h, &offset.to_le_bytes());
            fnv1a_feed_bytes(&mut h, &params.fingerprint().to_le_bytes());
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LcrPresetRegistry {
    presets: BTreeMap<String, LcrPannerParams>,
    tags: BTreeMap<String, BTreeSet<String>>,
}

impl Default for LcrPresetRegistry {
    fn default() -> Self {
        Self::with_builtin_presets()
    }
}

impl LcrPresetRegistry {
    pub fn empty() -> Self {
        Self {
            presets: BTreeMap::new(),
            tags: BTreeMap::new(),
        }
    }

    pub fn with_builtin_presets() -> Self {
        let mut reg = Self::empty();
        let entries = [
            (
                "对白独立中置",
                LcrPannerParams {
                    pan: 0.0,
                    divergence: 0.0,
                    center_pct: 100.0,
                    input_trim_db: 0.0,
                    pan_law: LcrPanLaw::ConstantPower,
                    center_mode: CenterRoutingMode::DiscreteCenter,
                    divergence_law: DivergenceLaw::ConstantPower,
                    invert_center_polarity: false,
                },
                "对白",
            ),
            (
                "音乐纯虚像中置",
                LcrPannerParams {
                    pan: 0.0,
                    divergence: 0.0,
                    center_pct: 0.0,
                    input_trim_db: 0.0,
                    pan_law: LcrPanLaw::ConstantPower,
                    center_mode: CenterRoutingMode::PhantomOnly,
                    divergence_law: DivergenceLaw::ConstantPower,
                    invert_center_polarity: false,
                },
                "音乐",
            ),
            (
                "影视混合中置50%",
                LcrPannerParams {
                    pan: 0.0,
                    divergence: 0.25,
                    center_pct: 50.0,
                    input_trim_db: 0.0,
                    pan_law: LcrPanLaw::ConstantPower,
                    center_mode: CenterRoutingMode::HybridCenterPct,
                    divergence_law: DivergenceLaw::SmoothCosine,
                    invert_center_polarity: false,
                },
                "影视",
            ),
            (
                "环境全发散",
                LcrPannerParams {
                    pan: 0.0,
                    divergence: 1.0,
                    center_pct: 100.0,
                    input_trim_db: 0.0,
                    pan_law: LcrPanLaw::ConstantPower,
                    center_mode: CenterRoutingMode::HybridCenterPct,
                    divergence_law: DivergenceLaw::ConstantPower,
                    invert_center_polarity: false,
                },
                "环境",
            ),
            (
                "极左聚焦",
                LcrPannerParams {
                    pan: -1.0,
                    divergence: 0.0,
                    center_pct: 100.0,
                    input_trim_db: 0.0,
                    pan_law: LcrPanLaw::ConstantPower,
                    center_mode: CenterRoutingMode::DiscreteCenter,
                    divergence_law: DivergenceLaw::ConstantPower,
                    invert_center_polarity: false,
                },
                "基础",
            ),
            (
                "极右聚焦",
                LcrPannerParams {
                    pan: 1.0,
                    divergence: 0.0,
                    center_pct: 100.0,
                    input_trim_db: 0.0,
                    pan_law: LcrPanLaw::ConstantPower,
                    center_mode: CenterRoutingMode::DiscreteCenter,
                    divergence_law: DivergenceLaw::ConstantPower,
                    invert_center_polarity: false,
                },
                "基础",
            ),
        ];
        for (name, params, tag) in entries {
            let _ = reg.register(name, params, &[tag]);
        }
        reg
    }

    pub fn register(
        &mut self,
        name: &str,
        params: LcrPannerParams,
        tag_list: &[&str],
    ) -> Result<(), LcrPannerError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(LcrPannerError::EmptyPresetName);
        }
        if trimmed.chars().count() > 64 {
            return Err(LcrPannerError::PresetNameTooLong {
                length: trimmed.chars().count(),
            });
        }
        if !self.presets.contains_key(trimmed) && self.presets.len() >= MAX_PRESETS {
            return Err(LcrPannerError::PresetLimitExceeded {
                max_allowed: MAX_PRESETS,
            });
        }
        let valid = params.validate()?;
        self.presets.insert(trimmed.to_string(), valid);
        let mut set = BTreeSet::new();
        for t in tag_list {
            let clean = t.trim();
            if !clean.is_empty() {
                set.insert(clean.to_string());
            }
        }
        self.tags.insert(trimmed.to_string(), set);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<LcrPannerParams, LcrPannerError> {
        self.presets
            .get(name.trim())
            .copied()
            .ok_or_else(|| LcrPannerError::PresetNotFound {
                name: name.trim().to_string(),
            })
    }

    pub fn list_names(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn list_by_tag(&self, tag: &str) -> Vec<String> {
        let target = tag.trim();
        let mut result = Vec::new();
        for (name, tag_set) in &self.tags {
            if tag_set.contains(target) {
                result.push(name.clone());
            }
        }
        result
    }

    pub fn count(&self) -> usize {
        self.presets.len()
    }

    pub fn fingerprint(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        for (name, params) in &self.presets {
            fnv1a_feed_bytes(&mut h, name.as_bytes());
            fnv1a_feed_bytes(&mut h, &params.fingerprint().to_le_bytes());
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LcrAuditReport {
    pub checked_points: usize,
    pub max_power_error: f64,
    pub max_symmetry_error: f64,
    pub center_monotonic_ok: bool,
    pub all_finite: bool,
    pub fingerprint: u64,
}

pub fn run_spec_audit() -> Result<LcrAuditReport, LcrPannerError> {
    let pan_samples = [-1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0];
    let div_samples = [0.0, 0.25, 0.5, 0.75, 1.0];
    let pct_samples = [0.0, 25.0, 50.0, 75.0, 100.0];
    let mut checked = 0usize;
    let mut max_power_error = 0.0_f64;
    let mut max_symmetry_error = 0.0_f64;
    let mut all_finite = true;
    let mut h = FNV1A_OFFSET_BASIS;

    for pan in pan_samples {
        for div in div_samples {
            for pct in pct_samples {
                let p = LcrPannerParams {
                    pan,
                    divergence: div,
                    center_pct: pct,
                    input_trim_db: 0.0,
                    pan_law: LcrPanLaw::ConstantPower,
                    center_mode: CenterRoutingMode::HybridCenterPct,
                    divergence_law: DivergenceLaw::ConstantPower,
                    invert_center_polarity: false,
                };
                let g = compute_lcr_gains(p)?;
                if !g.is_finite() {
                    all_finite = false;
                }
                let pwr_err = (g.total_power() - 1.0).abs();
                if pwr_err > max_power_error {
                    max_power_error = pwr_err;
                }
                if pwr_err > EPSILON_POWER {
                    return Err(LcrPannerError::EnergyConservationViolation {
                        delta_milli: (pwr_err * 1_000_000.0).round() as u64,
                    });
                }
                let mut mirror = p;
                mirror.pan = -pan;
                let gm = compute_lcr_gains(mirror)?;
                let sym_err = (g.left - gm.right)
                    .abs()
                    .max((g.right - gm.left).abs())
                    .max((g.center - gm.center).abs());
                if sym_err > max_symmetry_error {
                    max_symmetry_error = sym_err;
                }
                fnv1a_feed_bytes(&mut h, &g.fingerprint().to_le_bytes());
                checked = checked.saturating_add(1);
            }
        }
    }

    let mut prev_center = -1.0_f64;
    let mut center_monotonic_ok = true;
    for pct in pct_samples {
        let p = LcrPannerParams {
            pan: 0.0,
            divergence: 0.0,
            center_pct: pct,
            input_trim_db: 0.0,
            pan_law: LcrPanLaw::ConstantPower,
            center_mode: CenterRoutingMode::HybridCenterPct,
            divergence_law: DivergenceLaw::ConstantPower,
            invert_center_polarity: false,
        };
        let g = compute_lcr_gains(p)?;
        if g.center < prev_center - 1.0e-12 {
            center_monotonic_ok = false;
        }
        prev_center = g.center;
    }

    Ok(LcrAuditReport {
        checked_points: checked,
        max_power_error,
        max_symmetry_error,
        center_monotonic_ok,
        all_finite,
        fingerprint: h,
    })
}

#[cfg(test)]
mod tests;
