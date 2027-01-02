#![cfg_attr(not(test), no_std)]

mod math {
    const LN2: f64 = 0.693_147_180_559_945_3;
    const INV_LN2: f64 = 1.442_695_040_888_963_4;
    const PI: f64 = 3.141_592_653_589_793;
    const TAU: f64 = 6.283_185_307_179_586;
    const DENORMAL_THRESHOLD: f64 = 1.0e-24;
    const LN10_OVER_20: f64 = 0.115_129_254_649_702_29;
    const TWENTY_OVER_LN10: f64 = 8.685_889_638_065_037;

    #[inline]
    pub(crate) fn abs(x: f64) -> f64 {
        if x < 0.0 { -x } else { x }
    }

    #[inline]
    pub(crate) fn max(a: f64, b: f64) -> f64 {
        if a >= b { a } else { b }
    }

    #[inline]
    pub(crate) fn min(a: f64, b: f64) -> f64 {
        if a <= b { a } else { b }
    }

    #[inline]
    pub(crate) fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
        if x < lo {
            lo
        } else if x > hi {
            hi
        } else {
            x
        }
    }

    #[inline]
    pub(crate) fn flush_denormal(x: f64) -> f64 {
        if abs(x) < DENORMAL_THRESHOLD { 0.0 } else { x }
    }

    #[inline]
    pub(crate) fn sanitize(x: f64, fallback: f64) -> (f64, bool) {
        if x.is_finite() {
            (flush_denormal(x), false)
        } else {
            (fallback, true)
        }
    }

    #[inline]
    pub(crate) fn floor(x: f64) -> f64 {
        let truncated = x as i64;
        let tf = truncated as f64;
        if tf > x { tf - 1.0 } else { tf }
    }

    #[inline]
    pub(crate) fn sqrt(x: f64) -> f64 {
        if x <= 0.0 {
            return 0.0;
        }
        if !x.is_finite() {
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
    pub(crate) fn exp(x: f64) -> f64 {
        if !x.is_finite() {
            return if x < 0.0 { 0.0 } else { 1.0e300 };
        }
        let clamped = clamp(x, -700.0, 700.0);
        let k_f = floor(clamped * INV_LN2 + 0.5);
        let k = k_f as i64;
        let r = clamped - k_f * LN2;
        let r2 = r * r;
        let p = 1.0
            + r * (1.0
                + r * (0.5
                    + r * (0.166_666_666_666_666_66
                        + r * (0.041_666_666_666_666_664
                            + r * (0.008_333_333_333_333_333
                                + r * (0.001_388_888_888_888_889
                                    + r * 0.000_198_412_698_412_698_4))))));
        let scale = if r2 >= 0.0 { ldexp_approx(p, k) } else { p };
        flush_denormal(scale)
    }

    #[inline]
    fn ldexp_approx(mut val: f64, mut exp_i: i64) -> f64 {
        if exp_i > 1022 {
            return 1.0e300;
        }
        if exp_i < -1022 {
            return 0.0;
        }
        while exp_i > 0 {
            let step = if exp_i > 60 { 60 } else { exp_i };
            val *= (1_u64 << (step as u32)) as f64;
            exp_i -= step;
        }
        while exp_i < 0 {
            let step = if exp_i < -60 { 60 } else { -exp_i };
            val /= (1_u64 << (step as u32)) as f64;
            exp_i += step;
        }
        val
    }

    #[inline]
    pub(crate) fn ln(x: f64) -> f64 {
        if x <= 0.0 || !x.is_finite() {
            return -700.0;
        }
        let bits = x.to_bits();
        let exp_raw = ((bits >> 52) & 0x7ff) as i64;
        let k = exp_raw - 1023;
        let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
        let m = f64::from_bits(mant_bits);
        let t = (m - 1.0) / (m + 1.0);
        let t2 = t * t;
        let mut term = t;
        let mut sum = t;
        let mut n = 3;
        while n <= 23 {
            term *= t2;
            sum += term / (n as f64);
            n += 2;
        }
        2.0 * sum + (k as f64) * LN2
    }

    #[inline]
    pub(crate) fn log_cosh(x: f64) -> f64 {
        let ax = abs(x);
        if ax > 20.0 {
            ax - LN2
        } else {
            let e = exp(-2.0 * ax);
            ax + ln(0.5 * (1.0 + e))
        }
    }

    #[inline]
    pub(crate) fn tanh(x: f64) -> f64 {
        if x >= 18.0 {
            1.0
        } else if x <= -18.0 {
            -1.0
        } else {
            let e2 = exp(2.0 * x);
            (e2 - 1.0) / (e2 + 1.0)
        }
    }

    #[inline]
    pub(crate) fn db_to_lin(db: f64) -> f64 {
        exp(db * LN10_OVER_20)
    }

    #[inline]
    pub(crate) fn lin_to_db(lin: f64) -> f64 {
        let safe = max(abs(lin), 1.0e-12);
        ln(safe) * TWENTY_OVER_LN10
    }

    #[inline]
    pub(crate) fn sin(x: f64) -> f64 {
        let turns = floor((x + PI) / TAU);
        let r = x - turns * TAU;
        let r2 = r * r;
        let mut term = r;
        let mut sum = r;
        let mut n = 1;
        while n <= 10 {
            let d1 = (2 * n) as f64;
            let d2 = (2 * n + 1) as f64;
            term *= -r2 / (d1 * d2);
            sum += term;
            n += 1;
        }
        sum
    }

    #[inline]
    pub(crate) fn cos(x: f64) -> f64 {
        sin(x + 0.5 * PI)
    }

    #[inline]
    pub(crate) fn two_pi() -> f64 {
        TAU
    }

    #[inline]
    pub(crate) fn fnv1a_init() -> u64 {
        0xcbf2_9ce4_8422_2325
    }

    #[inline]
    pub(crate) fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
        (hash ^ (byte as u64)).wrapping_mul(0x0000_0100_0000_01b3)
    }

    #[inline]
    pub(crate) fn fnv1a_u64(mut hash: u64, val: u64) -> u64 {
        let bytes = val.to_le_bytes();
        let mut i = 0;
        while i < 8 {
            hash = fnv1a_byte(hash, bytes[i]);
            i += 1;
        }
        hash
    }

    #[inline]
    pub(crate) fn fnv1a_f64(hash: u64, val: f64) -> u64 {
        let norm = if val == 0.0 { 0.0 } else { val };
        fnv1a_u64(hash, norm.to_bits())
    }
}

const MAX_CHANNELS: usize = 8;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const ADAA_EPS: f64 = 1.0e-5;
const SAFETY_CEILING: f64 = 3.981_071_705_534_972_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriodeError {
    InvalidSampleRate,
    InvalidDrive,
    InvalidBias,
    InvalidAsymmetry,
    InvalidPlateSag,
    InvalidCathodeBypass,
    InvalidDcBlockerCutoff,
    InvalidMillerCutoff,
    InvalidMix,
    InvalidOutputGain,
    InvalidChannelCount,
    InvalidBlockLayout,
    InvalidProbeFrequency,
    NonFiniteParameter,
}

impl TriodeError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 Hz 至 384000 Hz 之间。",
            Self::InvalidDrive => "输入激励增益必须在 -24 dB 至 +36 dB 之间。",
            Self::InvalidBias => "静态直流偏置必须在 -0.85 至 +0.85 之间。",
            Self::InvalidAsymmetry => "正负半周不对称系数必须在 -0.90 至 +0.90 之间。",
            Self::InvalidPlateSag => "屏压跌落深度必须在 0.0 至 0.95 之间，且时间常数须大于零。",
            Self::InvalidCathodeBypass => {
                "阴极偏置漂移系数必须在 0.0 至 1.0 之间，且时间常数须大于零。"
            }
            Self::InvalidDcBlockerCutoff => "隔直高通截止频率必须在 2.0 Hz 至 40.0 Hz 之间。",
            Self::InvalidMillerCutoff => {
                "密勒电容低通截止频率必须高于 200.0 Hz 且低于奈奎斯特频率。"
            }
            Self::InvalidMix => "干湿比混合度必须在 0.0 至 1.0 之间。",
            Self::InvalidOutputGain => "输出补偿增益必须在 -24 dB 至 +24 dB 之间。",
            Self::InvalidChannelCount => "声道数量必须在 1 至 8 之间。",
            Self::InvalidBlockLayout => "音频块长度与声道交错布局不匹配。",
            Self::InvalidProbeFrequency => {
                "谐波探测频率必须高于 20 Hz 且低于奈奎斯特频率的四分之一。"
            }
            Self::NonFiniteParameter => "配置参数包含非有限数值（NaN 或 Inf）。",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriodeModel {
    Model12ax7,
    Model12au7,
    Model6sn7,
    ModelEcc88,
}

impl TriodeModel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Model12ax7 => "12AX7 高增益暖声三极管",
            Self::Model12au7 => "12AU7 宽裕软膝三极管",
            Self::Model6sn7 => "6SN7 复古控台偶次谐波管",
            Self::ModelEcc88 => "ECC88 精密母带微偏置管",
        }
    }

    #[inline]
    fn code(self) -> u64 {
        match self {
            Self::Model12ax7 => 1,
            Self::Model12au7 => 2,
            Self::Model6sn7 => 3,
            Self::ModelEcc88 => 4,
        }
    }

    #[inline]
    fn curves(self) -> (f64, f64, f64) {
        match self {
            Self::Model12ax7 => (1.28, 0.92, 0.24),
            Self::Model12au7 => (0.95, 0.88, 0.14),
            Self::Model6sn7 => (1.15, 0.82, 0.30),
            Self::ModelEcc88 => (1.06, 0.94, 0.18),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatingClass {
    ClassA,
    ClassAB,
    StarvedPlate,
}

impl OperatingClass {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClassA => "甲类（Class A）",
            Self::ClassAB => "甲乙类（Class AB）",
            Self::StarvedPlate => "低屏压（Starved Plate）",
        }
    }

    #[inline]
    fn code(self) -> u64 {
        match self {
            Self::ClassA => 1,
            Self::ClassAB => 2,
            Self::StarvedPlate => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AntialiasMode {
    Direct,
    Adaa1,
    Oversampled2x,
    Oversampled4x,
}

impl AntialiasMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Direct => "直通零延迟",
            Self::Adaa1 => "一阶反导数抗混叠（ADAA1）",
            Self::Oversampled2x => "2 倍过采样",
            Self::Oversampled4x => "4 倍过采样",
        }
    }

    #[inline]
    fn code(self) -> u64 {
        match self {
            Self::Direct => 1,
            Self::Adaa1 => 2,
            Self::Oversampled2x => 3,
            Self::Oversampled4x => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeConfig {
    pub sample_rate: f64,
    pub model: TriodeModel,
    pub operating_class: OperatingClass,
    pub antialias: AntialiasMode,
    pub drive_db: f64,
    pub dc_bias: f64,
    pub asymmetry: f64,
    pub cathode_drift: f64,
    pub cathode_tau_ms: f64,
    pub plate_sag: f64,
    pub sag_attack_ms: f64,
    pub sag_release_ms: f64,
    pub dc_blocker_hz: f64,
    pub miller_cutoff_hz: f64,
    pub mix: f64,
    pub output_gain_db: f64,
    pub enable_dc_blocker: bool,
    pub enable_miller_filter: bool,
}

impl TriodeConfig {
    pub fn preset(model: TriodeModel, sample_rate: f64) -> Self {
        let nyquist = sample_rate * 0.5;
        let miller = math::min(18_500.0, nyquist * 0.85);
        match model {
            TriodeModel::Model12ax7 => Self {
                sample_rate,
                model,
                operating_class: OperatingClass::ClassA,
                antialias: AntialiasMode::Adaa1,
                drive_db: 6.0,
                dc_bias: 0.18,
                asymmetry: 0.28,
                cathode_drift: 0.22,
                cathode_tau_ms: 45.0,
                plate_sag: 0.18,
                sag_attack_ms: 8.0,
                sag_release_ms: 140.0,
                dc_blocker_hz: 12.0,
                miller_cutoff_hz: miller,
                mix: 1.0,
                output_gain_db: -2.0,
                enable_dc_blocker: true,
                enable_miller_filter: true,
            },
            TriodeModel::Model12au7 => Self {
                sample_rate,
                model,
                operating_class: OperatingClass::ClassA,
                antialias: AntialiasMode::Adaa1,
                drive_db: 3.0,
                dc_bias: 0.10,
                asymmetry: 0.16,
                cathode_drift: 0.12,
                cathode_tau_ms: 60.0,
                plate_sag: 0.10,
                sag_attack_ms: 12.0,
                sag_release_ms: 160.0,
                dc_blocker_hz: 10.0,
                miller_cutoff_hz: miller,
                mix: 1.0,
                output_gain_db: -1.0,
                enable_dc_blocker: true,
                enable_miller_filter: true,
            },
            TriodeModel::Model6sn7 => Self {
                sample_rate,
                model,
                operating_class: OperatingClass::ClassAB,
                antialias: AntialiasMode::Oversampled2x,
                drive_db: 7.5,
                dc_bias: 0.24,
                asymmetry: 0.36,
                cathode_drift: 0.28,
                cathode_tau_ms: 52.0,
                plate_sag: 0.22,
                sag_attack_ms: 10.0,
                sag_release_ms: 180.0,
                dc_blocker_hz: 14.0,
                miller_cutoff_hz: miller,
                mix: 1.0,
                output_gain_db: -2.5,
                enable_dc_blocker: true,
                enable_miller_filter: true,
            },
            TriodeModel::ModelEcc88 => Self {
                sample_rate,
                model,
                operating_class: OperatingClass::ClassA,
                antialias: AntialiasMode::Oversampled4x,
                drive_db: 2.5,
                dc_bias: 0.08,
                asymmetry: 0.12,
                cathode_drift: 0.08,
                cathode_tau_ms: 35.0,
                plate_sag: 0.06,
                sag_attack_ms: 6.0,
                sag_release_ms: 110.0,
                dc_blocker_hz: 8.0,
                miller_cutoff_hz: miller,
                mix: 0.85,
                output_gain_db: -0.5,
                enable_dc_blocker: true,
                enable_miller_filter: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), TriodeError> {
        let params = [
            self.sample_rate,
            self.drive_db,
            self.dc_bias,
            self.asymmetry,
            self.cathode_drift,
            self.cathode_tau_ms,
            self.plate_sag,
            self.sag_attack_ms,
            self.sag_release_ms,
            self.dc_blocker_hz,
            self.miller_cutoff_hz,
            self.mix,
            self.output_gain_db,
        ];
        let mut i = 0;
        while i < params.len() {
            if !params[i].is_finite() {
                return Err(TriodeError::NonFiniteParameter);
            }
            i += 1;
        }
        if self.sample_rate < MIN_SAMPLE_RATE || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(TriodeError::InvalidSampleRate);
        }
        if self.drive_db < -24.0 || self.drive_db > 36.0 {
            return Err(TriodeError::InvalidDrive);
        }
        if self.dc_bias < -0.85 || self.dc_bias > 0.85 {
            return Err(TriodeError::InvalidBias);
        }
        if self.asymmetry < -0.90 || self.asymmetry > 0.90 {
            return Err(TriodeError::InvalidAsymmetry);
        }
        if self.cathode_drift < 0.0 || self.cathode_drift > 1.0 || self.cathode_tau_ms <= 0.1 {
            return Err(TriodeError::InvalidCathodeBypass);
        }
        if self.plate_sag < 0.0
            || self.plate_sag > 0.95
            || self.sag_attack_ms <= 0.1
            || self.sag_release_ms <= 0.1
        {
            return Err(TriodeError::InvalidPlateSag);
        }
        if self.dc_blocker_hz < 2.0 || self.dc_blocker_hz > 40.0 {
            return Err(TriodeError::InvalidDcBlockerCutoff);
        }
        if self.miller_cutoff_hz <= 200.0 || self.miller_cutoff_hz >= self.sample_rate * 0.5 {
            return Err(TriodeError::InvalidMillerCutoff);
        }
        if self.mix < 0.0 || self.mix > 1.0 {
            return Err(TriodeError::InvalidMix);
        }
        if self.output_gain_db < -24.0 || self.output_gain_db > 24.0 {
            return Err(TriodeError::InvalidOutputGain);
        }
        Ok(())
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut h = math::fnv1a_init();
        h = math::fnv1a_f64(h, self.sample_rate);
        h = math::fnv1a_u64(h, self.model.code());
        h = math::fnv1a_u64(h, self.operating_class.code());
        h = math::fnv1a_u64(h, self.antialias.code());
        h = math::fnv1a_f64(h, self.drive_db);
        h = math::fnv1a_f64(h, self.dc_bias);
        h = math::fnv1a_f64(h, self.asymmetry);
        h = math::fnv1a_f64(h, self.cathode_drift);
        h = math::fnv1a_f64(h, self.cathode_tau_ms);
        h = math::fnv1a_f64(h, self.plate_sag);
        h = math::fnv1a_f64(h, self.sag_attack_ms);
        h = math::fnv1a_f64(h, self.sag_release_ms);
        h = math::fnv1a_f64(h, self.dc_blocker_hz);
        h = math::fnv1a_f64(h, self.miller_cutoff_hz);
        h = math::fnv1a_f64(h, self.mix);
        h = math::fnv1a_f64(h, self.output_gain_db);
        h = math::fnv1a_byte(h, u8::from(self.enable_dc_blocker));
        h = math::fnv1a_byte(h, u8::from(self.enable_miller_filter));
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ShaperCoeffs {
    pos_gain: f64,
    neg_gain: f64,
    pos_ceil: f64,
    neg_ceil: f64,
    class_bias_extra: f64,
    even_blend: f64,
}

impl ShaperCoeffs {
    fn from_config(cfg: &TriodeConfig) -> Self {
        let (base_gain, base_neg_ratio, base_even) = cfg.model.curves();
        let asym_shift = cfg.asymmetry * 0.45;
        let (class_gain, class_ceil_pos, class_ceil_neg, class_bias_extra) = match cfg
            .operating_class
        {
            OperatingClass::ClassA => (1.0, 1.0 + asym_shift * 0.35, 1.0 - asym_shift * 0.2, 0.0),
            OperatingClass::ClassAB => (
                1.12,
                1.08 + asym_shift * 0.4,
                0.92 - asym_shift * 0.25,
                0.06,
            ),
            OperatingClass::StarvedPlate => (
                1.30,
                0.72 + asym_shift * 0.25,
                0.85 - asym_shift * 0.15,
                0.12,
            ),
        };
        let pos_gain = base_gain * class_gain * (1.0 + asym_shift * 0.5);
        let neg_gain = base_gain * class_gain * base_neg_ratio * (1.0 - asym_shift * 0.5);
        Self {
            pos_gain: math::max(0.25, pos_gain),
            neg_gain: math::max(0.25, neg_gain),
            pos_ceil: math::max(0.35, class_ceil_pos),
            neg_ceil: math::max(0.35, class_ceil_neg),
            class_bias_extra,
            even_blend: base_even,
        }
    }

    #[inline]
    fn eval_raw(&self, x: f64) -> f64 {
        let shaped = if x >= 0.0 {
            self.pos_ceil * math::tanh(x * self.pos_gain / self.pos_ceil)
        } else {
            self.neg_ceil * math::tanh(x * self.neg_gain / self.neg_ceil)
        };
        let quad = (x * x) / (1.0 + math::abs(x));
        shaped + self.even_blend * 0.25 * math::tanh(quad)
    }

    #[inline]
    fn eval_antiderivative(&self, x: f64) -> f64 {
        let core = if x >= 0.0 {
            let k = self.pos_gain / self.pos_ceil;
            (self.pos_ceil / k) * math::log_cosh(k * x)
        } else {
            let k = self.neg_gain / self.neg_ceil;
            (self.neg_ceil / k) * math::log_cosh(k * x)
        };
        let quad_approx = self.even_blend * 0.08 * x * x * x / (1.0 + 0.5 * x * x);
        core + quad_approx
    }

    #[inline]
    fn eval_centered(&self, x: f64, bias: f64) -> f64 {
        self.eval_raw(x + bias) - self.eval_raw(bias)
    }

    #[inline]
    fn eval_adaa1(&self, x: f64, x_prev: f64, ad_prev: f64, bias: f64) -> (f64, f64) {
        let xb = x + bias;
        let xpb = x_prev + bias;
        let ad_curr = self.eval_antiderivative(xb);
        let delta = xb - xpb;
        let raw = if math::abs(delta) < ADAA_EPS {
            self.eval_raw(0.5 * (xb + xpb))
        } else {
            (ad_curr - ad_prev) / delta
        };
        let quiescent = self.eval_raw(bias);
        (raw - quiescent, ad_curr)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ChannelState {
    prev_driven: f64,
    prev_ad: f64,
    prev_os_in: f64,
    cathode_env: f64,
    sag_env: f64,
    dc_prev_in: f64,
    dc_prev_out: f64,
    miller_state: f64,
    down_lpf_1: f64,
    down_lpf_2: f64,
    smooth_drive: f64,
    smooth_bias: f64,
    smooth_mix: f64,
    smooth_out_gain: f64,
}

impl ChannelState {
    fn new(drive_lin: f64, bias: f64, mix: f64, out_gain_lin: f64) -> Self {
        Self {
            prev_driven: bias,
            prev_ad: 0.0,
            prev_os_in: 0.0,
            cathode_env: 0.0,
            sag_env: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            miller_state: 0.0,
            down_lpf_1: 0.0,
            down_lpf_2: 0.0,
            smooth_drive: drive_lin,
            smooth_bias: bias,
            smooth_mix: mix,
            smooth_out_gain: out_gain_lin,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeTelemetry {
    pub peak_input: f64,
    pub peak_output: f64,
    pub dc_residual: f64,
    pub max_cathode_shift: f64,
    pub min_plate_headroom: f64,
    pub saturated_samples: u64,
    pub sanitized_samples: u64,
    pub processed_samples: u64,
    pub state_checksum: u64,
}

impl TriodeTelemetry {
    fn empty() -> Self {
        Self {
            peak_input: 0.0,
            peak_output: 0.0,
            dc_residual: 0.0,
            max_cathode_shift: 0.0,
            min_plate_headroom: 1.0,
            saturated_samples: 0,
            sanitized_samples: 0,
            processed_samples: 0,
            state_checksum: math::fnv1a_init(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicReport {
    pub probe_freq_hz: f64,
    pub fundamental_db: f64,
    pub h2_db: f64,
    pub h3_db: f64,
    pub h4_db: f64,
    pub h5_db: f64,
    pub thd_percent: f64,
    pub even_to_odd_ratio: f64,
    pub dc_offset: f64,
}

pub struct AsymmetricBiasTriodeDsp {
    config: TriodeConfig,
    shaper: ShaperCoeffs,
    channels: [ChannelState; MAX_CHANNELS],
    dc_coeff: f64,
    miller_coeff: f64,
    cathode_coeff: f64,
    sag_attack_coeff: f64,
    sag_release_coeff: f64,
    smooth_coeff: f64,
    target_drive_lin: f64,
    target_out_gain_lin: f64,
    telemetry: TriodeTelemetry,
}

impl AsymmetricBiasTriodeDsp {
    pub fn new(config: TriodeConfig) -> Result<Self, TriodeError> {
        config.validate()?;
        let shaper = ShaperCoeffs::from_config(&config);
        let drive_lin = math::db_to_lin(config.drive_db);
        let out_gain_lin = math::db_to_lin(config.output_gain_db);
        let initial_state = ChannelState::new(drive_lin, config.dc_bias, config.mix, out_gain_lin);
        let mut dsp = Self {
            config,
            shaper,
            channels: [initial_state; MAX_CHANNELS],
            dc_coeff: 0.995,
            miller_coeff: 0.5,
            cathode_coeff: 0.01,
            sag_attack_coeff: 0.05,
            sag_release_coeff: 0.005,
            smooth_coeff: 0.01,
            target_drive_lin: drive_lin,
            target_out_gain_lin: out_gain_lin,
            telemetry: TriodeTelemetry::empty(),
        };
        dsp.recompute_coeffs();
        dsp.reset();
        Ok(dsp)
    }

    pub fn config(&self) -> &TriodeConfig {
        &self.config
    }

    pub fn telemetry(&self) -> TriodeTelemetry {
        let mut snap = self.telemetry;
        snap.state_checksum = self.compute_state_checksum();
        snap
    }

    pub fn set_config(&mut self, config: TriodeConfig) -> Result<(), TriodeError> {
        config.validate()?;
        self.config = config;
        self.shaper = ShaperCoeffs::from_config(&config);
        self.target_drive_lin = math::db_to_lin(config.drive_db);
        self.target_out_gain_lin = math::db_to_lin(config.output_gain_db);
        self.recompute_coeffs();
        Ok(())
    }

    pub fn reset(&mut self) {
        let init = ChannelState::new(
            self.target_drive_lin,
            self.config.dc_bias,
            self.config.mix,
            self.target_out_gain_lin,
        );
        let ad0 = self
            .shaper
            .eval_antiderivative(self.config.dc_bias + self.shaper.class_bias_extra);
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            self.channels[ch] = init;
            self.channels[ch].prev_driven = self.config.dc_bias + self.shaper.class_bias_extra;
            self.channels[ch].prev_ad = ad0;
            ch += 1;
        }
        self.telemetry = TriodeTelemetry::empty();
        self.telemetry.state_checksum = self.compute_state_checksum();
    }

    pub fn process_sample(&mut self, channel: usize, input: f64) -> Result<f64, TriodeError> {
        if channel >= MAX_CHANNELS {
            return Err(TriodeError::InvalidChannelCount);
        }
        Ok(self.process_sample_inner(channel, input))
    }

    pub fn process_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), TriodeError> {
        if left.len() != right.len() {
            return Err(TriodeError::InvalidBlockLayout);
        }
        let mut i = 0;
        while i < left.len() {
            left[i] = self.process_sample_inner(0, left[i]);
            right[i] = self.process_sample_inner(1, right[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        buffer: &mut [f64],
        channels: usize,
    ) -> Result<(), TriodeError> {
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(TriodeError::InvalidChannelCount);
        }
        if !buffer.len().is_multiple_of(channels) {
            return Err(TriodeError::InvalidBlockLayout);
        }
        let frames = buffer.len() / channels;
        let mut f = 0;
        while f < frames {
            let base = f * channels;
            let mut ch = 0;
            while ch < channels {
                buffer[base + ch] = self.process_sample_inner(ch, buffer[base + ch]);
                ch += 1;
            }
            f += 1;
        }
        Ok(())
    }

    pub fn analyze_harmonic_profile(
        &self,
        probe_freq_hz: f64,
        amplitude: f64,
        settle_samples: usize,
        measure_samples: usize,
    ) -> Result<HarmonicReport, TriodeError> {
        if !probe_freq_hz.is_finite()
            || probe_freq_hz < 20.0
            || probe_freq_hz >= self.config.sample_rate * 0.25
        {
            return Err(TriodeError::InvalidProbeFrequency);
        }
        if !amplitude.is_finite() || amplitude <= 0.0 || amplitude > 2.0 {
            return Err(TriodeError::InvalidDrive);
        }
        if measure_samples < 64 {
            return Err(TriodeError::InvalidBlockLayout);
        }
        let mut probe_dsp = Self::new(self.config)?;
        let omega = math::two_pi() * probe_freq_hz / self.config.sample_rate;
        let mut n = 0;
        while n < settle_samples {
            let s = amplitude * math::sin(omega * (n as f64));
            let _ = probe_dsp.process_sample_inner(0, s);
            n += 1;
        }
        let mut dc_sum = 0.0;
        let mut re = [0.0_f64; 5];
        let mut im = [0.0_f64; 5];
        let mut k = 0;
        while k < measure_samples {
            let idx = (settle_samples + k) as f64;
            let s = amplitude * math::sin(omega * idx);
            let y = probe_dsp.process_sample_inner(0, s);
            dc_sum += y;
            let phase = omega * idx;
            let mut h = 0;
            while h < 5 {
                let hp = phase * ((h + 1) as f64);
                re[h] += y * math::cos(hp);
                im[h] += y * math::sin(hp);
                h += 1;
            }
            k += 1;
        }
        let inv_n = 2.0 / (measure_samples as f64);
        let mut mag = [0.0_f64; 5];
        let mut h = 0;
        while h < 5 {
            let rr = re[h] * inv_n;
            let ii = im[h] * inv_n;
            mag[h] = math::sqrt(rr * rr + ii * ii);
            h += 1;
        }
        let fund = math::max(mag[0], 1.0e-12);
        let even_sq = mag[1] * mag[1] + mag[3] * mag[3];
        let odd_sq = mag[2] * mag[2] + mag[4] * mag[4];
        let thd = math::sqrt(even_sq + odd_sq) / fund * 100.0;
        let even_to_odd = math::sqrt(even_sq) / math::max(math::sqrt(odd_sq), 1.0e-12);
        Ok(HarmonicReport {
            probe_freq_hz,
            fundamental_db: math::lin_to_db(mag[0]),
            h2_db: math::lin_to_db(mag[1]),
            h3_db: math::lin_to_db(mag[2]),
            h4_db: math::lin_to_db(mag[3]),
            h5_db: math::lin_to_db(mag[4]),
            thd_percent: thd,
            even_to_odd_ratio: even_to_odd,
            dc_offset: dc_sum / (measure_samples as f64),
        })
    }

    pub fn compute_state_checksum(&self) -> u64 {
        let mut h = self.config.checksum_fnv1a64();
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            let s = &self.channels[ch];
            h = math::fnv1a_f64(h, s.prev_driven);
            h = math::fnv1a_f64(h, s.cathode_env);
            h = math::fnv1a_f64(h, s.sag_env);
            h = math::fnv1a_f64(h, s.dc_prev_out);
            h = math::fnv1a_f64(h, s.miller_state);
            ch += 1;
        }
        h = math::fnv1a_u64(h, self.telemetry.processed_samples);
        h = math::fnv1a_u64(h, self.telemetry.saturated_samples);
        h = math::fnv1a_u64(h, self.telemetry.sanitized_samples);
        h
    }

    fn recompute_coeffs(&mut self) {
        let sr = self.config.sample_rate;
        let dc_omega = math::two_pi() * self.config.dc_blocker_hz / sr;
        self.dc_coeff = math::clamp(1.0 - dc_omega, 0.90, 0.9999);
        let miller_omega = math::two_pi() * self.config.miller_cutoff_hz / sr;
        self.miller_coeff = math::clamp(1.0 - math::exp(-miller_omega), 0.01, 0.999);
        self.cathode_coeff = 1.0 - math::exp(-1.0 / (self.config.cathode_tau_ms * 0.001 * sr));
        self.sag_attack_coeff = 1.0 - math::exp(-1.0 / (self.config.sag_attack_ms * 0.001 * sr));
        self.sag_release_coeff = 1.0 - math::exp(-1.0 / (self.config.sag_release_ms * 0.001 * sr));
        self.smooth_coeff = 1.0 - math::exp(-1.0 / (0.002 * sr));
    }

    #[inline]
    fn shape_single(shaper: &ShaperCoeffs, driven: f64, bias: f64, headroom: f64) -> f64 {
        let scaled = driven / math::max(headroom, 0.25);
        shaper.eval_centered(scaled, bias) * headroom
    }

    fn process_sample_inner(&mut self, channel: usize, raw_in: f64) -> f64 {
        let (dry, was_bad) = math::sanitize(raw_in, 0.0);
        if was_bad {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
        }
        let abs_dry = math::abs(dry);
        if abs_dry > self.telemetry.peak_input {
            self.telemetry.peak_input = abs_dry;
        }
        let sc = self.smooth_coeff;
        let target_drive = self.target_drive_lin;
        let target_bias = self.config.dc_bias;
        let target_mix = self.config.mix;
        let target_out = self.target_out_gain_lin;
        let shaper = self.shaper;
        let antialias = self.config.antialias;
        let cathode_drift = self.config.cathode_drift;
        let cathode_coeff = self.cathode_coeff;
        let plate_sag = self.config.plate_sag;
        let sag_att = self.sag_attack_coeff;
        let sag_rel = self.sag_release_coeff;
        let enable_dc = self.config.enable_dc_blocker;
        let dc_coeff = self.dc_coeff;
        let enable_miller = self.config.enable_miller_filter;
        let miller_coeff = self.miller_coeff;

        let st = &mut self.channels[channel];
        st.smooth_drive += (target_drive - st.smooth_drive) * sc;
        st.smooth_bias += (target_bias - st.smooth_bias) * sc;
        st.smooth_mix += (target_mix - st.smooth_mix) * sc;
        st.smooth_out_gain += (target_out - st.smooth_out_gain) * sc;

        let driven = dry * st.smooth_drive;
        let pos_rect = if driven > 0.0 { driven } else { 0.0 };
        st.cathode_env =
            math::flush_denormal(st.cathode_env + (pos_rect - st.cathode_env) * cathode_coeff);
        let eff_bias = math::clamp(
            st.smooth_bias + shaper.class_bias_extra + st.cathode_env * cathode_drift * 0.35,
            -0.95,
            0.95,
        );
        let env_abs = math::abs(driven);
        let sag_c = if env_abs > st.sag_env {
            sag_att
        } else {
            sag_rel
        };
        st.sag_env = math::flush_denormal(st.sag_env + (env_abs - st.sag_env) * sag_c);
        let sag_drop = math::clamp(st.sag_env * plate_sag * 0.45, 0.0, 0.72);
        let headroom = 1.0 - sag_drop;

        let shaped = match antialias {
            AntialiasMode::Direct => Self::shape_single(&shaper, driven, eff_bias, headroom),
            AntialiasMode::Adaa1 => {
                let scaled = driven / math::max(headroom, 0.25);
                let (y, ad_new) = shaper.eval_adaa1(scaled, st.prev_driven, st.prev_ad, eff_bias);
                st.prev_driven = scaled + eff_bias;
                st.prev_ad = ad_new;
                y * headroom
            }
            AntialiasMode::Oversampled2x => {
                let mid = 0.5 * (st.prev_os_in + driven);
                st.prev_os_in = driven;
                let y0 = Self::shape_single(&shaper, mid, eff_bias, headroom);
                let y1 = Self::shape_single(&shaper, driven, eff_bias, headroom);
                st.down_lpf_1 = math::flush_denormal(0.5 * (st.down_lpf_1 + y0));
                let mixed = 0.5 * (st.down_lpf_1 + y1);
                st.down_lpf_1 = y1;
                mixed
            }
            AntialiasMode::Oversampled4x => {
                let x0 = st.prev_os_in + 0.25 * (driven - st.prev_os_in);
                let x1 = st.prev_os_in + 0.50 * (driven - st.prev_os_in);
                let x2 = st.prev_os_in + 0.75 * (driven - st.prev_os_in);
                st.prev_os_in = driven;
                let y0 = Self::shape_single(&shaper, x0, eff_bias, headroom);
                let y1 = Self::shape_single(&shaper, x1, eff_bias, headroom);
                let y2 = Self::shape_single(&shaper, x2, eff_bias, headroom);
                let y3 = Self::shape_single(&shaper, driven, eff_bias, headroom);
                let p0 = 0.5 * (y0 + y1);
                let p1 = 0.5 * (y2 + y3);
                st.down_lpf_1 = math::flush_denormal(0.5 * (st.down_lpf_1 + p0));
                st.down_lpf_2 = math::flush_denormal(0.5 * (st.down_lpf_2 + p1));
                0.5 * (st.down_lpf_1 + st.down_lpf_2)
            }
        };

        let mut wet = if enable_dc {
            let y = shaped - st.dc_prev_in + dc_coeff * st.dc_prev_out;
            st.dc_prev_in = shaped;
            st.dc_prev_out = math::flush_denormal(y);
            st.dc_prev_out
        } else {
            shaped
        };

        if enable_miller {
            st.miller_state =
                math::flush_denormal(st.miller_state + (wet - st.miller_state) * miller_coeff);
            wet = st.miller_state;
        }

        let blended = dry * (1.0 - st.smooth_mix) + wet * st.smooth_mix;
        let out_raw = blended * st.smooth_out_gain;
        let out = math::clamp(
            math::flush_denormal(out_raw),
            -SAFETY_CEILING,
            SAFETY_CEILING,
        );
        let shift = math::abs(st.cathode_env * cathode_drift * 0.35);
        let abs_out = math::abs(out);
        let saturated = math::abs(driven) > 0.75 * headroom;

        if shift > self.telemetry.max_cathode_shift {
            self.telemetry.max_cathode_shift = shift;
        }
        if headroom < self.telemetry.min_plate_headroom {
            self.telemetry.min_plate_headroom = headroom;
        }
        if abs_out > self.telemetry.peak_output {
            self.telemetry.peak_output = abs_out;
        }
        if saturated {
            self.telemetry.saturated_samples = self.telemetry.saturated_samples.saturating_add(1);
        }
        self.telemetry.dc_residual = math::flush_denormal(
            self.telemetry.dc_residual + (out - self.telemetry.dc_residual) * 0.002,
        );
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);
        out
    }
}

#[cfg(test)]
mod tests;
