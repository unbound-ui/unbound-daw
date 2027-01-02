#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const PI_F64: f64 = core::f64::consts::PI;
const TWO_PI_F64: f64 = core::f64::consts::TAU;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_F64: f64 = core::f64::consts::LN_10;
const INV_LN2_F64: f64 = core::f64::consts::LOG2_E;
const INV_LN10_F64: f64 = core::f64::consts::LOG10_E;

const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 192000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48000.0;
const MAX_HAAS_DELAY_MS: f64 = 40.0;
const MAX_DELAY_SAMPLES: usize = 8192;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MAX_ALLPASS_STAGES: usize = 6;
const COMB_PROBE_BINS: usize = 32;
const EPSILON_F64: f64 = 1.0e-12;
const DENORMAL_FLOOR_F32: f32 = 1.0e-20;
const DENORMAL_FLOOR_F64: f64 = 1.0e-24;
const FLOOR_DB_F64: f64 = -120.0;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    min_f64(max_f64(x, lo), hi)
}

#[inline]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_FLOOR_F32 {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        x
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let truncated = x as i64;
    let tf = truncated as f64;
    if tf > x { tf - 1.0 } else { tf }
}

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000u64;
    let mut guess = f64::from_bits(approx_bits);
    if !guess.is_finite() || guess <= 0.0 {
        guess = x;
    }
    let mut i = 0;
    while i < 6 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

pub fn sin_cos_f64(angle: f64) -> (f64, f64) {
    if !angle.is_finite() {
        return (0.0, 1.0);
    }
    let k = floor_f64((angle + HALF_PI_F64) / PI_F64);
    let mut r = angle - k * PI_F64;
    r = clamp_f64(r, -HALF_PI_F64, HALF_PI_F64);
    let r2 = r * r;
    let sin_poly = r
        * (1.0
            + r2 * (-1.666_666_666_666_663_2e-1
                + r2 * (8.333_333_333_322_489e-3
                    + r2 * (-1.984_126_982_985_795e-4
                        + r2 * (2.755_731_370_707_007e-6
                            + r2 * (-2.505_076_025_340_686e-8 + r2 * 1.589_690_995_211_55e-10))))));
    let cos_poly = 1.0
        + r2 * (-0.5
            + r2 * (4.166_666_666_666_66e-2
                + r2 * (-1.388_888_888_887_411e-3
                    + r2 * (2.480_158_728_947_673e-5
                        + r2 * (-2.755_731_435_139_066e-7
                            + r2 * (2.087_572_321_298_175e-9 - r2 * 1.135_964_755_778_819e-11))))));
    let ki = k as i64;
    if ki.rem_euclid(2) != 0 {
        (-sin_poly, -cos_poly)
    } else {
        (sin_poly, cos_poly)
    }
}

#[inline]
pub fn sin_f64(angle: f64) -> f64 {
    sin_cos_f64(angle).0
}

#[inline]
pub fn cos_f64(angle: f64) -> f64 {
    sin_cos_f64(angle).1
}

#[inline]
pub fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    if abs_f64(c) < EPSILON_F64 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x < 0.0 { 0.0 } else { 1.0e300 };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let n = floor_f64(clamped * INV_LN2_F64 + 0.5);
    let r = clamped - n * LN2_F64;
    let r2 = r * r;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.666_666_666_666_666_6e-1
                    + r * (4.166_666_666_666_666_4e-2
                        + r * (8.333_333_333_333_333e-3
                            + r * (1.388_888_888_888_889e-3
                                + r * (1.984_126_984_126_984e-4
                                    + r * 2.480_158_730_158_73e-5)))))));
    let ni = n as i64;
    let mut scale = 1.0;
    let mut exp_i = ni;
    let mut base = 2.0;
    if exp_i < 0 {
        exp_i = -exp_i;
        base = 0.5;
    }
    while exp_i > 0 {
        if (exp_i & 1) != 0 {
            scale *= base;
        }
        base *= base;
        exp_i >>= 1;
    }
    let out = p * scale;
    let _ = r2;
    if out.is_finite() { out } else { 0.0 }
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffffu64) | 0x3ff0_0000_0000_0000u64;
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp_raw - 1023;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        k += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let series = y
        * (1.0
            + y2 * (1.0 / 3.0
                + y2 * (1.0 / 5.0
                    + y2 * (1.0 / 7.0
                        + y2 * (1.0 / 9.0
                            + y2 * (1.0 / 11.0 + y2 * (1.0 / 13.0 + y2 * (1.0 / 15.0))))))));
    2.0 * series + (k as f64) * LN2_F64
}

#[inline]
pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN10_F64
}

#[inline]
pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN10_F64)
}

#[inline]
pub fn pow2_f64(x: f64) -> f64 {
    exp_f64(x * LN2_F64)
}

#[inline]
pub fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x >= 0.0 { 1.0 } else { -1.0 };
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

#[inline]
pub fn db_to_gain_f64(db: f64) -> f64 {
    if !db.is_finite() || db <= FLOOR_DB_F64 {
        0.0
    } else {
        pow10_f64(db * 0.05)
    }
}

#[inline]
pub fn gain_to_db_f64(gain: f64) -> f64 {
    let safe = abs_f64(gain);
    if !safe.is_finite() || safe <= 1.0e-6 {
        FLOOR_DB_F64
    } else {
        20.0 * log10_f64(safe)
    }
}

#[inline]
pub fn db_to_gain_f32(db: f32) -> f32 {
    db_to_gain_f64(db as f64) as f32
}

#[inline]
pub fn gain_to_db_f32(gain: f32) -> f32 {
    gain_to_db_f64(gain as f64) as f32
}

#[inline]
fn lagrange4_interp(y0: f32, y1: f32, y2: f32, y3: f32, frac: f32) -> f32 {
    let t = clamp_f32(frac, 0.0, 1.0);
    let c0 = y1;
    let c1 = (-y0 / 3.0) - 0.5 * y1 + y2 - y3 / 6.0;
    let c2 = 0.5 * (y0 + y2) - y1;
    let c3 = (-y0 / 6.0) + 0.5 * (y1 - y2) + y3 / 6.0;
    ((c3 * t + c2) * t + c1) * t + c0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HaasErrorKind {
    InvalidSampleRate,
    InvalidDelayMs,
    InvalidCrossoverHz,
    InvalidWidth,
    InvalidStereoBalance,
    InvalidDampingHz,
    InvalidMonoProtection,
    InvalidTiltDb,
    InvalidMix,
    InvalidOutputGainDb,
    InvalidAllpassDepth,
    InvalidAllpassStages,
    InvalidCorrelationThreshold,
    BufferLengthMismatch,
    NonFiniteInput,
    InvalidPresetIndex,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HaasError {
    kind: HaasErrorKind,
    value: f64,
}

impl HaasError {
    #[inline]
    pub fn new(kind: HaasErrorKind, value: f64) -> Self {
        Self { kind, value }
    }

    #[inline]
    pub fn kind(self) -> HaasErrorKind {
        self.kind
    }

    #[inline]
    pub fn value(self) -> f64 {
        self.value
    }

    pub fn message(self) -> &'static str {
        match self.kind {
            HaasErrorKind::InvalidSampleRate => "采样率超出允许范围（8000 至 192000 Hz）",
            HaasErrorKind::InvalidDelayMs => "哈斯延迟时间超出允许范围（0 至 40 ms）",
            HaasErrorKind::InvalidCrossoverHz => "低频锚定分频点超出允许范围",
            HaasErrorKind::InvalidWidth => "立体声宽度系数超出允许范围（0 至 2.0）",
            HaasErrorKind::InvalidStereoBalance => "声像微调平衡超出允许范围（-1.0 至 1.0）",
            HaasErrorKind::InvalidDampingHz => "高频空气阻尼截止频率超出允许范围",
            HaasErrorKind::InvalidMonoProtection => "单声道防抵消保护强度超出允许范围（0 至 1.0）",
            HaasErrorKind::InvalidTiltDb => "哈斯音色倾斜补偿超出允许范围（-6 至 6 dB）",
            HaasErrorKind::InvalidMix => "干湿比混合度超出允许范围（0 至 1.0）",
            HaasErrorKind::InvalidOutputGainDb => "输出增益超出允许范围（-24 至 24 dB）",
            HaasErrorKind::InvalidAllpassDepth => "全通去相关深度超出允许范围（0 至 1.0）",
            HaasErrorKind::InvalidAllpassStages => "全通去相关级数超出允许范围（0 至 6）",
            HaasErrorKind::InvalidCorrelationThreshold => {
                "单声道相关性触发阈值超出允许范围（-0.95 至 0.85）"
            }
            HaasErrorKind::BufferLengthMismatch => "左右声道或输入输出缓冲区长度不一致",
            HaasErrorKind::NonFiniteInput => "检测到非有限音频采样输入（NaN 或无穷大）",
            HaasErrorKind::InvalidPresetIndex => "预设索引无效，必须位于 0 至 4 之间",
        }
    }
}

impl fmt::Display for HaasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}（当前值：{:.4}）", self.message(), self.value)
    }
}

pub type HaasResult<T> = Result<T, HaasError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HaasMode {
    LeftLeads,
    RightLeads,
    DualOffset,
    MidSideDecorrelate,
}

impl HaasMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            HaasMode::LeftLeads => "左声道优先",
            HaasMode::RightLeads => "右声道优先",
            HaasMode::DualOffset => "双侧微偏移",
            HaasMode::MidSideDecorrelate => "中侧去相关",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonoGuardMode {
    Off,
    DynamicSideCut,
    AllpassDecorrelate,
    CombNotchBalance,
    HybridSafe,
}

impl MonoGuardMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            MonoGuardMode::Off => "关闭保护",
            MonoGuardMode::DynamicSideCut => "动态侧声道收敛",
            MonoGuardMode::AllpassDecorrelate => "全通相位去相关",
            MonoGuardMode::CombNotchBalance => "梳状陷波平衡",
            MonoGuardMode::HybridSafe => "混合单声道安全",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BassAnchorMode {
    Bypass,
    Lr12,
    Lr24,
}

impl BassAnchorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            BassAnchorMode::Bypass => "直通",
            BassAnchorMode::Lr12 => "二阶低频分频锚定（LR12）",
            BassAnchorMode::Lr24 => "四阶低频分频锚定（LR24）",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelPolarity {
    Normal,
    InvertDelayed,
    InvertSide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidenerPreset {
    VocalAir,
    AcousticGuitar,
    SynthPad,
    SnareRoom,
    MasterSafeWide,
}

impl WidenerPreset {
    pub fn from_index(index: usize) -> HaasResult<Self> {
        match index {
            0 => Ok(WidenerPreset::VocalAir),
            1 => Ok(WidenerPreset::AcousticGuitar),
            2 => Ok(WidenerPreset::SynthPad),
            3 => Ok(WidenerPreset::SnareRoom),
            4 => Ok(WidenerPreset::MasterSafeWide),
            _ => Err(HaasError::new(
                HaasErrorKind::InvalidPresetIndex,
                index as f64,
            )),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            WidenerPreset::VocalAir => "人声空气感展宽",
            WidenerPreset::AcousticGuitar => "木吉他自然立体声",
            WidenerPreset::SynthPad => "合成器铺底宽广",
            WidenerPreset::SnareRoom => "军鼓空间优先偏移",
            WidenerPreset::MasterSafeWide => "母带单声道安全宽声场",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HaasConfig {
    pub sample_rate: f64,
    pub mode: HaasMode,
    pub mono_guard: MonoGuardMode,
    pub bass_anchor: BassAnchorMode,
    pub polarity: ChannelPolarity,
    pub delay_ms: f64,
    pub secondary_delay_ms: f64,
    pub bass_crossover_hz: f64,
    pub damping_hz: f64,
    pub width: f64,
    pub balance_trim: f64,
    pub mono_protection: f64,
    pub correlation_threshold: f64,
    pub allpass_depth: f64,
    pub allpass_stages: usize,
    pub tilt_db: f64,
    pub mix: f64,
    pub output_gain_db: f64,
    pub auto_gain_comp: bool,
    pub bypass: bool,
}

impl Default for HaasConfig {
    fn default() -> Self {
        Self {
            sample_rate: DEFAULT_SAMPLE_RATE_HZ,
            mode: HaasMode::LeftLeads,
            mono_guard: MonoGuardMode::HybridSafe,
            bass_anchor: BassAnchorMode::Lr24,
            polarity: ChannelPolarity::Normal,
            delay_ms: 12.0,
            secondary_delay_ms: 3.5,
            bass_crossover_hz: 160.0,
            damping_hz: 9500.0,
            width: 1.25,
            balance_trim: 0.0,
            mono_protection: 0.72,
            correlation_threshold: 0.15,
            allpass_depth: 0.55,
            allpass_stages: 4,
            tilt_db: 0.0,
            mix: 1.0,
            output_gain_db: 0.0,
            auto_gain_comp: true,
            bypass: false,
        }
    }
}

impl HaasConfig {
    pub fn from_preset(preset: WidenerPreset, sample_rate: f64) -> HaasResult<Self> {
        let mut cfg = match preset {
            WidenerPreset::VocalAir => Self {
                sample_rate,
                mode: HaasMode::LeftLeads,
                mono_guard: MonoGuardMode::HybridSafe,
                bass_anchor: BassAnchorMode::Lr24,
                polarity: ChannelPolarity::Normal,
                delay_ms: 8.5,
                secondary_delay_ms: 2.0,
                bass_crossover_hz: 220.0,
                damping_hz: 11000.0,
                width: 1.18,
                balance_trim: 0.08,
                mono_protection: 0.85,
                correlation_threshold: 0.25,
                allpass_depth: 0.45,
                allpass_stages: 4,
                tilt_db: 0.6,
                mix: 0.65,
                output_gain_db: 0.0,
                auto_gain_comp: true,
                bypass: false,
            },
            WidenerPreset::AcousticGuitar => Self {
                sample_rate,
                mode: HaasMode::DualOffset,
                mono_guard: MonoGuardMode::CombNotchBalance,
                bass_anchor: BassAnchorMode::Lr12,
                polarity: ChannelPolarity::Normal,
                delay_ms: 14.0,
                secondary_delay_ms: 5.0,
                bass_crossover_hz: 180.0,
                damping_hz: 8500.0,
                width: 1.35,
                balance_trim: 0.0,
                mono_protection: 0.68,
                correlation_threshold: 0.12,
                allpass_depth: 0.5,
                allpass_stages: 3,
                tilt_db: 0.3,
                mix: 0.85,
                output_gain_db: 0.0,
                auto_gain_comp: true,
                bypass: false,
            },
            WidenerPreset::SynthPad => Self {
                sample_rate,
                mode: HaasMode::MidSideDecorrelate,
                mono_guard: MonoGuardMode::AllpassDecorrelate,
                bass_anchor: BassAnchorMode::Lr24,
                polarity: ChannelPolarity::Normal,
                delay_ms: 22.0,
                secondary_delay_ms: 9.0,
                bass_crossover_hz: 150.0,
                damping_hz: 7200.0,
                width: 1.65,
                balance_trim: 0.0,
                mono_protection: 0.6,
                correlation_threshold: 0.05,
                allpass_depth: 0.8,
                allpass_stages: 6,
                tilt_db: -0.4,
                mix: 1.0,
                output_gain_db: 0.0,
                auto_gain_comp: true,
                bypass: false,
            },
            WidenerPreset::SnareRoom => Self {
                sample_rate,
                mode: HaasMode::RightLeads,
                mono_guard: MonoGuardMode::DynamicSideCut,
                bass_anchor: BassAnchorMode::Lr12,
                polarity: ChannelPolarity::Normal,
                delay_ms: 17.5,
                secondary_delay_ms: 4.5,
                bass_crossover_hz: 240.0,
                damping_hz: 6800.0,
                width: 1.4,
                balance_trim: -0.1,
                mono_protection: 0.78,
                correlation_threshold: 0.2,
                allpass_depth: 0.35,
                allpass_stages: 2,
                tilt_db: 0.0,
                mix: 0.55,
                output_gain_db: 0.0,
                auto_gain_comp: true,
                bypass: false,
            },
            WidenerPreset::MasterSafeWide => Self {
                sample_rate,
                mode: HaasMode::MidSideDecorrelate,
                mono_guard: MonoGuardMode::HybridSafe,
                bass_anchor: BassAnchorMode::Lr24,
                polarity: ChannelPolarity::Normal,
                delay_ms: 6.5,
                secondary_delay_ms: 1.8,
                bass_crossover_hz: 140.0,
                damping_hz: 12500.0,
                width: 1.15,
                balance_trim: 0.0,
                mono_protection: 0.92,
                correlation_threshold: 0.35,
                allpass_depth: 0.4,
                allpass_stages: 4,
                tilt_db: 0.2,
                mix: 0.5,
                output_gain_db: 0.0,
                auto_gain_comp: true,
                bypass: false,
            },
        };
        cfg.sample_rate = sample_rate;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> HaasResult<()> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE_HZ
            || self.sample_rate > MAX_SAMPLE_RATE_HZ
        {
            return Err(HaasError::new(
                HaasErrorKind::InvalidSampleRate,
                self.sample_rate,
            ));
        }
        if !self.delay_ms.is_finite() || self.delay_ms < 0.0 || self.delay_ms > MAX_HAAS_DELAY_MS {
            return Err(HaasError::new(HaasErrorKind::InvalidDelayMs, self.delay_ms));
        }
        if !self.secondary_delay_ms.is_finite()
            || self.secondary_delay_ms < 0.0
            || self.secondary_delay_ms > MAX_HAAS_DELAY_MS
        {
            return Err(HaasError::new(
                HaasErrorKind::InvalidDelayMs,
                self.secondary_delay_ms,
            ));
        }
        let max_xo = min_f64(2000.0, self.sample_rate * 0.4);
        if !self.bass_crossover_hz.is_finite()
            || self.bass_crossover_hz < 20.0
            || self.bass_crossover_hz > max_xo
        {
            return Err(HaasError::new(
                HaasErrorKind::InvalidCrossoverHz,
                self.bass_crossover_hz,
            ));
        }
        let max_damp = min_f64(22000.0, self.sample_rate * 0.47);
        if !self.damping_hz.is_finite() || self.damping_hz < 500.0 || self.damping_hz > max_damp {
            return Err(HaasError::new(
                HaasErrorKind::InvalidDampingHz,
                self.damping_hz,
            ));
        }
        if !self.width.is_finite() || self.width < 0.0 || self.width > 2.0 {
            return Err(HaasError::new(HaasErrorKind::InvalidWidth, self.width));
        }
        if !self.balance_trim.is_finite() || self.balance_trim < -1.0 || self.balance_trim > 1.0 {
            return Err(HaasError::new(
                HaasErrorKind::InvalidStereoBalance,
                self.balance_trim,
            ));
        }
        if !self.mono_protection.is_finite()
            || self.mono_protection < 0.0
            || self.mono_protection > 1.0
        {
            return Err(HaasError::new(
                HaasErrorKind::InvalidMonoProtection,
                self.mono_protection,
            ));
        }
        if !self.correlation_threshold.is_finite()
            || self.correlation_threshold < -0.95
            || self.correlation_threshold > 0.85
        {
            return Err(HaasError::new(
                HaasErrorKind::InvalidCorrelationThreshold,
                self.correlation_threshold,
            ));
        }
        if !self.allpass_depth.is_finite() || self.allpass_depth < 0.0 || self.allpass_depth > 1.0 {
            return Err(HaasError::new(
                HaasErrorKind::InvalidAllpassDepth,
                self.allpass_depth,
            ));
        }
        if self.allpass_stages > MAX_ALLPASS_STAGES {
            return Err(HaasError::new(
                HaasErrorKind::InvalidAllpassStages,
                self.allpass_stages as f64,
            ));
        }
        if !self.tilt_db.is_finite() || self.tilt_db < -6.0 || self.tilt_db > 6.0 {
            return Err(HaasError::new(HaasErrorKind::InvalidTiltDb, self.tilt_db));
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(HaasError::new(HaasErrorKind::InvalidMix, self.mix));
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < -24.0
            || self.output_gain_db > 24.0
        {
            return Err(HaasError::new(
                HaasErrorKind::InvalidOutputGainDb,
                self.output_gain_db,
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, sample_rate: f64, smooth_ms: f64) -> Self {
        let coeff = if smooth_ms <= 0.0 {
            1.0
        } else {
            1.0 - exp_f64(-1000.0 / max_f64(smooth_ms * sample_rate, 1.0))
        };
        Self {
            current: initial,
            target: initial,
            coeff: clamp_f64(coeff, 0.0, 1.0),
        }
    }

    fn set_time(&mut self, sample_rate: f64, smooth_ms: f64) {
        self.coeff = if smooth_ms <= 0.0 {
            1.0
        } else {
            clamp_f64(
                1.0 - exp_f64(-1000.0 / max_f64(smooth_ms * sample_rate, 1.0)),
                0.0,
                1.0,
            )
        };
    }

    #[inline]
    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    #[inline]
    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        let diff = self.target - self.current;
        if abs_f64(diff) < 1.0e-9 {
            self.current = self.target;
        } else {
            self.current += diff * self.coeff;
        }
        self.current
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_lowpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let safe_f = clamp_f64(freq_hz, 10.0, sample_rate * 0.48);
        let safe_q = clamp_f64(q, 0.1, 20.0);
        let w0 = TWO_PI_F64 * safe_f / sample_rate;
        let (s, c) = sin_cos_f64(w0);
        let alpha = s / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 - c) * 0.5) / a0;
        self.b1 = (1.0 - c) / a0;
        self.b2 = ((1.0 - c) * 0.5) / a0;
        self.a1 = (-2.0 * c) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_highpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let safe_f = clamp_f64(freq_hz, 10.0, sample_rate * 0.48);
        let safe_q = clamp_f64(q, 0.1, 20.0);
        let w0 = TWO_PI_F64 * safe_f / sample_rate;
        let (s, c) = sin_cos_f64(w0);
        let alpha = s / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 + c) * 0.5) / a0;
        self.b1 = -(1.0 + c) / a0;
        self.b2 = ((1.0 + c) * 0.5) / a0;
        self.a1 = (-2.0 * c) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_high_shelf(&mut self, sample_rate: f64, freq_hz: f64, gain_db: f64, slope: f64) {
        let safe_f = clamp_f64(freq_hz, 20.0, sample_rate * 0.48);
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TWO_PI_F64 * safe_f / sample_rate;
        let (s, c) = sin_cos_f64(w0);
        let sq = max_f64(
            (a + 1.0 / a) * (1.0 / clamp_f64(slope, 0.2, 2.0) - 1.0) + 2.0,
            0.0,
        );
        let alpha = s * 0.5 * sqrt_f64(sq);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * c + two_sqrt_a_alpha;
        self.b0 = (a * ((a + 1.0) + (a - 1.0) * c + two_sqrt_a_alpha)) / a0;
        self.b1 = (-2.0 * a * ((a - 1.0) + (a + 1.0) * c)) / a0;
        self.b2 = (a * ((a + 1.0) + (a - 1.0) * c - two_sqrt_a_alpha)) / a0;
        self.a1 = (2.0 * ((a - 1.0) - (a + 1.0) * c)) / a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * c - two_sqrt_a_alpha) / a0;
    }

    fn set_low_shelf(&mut self, sample_rate: f64, freq_hz: f64, gain_db: f64, slope: f64) {
        let safe_f = clamp_f64(freq_hz, 20.0, sample_rate * 0.48);
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TWO_PI_F64 * safe_f / sample_rate;
        let (s, c) = sin_cos_f64(w0);
        let sq = max_f64(
            (a + 1.0 / a) * (1.0 / clamp_f64(slope, 0.2, 2.0) - 1.0) + 2.0,
            0.0,
        );
        let alpha = s * 0.5 * sqrt_f64(sq);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * c + two_sqrt_a_alpha;
        self.b0 = (a * ((a + 1.0) - (a - 1.0) * c + two_sqrt_a_alpha)) / a0;
        self.b1 = (2.0 * a * ((a - 1.0) - (a + 1.0) * c)) / a0;
        self.b2 = (a * ((a + 1.0) - (a - 1.0) * c - two_sqrt_a_alpha)) / a0;
        self.a1 = (-2.0 * ((a - 1.0) + (a + 1.0) * c)) / a0;
        self.a2 = ((a + 1.0) + (a - 1.0) * c - two_sqrt_a_alpha) / a0;
    }

    fn set_allpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let safe_f = clamp_f64(freq_hz, 20.0, sample_rate * 0.48);
        let safe_q = clamp_f64(q, 0.15, 12.0);
        let w0 = TWO_PI_F64 * safe_f / sample_rate;
        let (s, c) = sin_cos_f64(w0);
        let alpha = s / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        self.b0 = (1.0 - alpha) / a0;
        self.b1 = (-2.0 * c) / a0;
        self.b2 = 1.0;
        self.a1 = (-2.0 * c) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        self.z1 = sanitize_f64(self.z1);
        self.z2 = sanitize_f64(self.z2);
        sanitize_f64(y)
    }

    fn eval_complex(&self, sample_rate: f64, freq_hz: f64) -> (f64, f64) {
        let w = TWO_PI_F64 * clamp_f64(freq_hz, 1.0, sample_rate * 0.49) / sample_rate;
        let (s1, c1) = sin_cos_f64(w);
        let (s2, c2) = sin_cos_f64(2.0 * w);
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        let denom = max_f64(dr * dr + di * di, EPSILON_F64);
        ((nr * dr + ni * di) / denom, (ni * dr - nr * di) / denom)
    }
}

#[derive(Clone, Copy, Debug)]
struct CrossoverPair {
    lp1: BiquadFilter,
    lp2: BiquadFilter,
    hp1: BiquadFilter,
    hp2: BiquadFilter,
    mode: BassAnchorMode,
}

impl CrossoverPair {
    fn new(sample_rate: f64, freq_hz: f64, mode: BassAnchorMode) -> Self {
        let mut pair = Self {
            lp1: BiquadFilter::identity(),
            lp2: BiquadFilter::identity(),
            hp1: BiquadFilter::identity(),
            hp2: BiquadFilter::identity(),
            mode,
        };
        pair.configure(sample_rate, freq_hz, mode);
        pair
    }

    fn configure(&mut self, sample_rate: f64, freq_hz: f64, mode: BassAnchorMode) {
        self.mode = mode;
        let q = match mode {
            BassAnchorMode::Bypass => 0.707_106_781_186_547_6,
            BassAnchorMode::Lr12 => 0.5,
            BassAnchorMode::Lr24 => 0.707_106_781_186_547_6,
        };
        self.lp1.set_lowpass(sample_rate, freq_hz, q);
        self.lp2.set_lowpass(sample_rate, freq_hz, q);
        self.hp1.set_highpass(sample_rate, freq_hz, q);
        self.hp2.set_highpass(sample_rate, freq_hz, q);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    #[inline]
    fn split(&mut self, x: f64) -> (f64, f64) {
        match self.mode {
            BassAnchorMode::Bypass => (0.0, x),
            BassAnchorMode::Lr12 => {
                let low = self.lp1.process(x);
                let high = self.hp1.process(x);
                (low, high)
            }
            BassAnchorMode::Lr24 => {
                let low = self.lp2.process(self.lp1.process(x));
                let high = self.hp2.process(self.hp1.process(x));
                (low, high)
            }
        }
    }
}

#[derive(Clone, Debug)]
struct FractionalDelayLine {
    buf: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
    damp_state: f64,
    damp_coeff: f64,
}

impl FractionalDelayLine {
    fn new(sample_rate: f64, damping_hz: f64) -> Self {
        let mut line = Self {
            buf: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
            damp_state: 0.0,
            damp_coeff: 0.5,
        };
        line.set_damping(sample_rate, damping_hz);
        line
    }

    fn set_damping(&mut self, sample_rate: f64, damping_hz: f64) {
        let safe_f = clamp_f64(damping_hz, 500.0, sample_rate * 0.48);
        let w = TWO_PI_F64 * safe_f / sample_rate;
        self.damp_coeff = clamp_f64(1.0 - exp_f64(-w), 0.02, 1.0);
    }

    fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_DELAY_SAMPLES {
            self.buf[i] = 0.0;
            i += 1;
        }
        self.write_idx = 0;
        self.damp_state = 0.0;
    }

    #[inline]
    fn write(&mut self, sample: f32) {
        let clean = sanitize_f32(sample);
        self.buf[self.write_idx] = clean;
        self.write_idx = (self.write_idx + 1) & DELAY_MASK;
    }

    #[inline]
    fn read_delayed(&mut self, delay_samples: f64) -> f32 {
        let safe_delay = clamp_f64(delay_samples, 0.0, (MAX_DELAY_SAMPLES - 4) as f64);
        let int_part = floor_f64(safe_delay) as usize;
        let frac = (safe_delay - int_part as f64) as f32;
        let base = self.write_idx.wrapping_sub(1).wrapping_sub(int_part) & DELAY_MASK;
        let y0 = self.buf[base.wrapping_add(1) & DELAY_MASK];
        let y1 = self.buf[base];
        let y2 = self.buf[base.wrapping_sub(1) & DELAY_MASK];
        let y3 = self.buf[base.wrapping_sub(2) & DELAY_MASK];
        let raw = if int_part == 0 && frac < 1.0e-5 {
            self.buf[self.write_idx.wrapping_sub(1) & DELAY_MASK]
        } else {
            lagrange4_interp(y0, y1, y2, y3, frac)
        };
        self.damp_state += (raw as f64 - self.damp_state) * self.damp_coeff;
        self.damp_state = sanitize_f64(self.damp_state);
        self.damp_state as f32
    }
}

#[derive(Clone, Copy, Debug)]
struct AllpassDecorrelator {
    stages_l: [BiquadFilter; MAX_ALLPASS_STAGES],
    stages_r: [BiquadFilter; MAX_ALLPASS_STAGES],
    active_stages: usize,
    depth: f64,
}

impl AllpassDecorrelator {
    fn new(sample_rate: f64, stages: usize, depth: f64) -> Self {
        let mut net = Self {
            stages_l: [BiquadFilter::identity(); MAX_ALLPASS_STAGES],
            stages_r: [BiquadFilter::identity(); MAX_ALLPASS_STAGES],
            active_stages: stages.min(MAX_ALLPASS_STAGES),
            depth: clamp_f64(depth, 0.0, 1.0),
        };
        net.configure(sample_rate, stages, depth);
        net
    }

    fn configure(&mut self, sample_rate: f64, stages: usize, depth: f64) {
        let freqs_l = [290.0, 620.0, 1280.0, 2650.0, 5200.0, 9600.0];
        let freqs_r = [370.0, 810.0, 1710.0, 3420.0, 6800.0, 11800.0];
        let qs = [0.72, 0.85, 0.95, 1.05, 0.92, 0.8];
        self.active_stages = stages.min(MAX_ALLPASS_STAGES);
        self.depth = clamp_f64(depth, 0.0, 1.0);
        let mut i = 0;
        while i < MAX_ALLPASS_STAGES {
            self.stages_l[i].set_allpass(sample_rate, freqs_l[i], qs[i]);
            self.stages_r[i].set_allpass(sample_rate, freqs_r[i], qs[i] * 1.08);
            i += 1;
        }
    }

    fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_ALLPASS_STAGES {
            self.stages_l[i].reset();
            self.stages_r[i].reset();
            i += 1;
        }
    }

    #[inline]
    fn process_stereo(&mut self, left: f64, right: f64, scale: f64) -> (f64, f64) {
        let wet = clamp_f64(self.depth * scale, 0.0, 1.0);
        if self.active_stages == 0 || wet <= 1.0e-5 {
            return (left, right);
        }
        let mut yl = left;
        let mut yr = right;
        let mut i = 0;
        while i < self.active_stages {
            yl = self.stages_l[i].process(yl);
            yr = self.stages_r[i].process(yr);
            i += 1;
        }
        (left + (yl - left) * wet, right + (yr - right) * wet)
    }

    fn eval_phase_diff_complex(&self, sample_rate: f64, freq_hz: f64, scale: f64) -> (f64, f64) {
        let wet = clamp_f64(self.depth * scale, 0.0, 1.0);
        if self.active_stages == 0 || wet <= 1.0e-5 {
            return (1.0, 0.0);
        }
        let mut lr = 1.0;
        let mut li = 0.0;
        let mut rr = 1.0;
        let mut ri = 0.0;
        let mut i = 0;
        while i < self.active_stages {
            let (slr, sli) = self.stages_l[i].eval_complex(sample_rate, freq_hz);
            let nlr = lr * slr - li * sli;
            let nli = lr * sli + li * slr;
            lr = nlr;
            li = nli;
            let (srr, sri) = self.stages_r[i].eval_complex(sample_rate, freq_hz);
            let nrr = rr * srr - ri * sri;
            let nri = rr * sri + ri * srr;
            rr = nrr;
            ri = nri;
            i += 1;
        }
        let lbr = (1.0 - wet) + wet * lr;
        let lbi = wet * li;
        let rbr = (1.0 - wet) + wet * rr;
        let rbi = wet * ri;
        let denom = max_f64(lbr * lbr + lbi * lbi, EPSILON_F64);
        (
            (rbr * lbr + rbi * lbi) / denom,
            (rbi * lbr - rbr * lbi) / denom,
        )
    }
}

#[derive(Clone, Copy, Debug)]
struct TiltEqualizer {
    low_l: BiquadFilter,
    high_l: BiquadFilter,
    low_r: BiquadFilter,
    high_r: BiquadFilter,
    gain_db: f64,
}

impl TiltEqualizer {
    fn new(sample_rate: f64, tilt_db: f64) -> Self {
        let mut eq = Self {
            low_l: BiquadFilter::identity(),
            high_l: BiquadFilter::identity(),
            low_r: BiquadFilter::identity(),
            high_r: BiquadFilter::identity(),
            gain_db: 0.0,
        };
        eq.configure(sample_rate, tilt_db);
        eq
    }

    fn configure(&mut self, sample_rate: f64, tilt_db: f64) {
        self.gain_db = clamp_f64(tilt_db, -6.0, 6.0);
        self.low_l
            .set_low_shelf(sample_rate, 650.0, -self.gain_db * 0.5, 0.7);
        self.high_l
            .set_high_shelf(sample_rate, 1600.0, self.gain_db * 0.5, 0.7);
        self.low_r
            .set_low_shelf(sample_rate, 650.0, -self.gain_db * 0.5, 0.7);
        self.high_r
            .set_high_shelf(sample_rate, 1600.0, self.gain_db * 0.5, 0.7);
    }

    fn reset(&mut self) {
        self.low_l.reset();
        self.high_l.reset();
        self.low_r.reset();
        self.high_r.reset();
    }

    #[inline]
    fn process_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        if abs_f64(self.gain_db) < 1.0e-4 {
            return (left, right);
        }
        let ol = self.high_l.process(self.low_l.process(left));
        let or = self.high_r.process(self.low_r.process(right));
        (ol, or)
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    prev_x: f64,
    prev_y: f64,
    pole: f64,
}

impl DcBlocker {
    fn new(sample_rate: f64) -> Self {
        Self {
            prev_x: 0.0,
            prev_y: 0.0,
            pole: clamp_f64(1.0 - (TWO_PI_F64 * 12.0 / sample_rate), 0.99, 0.9999),
        }
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.prev_x + self.pole * self.prev_y;
        self.prev_x = x;
        self.prev_y = sanitize_f64(y);
        self.prev_y
    }
}

#[derive(Clone, Copy, Debug)]
struct DynamicMonoGuard {
    sum_lr: f64,
    sum_l2: f64,
    sum_r2: f64,
    env_coeff: f64,
    att_coeff: f64,
    rel_coeff: f64,
    guard_gain: f64,
    correlation: f64,
}

impl DynamicMonoGuard {
    fn new(sample_rate: f64) -> Self {
        let mut g = Self {
            sum_lr: 0.0,
            sum_l2: 1.0e-9,
            sum_r2: 1.0e-9,
            env_coeff: 0.0,
            att_coeff: 0.0,
            rel_coeff: 0.0,
            guard_gain: 1.0,
            correlation: 1.0,
        };
        g.set_sample_rate(sample_rate);
        g
    }

    fn set_sample_rate(&mut self, sample_rate: f64) {
        self.env_coeff = clamp_f64(1.0 - exp_f64(-1000.0 / (45.0 * sample_rate)), 1.0e-5, 0.2);
        self.att_coeff = clamp_f64(1.0 - exp_f64(-1000.0 / (8.0 * sample_rate)), 1.0e-5, 0.5);
        self.rel_coeff = clamp_f64(1.0 - exp_f64(-1000.0 / (140.0 * sample_rate)), 1.0e-5, 0.2);
    }

    fn reset(&mut self) {
        self.sum_lr = 0.0;
        self.sum_l2 = 1.0e-9;
        self.sum_r2 = 1.0e-9;
        self.guard_gain = 1.0;
        self.correlation = 1.0;
    }

    #[inline]
    fn update(
        &mut self,
        left: f64,
        right: f64,
        protection: f64,
        threshold: f64,
        active: bool,
    ) -> (f64, f64) {
        self.sum_lr += (left * right - self.sum_lr) * self.env_coeff;
        self.sum_l2 += (left * left - self.sum_l2) * self.env_coeff;
        self.sum_r2 += (right * right - self.sum_r2) * self.env_coeff;
        let denom = sqrt_f64(max_f64(self.sum_l2 * self.sum_r2, 1.0e-18));
        self.correlation = if denom <= 1.0e-9 {
            1.0
        } else {
            clamp_f64(self.sum_lr / denom, -1.0, 1.0)
        };
        let target_gain = if !active || protection <= 1.0e-5 {
            1.0
        } else if self.correlation < threshold {
            let deficit = clamp_f64(
                (threshold - self.correlation) / max_f64(threshold + 1.0, 0.25),
                0.0,
                1.0,
            );
            let max_cut = clamp_f64(protection * 0.85, 0.0, 0.92);
            1.0 - deficit * max_cut
        } else {
            1.0
        };
        let coeff = if target_gain < self.guard_gain {
            self.att_coeff
        } else {
            self.rel_coeff
        };
        self.guard_gain += (target_gain - self.guard_gain) * coeff;
        self.guard_gain = clamp_f64(self.guard_gain, 0.08, 1.0);
        (self.guard_gain, self.correlation)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CombSpectrumReport {
    pub probe_freqs_hz: [f64; COMB_PROBE_BINS],
    pub mono_gain_db: [f64; COMB_PROBE_BINS],
    pub worst_notch_db: f64,
    pub worst_notch_hz: f64,
    pub max_peak_db: f64,
    pub ripple_db: f64,
    pub mean_mono_gain_db: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TelemetrySnapshot {
    pub input_rms_db: f64,
    pub output_rms_db: f64,
    pub mono_sum_rms_db: f64,
    pub mono_loss_db: f64,
    pub correlation: f64,
    pub side_to_mid_db: f64,
    pub effective_delay_ms: f64,
    pub effective_width: f64,
    pub guard_attenuation_db: f64,
    pub comb_notch_depth_db: f64,
    pub peak_l_db: f64,
    pub peak_r_db: f64,
    pub clipped_samples: u64,
    pub processed_frames: u64,
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self {
            input_rms_db: FLOOR_DB_F64,
            output_rms_db: FLOOR_DB_F64,
            mono_sum_rms_db: FLOOR_DB_F64,
            mono_loss_db: 0.0,
            correlation: 1.0,
            side_to_mid_db: FLOOR_DB_F64,
            effective_delay_ms: 0.0,
            effective_width: 1.0,
            guard_attenuation_db: 0.0,
            comb_notch_depth_db: 0.0,
            peak_l_db: FLOOR_DB_F64,
            peak_r_db: FLOOR_DB_F64,
            clipped_samples: 0,
            processed_frames: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct HaasPrecedenceWidener {
    config: HaasConfig,
    delay_l: FractionalDelayLine,
    delay_r: FractionalDelayLine,
    xo_l: CrossoverPair,
    xo_r: CrossoverPair,
    decorrelator: AllpassDecorrelator,
    tilt_eq: TiltEqualizer,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    mono_guard: DynamicMonoGuard,
    delay_l_smooth: ParamSmoother,
    delay_r_smooth: ParamSmoother,
    width_smooth: ParamSmoother,
    mix_smooth: ParamSmoother,
    gain_smooth: ParamSmoother,
    in_energy: f64,
    out_energy: f64,
    mono_energy: f64,
    mid_energy: f64,
    side_energy: f64,
    meter_coeff: f64,
    peak_l: f64,
    peak_r: f64,
    clipped_samples: u64,
    processed_frames: u64,
    last_guard_gain: f64,
    last_correlation: f64,
    last_delay_ms: f64,
    last_width: f64,
    last_comb_notch_db: f64,
}

impl HaasPrecedenceWidener {
    pub fn new(sample_rate: f64) -> HaasResult<Self> {
        let cfg = HaasConfig {
            sample_rate,
            ..HaasConfig::default()
        };
        Self::with_config(cfg)
    }

    pub fn with_config(config: HaasConfig) -> HaasResult<Self> {
        config.validate()?;
        let sr = config.sample_rate;
        let (dl_ms, dr_ms) = compute_channel_delays_ms(&config);
        let max_ms = ((MAX_DELAY_SAMPLES - 4) as f64) * 1000.0 / sr;
        let dl_smp = clamp_f64(dl_ms * sr * 0.001, 0.0, max_ms * sr * 0.001);
        let dr_smp = clamp_f64(dr_ms * sr * 0.001, 0.0, max_ms * sr * 0.001);
        let out_gain = db_to_gain_f64(config.output_gain_db);
        let mut engine = Self {
            config,
            delay_l: FractionalDelayLine::new(sr, config.damping_hz),
            delay_r: FractionalDelayLine::new(sr, config.damping_hz),
            xo_l: CrossoverPair::new(sr, config.bass_crossover_hz, config.bass_anchor),
            xo_r: CrossoverPair::new(sr, config.bass_crossover_hz, config.bass_anchor),
            decorrelator: AllpassDecorrelator::new(sr, config.allpass_stages, config.allpass_depth),
            tilt_eq: TiltEqualizer::new(sr, config.tilt_db),
            dc_l: DcBlocker::new(sr),
            dc_r: DcBlocker::new(sr),
            mono_guard: DynamicMonoGuard::new(sr),
            delay_l_smooth: ParamSmoother::new(dl_smp, sr, 24.0),
            delay_r_smooth: ParamSmoother::new(dr_smp, sr, 24.0),
            width_smooth: ParamSmoother::new(config.width, sr, 15.0),
            mix_smooth: ParamSmoother::new(config.mix, sr, 12.0),
            gain_smooth: ParamSmoother::new(out_gain, sr, 12.0),
            in_energy: 0.0,
            out_energy: 0.0,
            mono_energy: 0.0,
            mid_energy: 0.0,
            side_energy: 0.0,
            meter_coeff: clamp_f64(1.0 - exp_f64(-1000.0 / (60.0 * sr)), 1.0e-5, 0.2),
            peak_l: 0.0,
            peak_r: 0.0,
            clipped_samples: 0,
            processed_frames: 0,
            last_guard_gain: 1.0,
            last_correlation: 1.0,
            last_delay_ms: config.delay_ms,
            last_width: config.width,
            last_comb_notch_db: 0.0,
        };
        engine.last_comb_notch_db = engine.analyze_comb_spectrum().worst_notch_db;
        Ok(engine)
    }

    #[inline]
    pub fn config(&self) -> HaasConfig {
        self.config
    }

    pub fn set_config(&mut self, config: HaasConfig) -> HaasResult<()> {
        config.validate()?;
        let sr = config.sample_rate;
        let sr_changed = abs_f64(sr - self.config.sample_rate) > 1.0e-6;
        self.config = config;
        if sr_changed {
            self.delay_l_smooth.set_time(sr, 24.0);
            self.delay_r_smooth.set_time(sr, 24.0);
            self.width_smooth.set_time(sr, 15.0);
            self.mix_smooth.set_time(sr, 12.0);
            self.gain_smooth.set_time(sr, 12.0);
            self.mono_guard.set_sample_rate(sr);
            self.dc_l = DcBlocker::new(sr);
            self.dc_r = DcBlocker::new(sr);
            self.meter_coeff = clamp_f64(1.0 - exp_f64(-1000.0 / (60.0 * sr)), 1.0e-5, 0.2);
        }
        self.delay_l.set_damping(sr, config.damping_hz);
        self.delay_r.set_damping(sr, config.damping_hz);
        self.xo_l
            .configure(sr, config.bass_crossover_hz, config.bass_anchor);
        self.xo_r
            .configure(sr, config.bass_crossover_hz, config.bass_anchor);
        self.decorrelator
            .configure(sr, config.allpass_stages, config.allpass_depth);
        self.tilt_eq.configure(sr, config.tilt_db);
        let (dl_ms, dr_ms) = compute_channel_delays_ms(&config);
        let max_smp = (MAX_DELAY_SAMPLES - 4) as f64;
        self.delay_l_smooth
            .set_target(clamp_f64(dl_ms * sr * 0.001, 0.0, max_smp));
        self.delay_r_smooth
            .set_target(clamp_f64(dr_ms * sr * 0.001, 0.0, max_smp));
        self.width_smooth.set_target(config.width);
        self.mix_smooth.set_target(config.mix);
        self.gain_smooth
            .set_target(db_to_gain_f64(config.output_gain_db));
        self.last_comb_notch_db = self.analyze_comb_spectrum().worst_notch_db;
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: WidenerPreset) -> HaasResult<()> {
        let cfg = HaasConfig::from_preset(preset, self.config.sample_rate)?;
        self.set_config(cfg)
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn snap_parameters(&mut self) {
        let sr = self.config.sample_rate;
        let (dl_ms, dr_ms) = compute_channel_delays_ms(&self.config);
        let max_smp = (MAX_DELAY_SAMPLES - 4) as f64;
        self.delay_l_smooth
            .snap(clamp_f64(dl_ms * sr * 0.001, 0.0, max_smp));
        self.delay_r_smooth
            .snap(clamp_f64(dr_ms * sr * 0.001, 0.0, max_smp));
        self.width_smooth.snap(self.config.width);
        self.mix_smooth.snap(self.config.mix);
        self.gain_smooth
            .snap(db_to_gain_f64(self.config.output_gain_db));
    }

    pub fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.xo_l.reset();
        self.xo_r.reset();
        self.decorrelator.reset();
        self.tilt_eq.reset();
        self.dc_l.reset();
        self.dc_r.reset();
        self.mono_guard.reset();
        self.in_energy = 0.0;
        self.out_energy = 0.0;
        self.mono_energy = 0.0;
        self.mid_energy = 0.0;
        self.side_energy = 0.0;
        self.peak_l = 0.0;
        self.peak_r = 0.0;
        self.clipped_samples = 0;
        self.processed_frames = 0;
        self.last_guard_gain = 1.0;
        self.last_correlation = 1.0;
        self.snap_parameters();
    }

    pub fn recommended_gain_compensation_db(&self) -> f64 {
        let width_excess = max_f64(self.config.width - 1.0, 0.0);
        let delay_factor = clamp_f64(self.config.delay_ms / MAX_HAAS_DELAY_MS, 0.0, 1.0);
        let comp = -(width_excess * 1.35 + delay_factor * 0.45) * self.config.mix;
        clamp_f64(comp, -3.5, 0.0)
    }

    pub fn predict_mono_sum_gain_db(&self, freq_hz: f64) -> f64 {
        if self.config.bypass || self.config.mix <= 1.0e-5 {
            return 0.0;
        }
        let sr = self.config.sample_rate;
        let safe_f = clamp_f64(freq_hz, 20.0, sr * 0.48);
        if self.config.bass_anchor != BassAnchorMode::Bypass
            && safe_f < self.config.bass_crossover_hz * 0.7
        {
            return 0.0;
        }
        let (dl_ms, dr_ms) = compute_channel_delays_ms(&self.config);
        let dt_sec = (dl_ms - dr_ms) * 0.001;
        let delta_phi = TWO_PI_F64 * safe_f * dt_sec;
        let (s_d, c_d) = sin_cos_f64(delta_phi);
        let ap_scale = match self.config.mono_guard {
            MonoGuardMode::AllpassDecorrelate | MonoGuardMode::HybridSafe => {
                self.config.mono_protection
            }
            MonoGuardMode::CombNotchBalance => self.config.mono_protection * 0.5,
            MonoGuardMode::Off | MonoGuardMode::DynamicSideCut => 0.0,
        };
        let (ap_r, ap_i) = self
            .decorrelator
            .eval_phase_diff_complex(sr, safe_f, ap_scale);
        let pol_sign = match self.config.polarity {
            ChannelPolarity::Normal | ChannelPolarity::InvertSide => 1.0,
            ChannelPolarity::InvertDelayed => -1.0,
        };
        let comb_r = c_d * ap_r - s_d * ap_i;
        let comb_i = c_d * ap_i + s_d * ap_r;
        let wet_r = 0.5 * (1.0 + pol_sign * comb_r);
        let wet_i = 0.5 * (pol_sign * comb_i);
        let comb_balance = match self.config.mono_guard {
            MonoGuardMode::CombNotchBalance | MonoGuardMode::HybridSafe => {
                self.config.mono_protection * 0.55
            }
            _ => 0.0,
        };
        let eff_r = (1.0 - comb_balance) * wet_r + comb_balance * 1.0;
        let eff_i = (1.0 - comb_balance) * wet_i;
        let mixed_r = (1.0 - self.config.mix) + self.config.mix * eff_r;
        let mixed_i = self.config.mix * eff_i;
        let mag = sqrt_f64(max_f64(mixed_r * mixed_r + mixed_i * mixed_i, 1.0e-12));
        gain_to_db_f64(mag)
    }

    pub fn analyze_comb_spectrum(&self) -> CombSpectrumReport {
        let mut probe_freqs_hz = [0.0; COMB_PROBE_BINS];
        let mut mono_gain_db = [0.0; COMB_PROBE_BINS];
        let min_f = 80.0;
        let max_f = min_f64(16000.0, self.config.sample_rate * 0.45);
        let ratio = max_f / min_f;
        let ln_ratio = ln_f64(ratio);
        let mut worst_notch_db = 120.0;
        let mut worst_notch_hz = min_f;
        let mut max_peak_db = -120.0;
        let mut sum_db = 0.0;
        let mut i = 0;
        while i < COMB_PROBE_BINS {
            let t = (i as f64) / ((COMB_PROBE_BINS - 1) as f64);
            let f = min_f * exp_f64(ln_ratio * t);
            let g_db = self.predict_mono_sum_gain_db(f);
            probe_freqs_hz[i] = f;
            mono_gain_db[i] = g_db;
            sum_db += g_db;
            if g_db < worst_notch_db {
                worst_notch_db = g_db;
                worst_notch_hz = f;
            }
            if g_db > max_peak_db {
                max_peak_db = g_db;
            }
            i += 1;
        }
        let ripple_db = max_f64(max_peak_db - worst_notch_db, 0.0);
        CombSpectrumReport {
            probe_freqs_hz,
            mono_gain_db,
            worst_notch_db,
            worst_notch_hz,
            max_peak_db,
            ripple_db,
            mean_mono_gain_db: sum_db / (COMB_PROBE_BINS as f64),
        }
    }

    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_f32(left) as f64;
        let in_r = sanitize_f32(right) as f64;
        let in_pwr = 0.5 * (in_l * in_l + in_r * in_r);
        self.in_energy += (in_pwr - self.in_energy) * self.meter_coeff;
        self.processed_frames = self.processed_frames.saturating_add(1);

        let dl_smp = self.delay_l_smooth.next();
        let dr_smp = self.delay_r_smooth.next();
        let width_now = self.width_smooth.next();
        let mix_now = self.mix_smooth.next();
        let gain_now = self.gain_smooth.next();

        if self.config.bypass {
            self.delay_l.write(in_l as f32);
            self.delay_r.write(in_r as f32);
            self.update_output_meters(in_l, in_r);
            return (in_l as f32, in_r as f32);
        }

        let (low_l, high_l) = self.xo_l.split(in_l);
        let (low_r, high_r) = self.xo_r.split(in_r);

        let (proc_in_l, proc_in_r) = if self.config.mode == HaasMode::MidSideDecorrelate {
            let m = 0.5 * (high_l + high_r);
            let s = 0.5 * (high_l - high_r);
            (m + s, m - s)
        } else {
            (high_l, high_r)
        };

        self.delay_l.write(proc_in_l as f32);
        self.delay_r.write(proc_in_r as f32);
        let raw_dl = self.delay_l.read_delayed(dl_smp) as f64;
        let raw_dr = self.delay_r.read_delayed(dr_smp) as f64;

        let (mut wl, mut wr) = match self.config.mode {
            HaasMode::LeftLeads => (high_l, raw_dr),
            HaasMode::RightLeads => (raw_dl, high_r),
            HaasMode::DualOffset => (raw_dl, raw_dr),
            HaasMode::MidSideDecorrelate => {
                let m = 0.5 * (high_l + high_r);
                let s_del = 0.5 * (raw_dl - raw_dr);
                (m + s_del, m - s_del)
            }
        };

        if self.config.polarity == ChannelPolarity::InvertDelayed {
            match self.config.mode {
                HaasMode::LeftLeads => wr = -wr,
                HaasMode::RightLeads => wl = -wl,
                HaasMode::DualOffset | HaasMode::MidSideDecorrelate => wr = -wr,
            }
        }

        let ap_scale = match self.config.mono_guard {
            MonoGuardMode::AllpassDecorrelate | MonoGuardMode::HybridSafe => {
                self.config.mono_protection
            }
            MonoGuardMode::CombNotchBalance => self.config.mono_protection * 0.45,
            MonoGuardMode::Off | MonoGuardMode::DynamicSideCut => 0.0,
        };
        let (dl_ap, dr_ap) = self.decorrelator.process_stereo(wl, wr, ap_scale);
        wl = dl_ap;
        wr = dr_ap;

        let (eq_l, eq_r) = self.tilt_eq.process_stereo(wl, wr);
        wl = eq_l;
        wr = eq_r;

        let mid_dry = 0.5 * (high_l + high_r);
        let mut mid = 0.5 * (wl + wr);
        let mut side = 0.5 * (wl - wr);
        if self.config.polarity == ChannelPolarity::InvertSide {
            side = -side;
        }

        let comb_bal = match self.config.mono_guard {
            MonoGuardMode::CombNotchBalance | MonoGuardMode::HybridSafe => {
                self.config.mono_protection * 0.55
            }
            _ => 0.0,
        };
        mid = mid * (1.0 - comb_bal) + mid_dry * comb_bal;

        let guard_active = matches!(
            self.config.mono_guard,
            MonoGuardMode::DynamicSideCut | MonoGuardMode::HybridSafe
        );
        let (guard_gain, corr) = self.mono_guard.update(
            mid + side,
            mid - side,
            self.config.mono_protection,
            self.config.correlation_threshold,
            guard_active,
        );
        self.last_guard_gain = guard_gain;
        self.last_correlation = corr;

        let eff_width = width_now * guard_gain;
        self.last_width = eff_width;
        self.last_delay_ms = max_f64(dl_smp, dr_smp) * 1000.0 / self.config.sample_rate;
        side *= eff_width;

        let trim = clamp_f64(self.config.balance_trim, -1.0, 1.0);
        let bal_l = if trim > 0.0 { 1.0 - trim * 0.35 } else { 1.0 };
        let bal_r = if trim < 0.0 { 1.0 + trim * 0.35 } else { 1.0 };

        let wet_high_l = (mid + side) * bal_l;
        let wet_high_r = (mid - side) * bal_r;

        let bass_mono = if self.config.bass_anchor == BassAnchorMode::Bypass {
            (0.0, 0.0)
        } else {
            let low_m = 0.5 * (low_l + low_r);
            (low_m, low_m)
        };

        let auto_comp = if self.config.auto_gain_comp {
            db_to_gain_f64(self.recommended_gain_compensation_db())
        } else {
            1.0
        };
        let total_gain = gain_now * auto_comp;

        let out_wet_l = self.dc_l.process(bass_mono.0 + wet_high_l) * total_gain;
        let out_wet_r = self.dc_r.process(bass_mono.1 + wet_high_r) * total_gain;

        let mixed_l = in_l * (1.0 - mix_now) + out_wet_l * mix_now;
        let mixed_r = in_r * (1.0 - mix_now) + out_wet_r * mix_now;

        let final_l = soft_protect(mixed_l, &mut self.clipped_samples);
        let final_r = soft_protect(mixed_r, &mut self.clipped_samples);
        self.update_output_meters(final_l, final_r);
        (final_l as f32, final_r as f32)
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) -> HaasResult<()> {
        if left.len() != right.len() {
            return Err(HaasError::new(
                HaasErrorKind::BufferLengthMismatch,
                left.len() as f64,
            ));
        }
        let mut i = 0;
        while i < left.len() {
            if !left[i].is_finite() {
                return Err(HaasError::new(HaasErrorKind::NonFiniteInput, i as f64));
            }
            if !right[i].is_finite() {
                return Err(HaasError::new(HaasErrorKind::NonFiniteInput, i as f64));
            }
            let (ol, or) = self.process_frame(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, buffer: &mut [f32]) -> HaasResult<()> {
        if !buffer.len().is_multiple_of(2) {
            return Err(HaasError::new(
                HaasErrorKind::BufferLengthMismatch,
                buffer.len() as f64,
            ));
        }
        let mut i = 0;
        while i < buffer.len() {
            if !buffer[i].is_finite() || !buffer[i + 1].is_finite() {
                return Err(HaasError::new(HaasErrorKind::NonFiniteInput, i as f64));
            }
            let (ol, or) = self.process_frame(buffer[i], buffer[i + 1]);
            buffer[i] = ol;
            buffer[i + 1] = or;
            i += 2;
        }
        Ok(())
    }

    pub fn process_mono_to_stereo(
        &mut self,
        mono: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> HaasResult<()> {
        if mono.len() != out_left.len() || mono.len() != out_right.len() {
            return Err(HaasError::new(
                HaasErrorKind::BufferLengthMismatch,
                mono.len() as f64,
            ));
        }
        let mut i = 0;
        while i < mono.len() {
            if !mono[i].is_finite() {
                return Err(HaasError::new(HaasErrorKind::NonFiniteInput, i as f64));
            }
            let (ol, or) = self.process_frame(mono[i], mono[i]);
            out_left[i] = ol;
            out_right[i] = or;
            i += 1;
        }
        Ok(())
    }

    #[inline]
    fn update_output_meters(&mut self, out_l: f64, out_r: f64) {
        let out_pwr = 0.5 * (out_l * out_l + out_r * out_r);
        let mono_val = 0.5 * (out_l + out_r);
        let side_val = 0.5 * (out_l - out_r);
        self.out_energy += (out_pwr - self.out_energy) * self.meter_coeff;
        self.mono_energy += (mono_val * mono_val - self.mono_energy) * self.meter_coeff;
        self.mid_energy += (mono_val * mono_val - self.mid_energy) * self.meter_coeff;
        self.side_energy += (side_val * side_val - self.side_energy) * self.meter_coeff;
        let al = abs_f64(out_l);
        let ar = abs_f64(out_r);
        if al > self.peak_l {
            self.peak_l = al;
        }
        if ar > self.peak_r {
            self.peak_r = ar;
        }
    }

    pub fn telemetry(&self) -> TelemetrySnapshot {
        let input_rms_db = gain_to_db_f64(sqrt_f64(self.in_energy));
        let output_rms_db = gain_to_db_f64(sqrt_f64(self.out_energy));
        let mono_sum_rms_db = gain_to_db_f64(sqrt_f64(self.mono_energy));
        let mono_loss_db = max_f64(output_rms_db - mono_sum_rms_db, 0.0);
        let side_to_mid_db =
            gain_to_db_f64(sqrt_f64(self.side_energy)) - gain_to_db_f64(sqrt_f64(self.mid_energy));
        TelemetrySnapshot {
            input_rms_db,
            output_rms_db,
            mono_sum_rms_db,
            mono_loss_db,
            correlation: self.last_correlation,
            side_to_mid_db: clamp_f64(side_to_mid_db, -120.0, 120.0),
            effective_delay_ms: self.last_delay_ms,
            effective_width: self.last_width,
            guard_attenuation_db: gain_to_db_f64(self.last_guard_gain),
            comb_notch_depth_db: self.last_comb_notch_db,
            peak_l_db: gain_to_db_f64(self.peak_l),
            peak_r_db: gain_to_db_f64(self.peak_r),
            clipped_samples: self.clipped_samples,
            processed_frames: self.processed_frames,
        }
    }
}

#[inline]
fn compute_channel_delays_ms(config: &HaasConfig) -> (f64, f64) {
    match config.mode {
        HaasMode::LeftLeads => (0.0, config.delay_ms),
        HaasMode::RightLeads => (config.delay_ms, 0.0),
        HaasMode::DualOffset => (config.secondary_delay_ms, config.delay_ms),
        HaasMode::MidSideDecorrelate => (config.secondary_delay_ms * 0.5, config.delay_ms * 0.5),
    }
}

#[inline]
fn soft_protect(x: f64, clipped: &mut u64) -> f64 {
    let clean = sanitize_f64(x);
    if abs_f64(clean) <= 1.0 {
        clean
    } else {
        *clipped = clipped.saturating_add(1);
        tanh_f64(clean)
    }
}

pub fn measure_stereo_correlation(left: &[f32], right: &[f32]) -> HaasResult<f64> {
    if left.len() != right.len() {
        return Err(HaasError::new(
            HaasErrorKind::BufferLengthMismatch,
            left.len() as f64,
        ));
    }
    let mut sum_lr = 0.0;
    let mut sum_l2 = 0.0;
    let mut sum_r2 = 0.0;
    let mut i = 0;
    while i < left.len() {
        if !left[i].is_finite() || !right[i].is_finite() {
            return Err(HaasError::new(HaasErrorKind::NonFiniteInput, i as f64));
        }
        let l = left[i] as f64;
        let r = right[i] as f64;
        sum_lr += l * r;
        sum_l2 += l * l;
        sum_r2 += r * r;
        i += 1;
    }
    let denom = sqrt_f64(sum_l2 * sum_r2);
    if denom <= 1.0e-12 {
        Ok(1.0)
    } else {
        Ok(clamp_f64(sum_lr / denom, -1.0, 1.0))
    }
}

pub fn measure_mono_loss_db(left: &[f32], right: &[f32]) -> HaasResult<f64> {
    if left.len() != right.len() {
        return Err(HaasError::new(
            HaasErrorKind::BufferLengthMismatch,
            left.len() as f64,
        ));
    }
    if left.is_empty() {
        return Ok(0.0);
    }
    let mut st_sum = 0.0;
    let mut mn_sum = 0.0;
    let mut i = 0;
    while i < left.len() {
        if !left[i].is_finite() || !right[i].is_finite() {
            return Err(HaasError::new(HaasErrorKind::NonFiniteInput, i as f64));
        }
        let l = left[i] as f64;
        let r = right[i] as f64;
        st_sum += 0.5 * (l * l + r * r);
        let m = 0.5 * (l + r);
        mn_sum += m * m;
        i += 1;
    }
    let n = left.len() as f64;
    let st_db = gain_to_db_f64(sqrt_f64(st_sum / n));
    let mn_db = gain_to_db_f64(sqrt_f64(mn_sum / n));
    Ok(max_f64(st_db - mn_db, 0.0))
}
