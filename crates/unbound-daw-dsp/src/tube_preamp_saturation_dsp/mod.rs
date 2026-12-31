use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE_DB: f32 = -12.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_INPUT_GAIN_DB: f32 = -24.0;
const MAX_INPUT_GAIN_DB: f32 = 24.0;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const MAX_OUTPUT_TRIM_DB: f32 = 24.0;
const MIN_BIAS: f32 = -0.8;
const MAX_BIAS: f32 = 0.8;
const MIN_SAG_RELEASE_MS: f32 = 5.0;
const MAX_SAG_RELEASE_MS: f32 = 500.0;
const MIN_COUPLING_HP_HZ: f32 = 5.0;
const MAX_COUPLING_HP_HZ: f32 = 500.0;
const MIN_TRANSFORMER_LP_HZ: f32 = 1_000.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const SAFETY_CEILING: f64 = 4.0;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_F64: f64 = core::f64::consts::LN_10;
const INV_LN2_F64: f64 = core::f64::consts::LOG2_E;
const SQRT2_F64: f64 = core::f64::consts::SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TubePreampError {
    InvalidSampleRate,
    InvalidInputGainDb,
    InvalidDriveDb,
    InvalidBias,
    InvalidWarmth,
    InvalidSagAmount,
    InvalidSagReleaseMs,
    InvalidCouplingHpHz,
    InvalidTransformerLpHz,
    InvalidMix,
    InvalidOutputTrimDb,
    NonFiniteSample,
    StereoLengthMismatch,
}

impl TubePreampError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 Hz 至 384000 Hz 范围内",
            Self::InvalidInputGainDb => "输入增益必须为有限数值且处于 -24 dB 至 +24 dB 范围内",
            Self::InvalidDriveDb => "驱动增益必须为有限数值且处于 -12 dB 至 +36 dB 范围内",
            Self::InvalidBias => "偏置参数必须为有限数值且处于 -0.8 至 +0.8 范围内",
            Self::InvalidWarmth => "温暖度参数必须为有限数值且处于 0.0 至 1.0 范围内",
            Self::InvalidSagAmount => "电源下陷系数必须为有限数值且处于 0.0 至 1.0 范围内",
            Self::InvalidSagReleaseMs => {
                "电源下陷恢复时间必须为有限数值且处于 5.0 ms 至 500.0 ms 范围内"
            }
            Self::InvalidCouplingHpHz => {
                "耦合高通截止频率必须为有限数值且处于 5.0 Hz 至 500.0 Hz 范围内"
            }
            Self::InvalidTransformerLpHz => "变压器低通截止频率必须为有限数值且低于奈奎斯特频率",
            Self::InvalidMix => "干湿混合比例必须为有限数值且处于 0.0 至 1.0 范围内",
            Self::InvalidOutputTrimDb => "输出微调必须为有限数值且处于 -24 dB 至 +24 dB 范围内",
            Self::NonFiniteSample => "输入音频采样包含非有限数值（NaN 或 Inf）",
            Self::StereoLengthMismatch => "立体声左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for TubePreampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for TubePreampError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TubeTopology {
    #[default]
    Triode12Ax7,
    Triode12Au7,
    PentodeEf86,
    ClassATransformer,
}

impl TubeTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Triode12Ax7 => "12AX7 三极管级",
            Self::Triode12Au7 => "12AU7 低增益三极管",
            Self::PentodeEf86 => "EF86 五极管级",
            Self::ClassATransformer => "甲类耦合变压器级",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OversamplingFactor {
    X1,
    #[default]
    X2,
    X4,
}

impl OversamplingFactor {
    pub fn factor(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::X1 => "1 倍直通",
            Self::X2 => "2 倍过采样",
            Self::X4 => "4 倍过采样",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TubePreampConfig {
    pub sample_rate_hz: f32,
    pub topology: TubeTopology,
    pub oversampling: OversamplingFactor,
    pub input_gain_db: f32,
    pub drive_db: f32,
    pub bias: f32,
    pub warmth: f32,
    pub sag_amount: f32,
    pub sag_release_ms: f32,
    pub coupling_hp_hz: f32,
    pub transformer_lp_hz: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub dc_block_enabled: bool,
    pub auto_gain_compensation: bool,
}

impl Default for TubePreampConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            topology: TubeTopology::Triode12Ax7,
            oversampling: OversamplingFactor::X2,
            input_gain_db: 0.0,
            drive_db: 6.0,
            bias: 0.15,
            warmth: 0.35,
            sag_amount: 0.25,
            sag_release_ms: 85.0,
            coupling_hp_hz: 20.0,
            transformer_lp_hz: 18_000.0,
            mix: 1.0,
            output_trim_db: 0.0,
            dc_block_enabled: true,
            auto_gain_compensation: true,
        }
    }
}

impl TubePreampConfig {
    pub fn validate(&self) -> Result<(), TubePreampError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TubePreampError::InvalidSampleRate);
        }
        if !self.input_gain_db.is_finite()
            || self.input_gain_db < MIN_INPUT_GAIN_DB
            || self.input_gain_db > MAX_INPUT_GAIN_DB
        {
            return Err(TubePreampError::InvalidInputGainDb);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(TubePreampError::InvalidDriveDb);
        }
        if !self.bias.is_finite() || self.bias < MIN_BIAS || self.bias > MAX_BIAS {
            return Err(TubePreampError::InvalidBias);
        }
        if !self.warmth.is_finite() || self.warmth < 0.0 || self.warmth > 1.0 {
            return Err(TubePreampError::InvalidWarmth);
        }
        if !self.sag_amount.is_finite() || self.sag_amount < 0.0 || self.sag_amount > 1.0 {
            return Err(TubePreampError::InvalidSagAmount);
        }
        if !self.sag_release_ms.is_finite()
            || self.sag_release_ms < MIN_SAG_RELEASE_MS
            || self.sag_release_ms > MAX_SAG_RELEASE_MS
        {
            return Err(TubePreampError::InvalidSagReleaseMs);
        }
        if !self.coupling_hp_hz.is_finite()
            || self.coupling_hp_hz < MIN_COUPLING_HP_HZ
            || self.coupling_hp_hz > MAX_COUPLING_HP_HZ
            || self.coupling_hp_hz >= self.sample_rate_hz * 0.45
        {
            return Err(TubePreampError::InvalidCouplingHpHz);
        }
        let max_lp = self.sample_rate_hz * 0.49;
        if !self.transformer_lp_hz.is_finite()
            || self.transformer_lp_hz < MIN_TRANSFORMER_LP_HZ
            || self.transformer_lp_hz > max_lp
        {
            return Err(TubePreampError::InvalidTransformerLpHz);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TubePreampError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(TubePreampError::InvalidOutputTrimDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TubePreampTelemetry {
    pub input_peak_lin: f32,
    pub output_peak_lin: f32,
    pub input_rms_lin: f32,
    pub output_rms_lin: f32,
    pub sag_reduction_db: f32,
    pub dc_offset_removed: f32,
    pub harmonic_drive_ratio: f32,
    pub processed_samples: u64,
    pub clipped_guard_count: u64,
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            f64::INFINITY
        } else {
            0.0
        };
    }
    let clamped = clamp_f64(x, -88.0, 88.0);
    let kf = clamped * INV_LN2_F64;
    let k = if kf >= 0.0 {
        (kf + 0.5) as i64
    } else {
        (kf - 0.5) as i64
    };
    let r = clamped - (k as f64) * LN2_F64;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r3 * r3;
    let p = 1.0 + r + r2 * 0.5 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0;
    let shift = ((k + 1023) as u64) << 52;
    p * f64::from_bits(shift)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -80.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7FF) as i64 - 1023;
    let mant_bits = (bits & 0x000F_FFFF_FFFF_FFFF) | 0x3FF0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp_raw;
    if m > SQRT2_F64 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let series = t
        * (2.0
            + t2 * (2.0 / 3.0
                + t2 * (2.0 / 5.0 + t2 * (2.0 / 7.0 + t2 * (2.0 / 9.0 + t2 * (2.0 / 11.0))))));
    series + (e as f64) * LN2_F64
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1FF8_0000_0000_0000);
    let mut i = 0;
    while i < 4 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn sin_f64(x: f64) -> f64 {
    let mut r = x;
    if abs_f64(r) > TAU_F64 {
        let turns = (r / TAU_F64) as i64;
        r -= (turns as f64) * TAU_F64;
    }
    if r > PI_F64 {
        r -= TAU_F64;
    } else if r < -PI_F64 {
        r += TAU_F64;
    }
    let r2 = r * r;
    r * (1.0
        + r2 * (-1.0 / 6.0
            + r2 * (1.0 / 120.0
                + r2 * (-1.0 / 5040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))))
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + 0.5 * PI_F64)
}

#[inline]
fn tanh_f64(x: f64) -> f64 {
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
fn db_to_lin(db: f64) -> f64 {
    exp_f64(db * (LN10_F64 / 20.0))
}

#[inline]
fn lin_to_db(lin: f64) -> f64 {
    let safe = if lin < 1.0e-12 { 1.0e-12 } else { lin };
    20.0 * ln_f64(safe) / LN10_F64
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate_hz: f64, time_ms: f64) -> Self {
        let tau = (time_ms * 0.001) * sample_rate_hz;
        let coeff = if tau > 1.0 { exp_f64(-1.0 / tau) } else { 0.0 };
        Self {
            current: initial,
            coeff,
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f64, time_ms: f64) {
        let tau = (time_ms * 0.001) * sample_rate_hz;
        self.coeff = if tau > 1.0 { exp_f64(-1.0 / tau) } else { 0.0 };
    }

    fn reset(&mut self, value: f64) {
        self.current = value;
    }

    #[inline]
    fn next(&mut self, target: f64) -> f64 {
        self.current = flush_denormal(target + self.coeff * (self.current - target));
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHp {
    coeff: f64,
    x1: f64,
    y1: f64,
}

impl OnePoleHp {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            coeff: 0.995,
            x1: 0.0,
            y1: 0.0,
        };
        s.set_cutoff(cutoff_hz, sample_rate_hz);
        s
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let c = clamp_f64(cutoff_hz, 1.0, sample_rate_hz * 0.45);
        self.coeff = exp_f64(-TAU_F64 * c / sample_rate_hz);
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(0.5 * (1.0 + self.coeff) * (x - self.x1) + self.coeff * self.y1);
        self.x1 = x;
        self.y1 = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLp {
    a1: f64,
    b0: f64,
    y1: f64,
}

impl OnePoleLp {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            a1: 0.0,
            b0: 1.0,
            y1: 0.0,
        };
        s.set_cutoff(cutoff_hz, sample_rate_hz);
        s
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let c = clamp_f64(cutoff_hz, 10.0, sample_rate_hz * 0.49);
        let a = exp_f64(-TAU_F64 * c / sample_rate_hz);
        self.a1 = a;
        self.b0 = 1.0 - a;
    }

    fn reset(&mut self) {
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(self.b0 * x + self.a1 * self.y1);
        self.y1 = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadLp {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadLp {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        s.set_cutoff(cutoff_hz, sample_rate_hz);
        s
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let fc = clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.47);
        let w0 = TAU_F64 * fc / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / SQRT2_F64;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        self.b0 = ((1.0 - cos_w0) * 0.5) * inv_a0;
        self.b1 = (1.0 - cos_w0) * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(self.b0 * x + self.z1);
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct SagTracker {
    env: f64,
    attack_coeff: f64,
    release_coeff: f64,
}

impl SagTracker {
    fn new(sample_rate_hz: f64, release_ms: f64) -> Self {
        let mut s = Self {
            env: 0.0,
            attack_coeff: 0.99,
            release_coeff: 0.999,
        };
        s.configure(sample_rate_hz, release_ms);
        s
    }

    fn configure(&mut self, sample_rate_hz: f64, release_ms: f64) {
        let atk_tau = 0.002 * sample_rate_hz;
        let rel_tau = (release_ms * 0.001) * sample_rate_hz;
        self.attack_coeff = if atk_tau > 1.0 {
            exp_f64(-1.0 / atk_tau)
        } else {
            0.0
        };
        self.release_coeff = if rel_tau > 1.0 {
            exp_f64(-1.0 / rel_tau)
        } else {
            0.0
        };
    }

    fn reset(&mut self) {
        self.env = 0.0;
    }

    #[inline]
    fn update(&mut self, rectified_demand: f64) -> f64 {
        let target = clamp_f64(rectified_demand, 0.0, 1.5);
        let c = if target > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env = flush_denormal(target + c * (self.env - target));
        self.env
    }

    #[inline]
    fn rail_gain(&self, sag_amount: f64) -> f64 {
        let reduction = clamp_f64(self.env * sag_amount * 0.48, 0.0, 0.65);
        1.0 - reduction
    }
}

#[inline]
fn shape_tube(
    x: f64,
    topology: TubeTopology,
    bias: f64,
    rail_gain: f64,
    flux_state: &mut f64,
) -> f64 {
    let inv_rail = 1.0 / clamp_f64(rail_gain, 0.35, 1.0);
    let shaped = match topology {
        TubeTopology::Triode12Ax7 => {
            let offset = bias * 0.35;
            let biased = x + offset;
            let raw = if biased >= offset {
                let ref_pos = tanh_f64(offset * 1.18 * inv_rail);
                (tanh_f64(biased * 1.18 * inv_rail) - ref_pos) * rail_gain
            } else {
                let ref_neg = tanh_f64(offset * 0.92 * inv_rail);
                let neg_knee = 1.0 + 0.28 * tanh_f64(abs_f64(x) * inv_rail);
                (tanh_f64(biased * 0.92 * inv_rail) - ref_neg) * neg_knee * rail_gain * 0.92
            };
            raw + 0.11 * raw * raw
        }
        TubeTopology::Triode12Au7 => {
            let offset = bias * 0.22;
            let zero_ref = tanh_f64(offset * 0.78 * inv_rail);
            let base = (tanh_f64((x + offset) * 0.78 * inv_rail) - zero_ref) * rail_gain / 0.78;
            base + 0.055 * base * base
        }
        TubeTopology::PentodeEf86 => {
            let offset = bias * 0.18;
            let u0 = offset * 1.38 * inv_rail;
            let zero_ref = tanh_f64(u0 + 0.22 * u0 * u0 * u0 * 0.18);
            let u = (x + offset) * 1.38 * inv_rail;
            let hard_knee = tanh_f64(u + 0.22 * u * u * u * 0.18) - zero_ref;
            hard_knee * rail_gain * 0.86
        }
        TubeTopology::ClassATransformer => {
            let prev = *flux_state;
            let mag = clamp_f64(x + 0.16 * prev, -12.0, 12.0);
            let sat = tanh_f64(mag * 1.05 * inv_rail) * rail_gain;
            *flux_state = flush_denormal(0.84 * prev + 0.16 * sat);
            sat
        }
    };
    if topology != TubeTopology::ClassATransformer {
        *flux_state = flush_denormal(0.92 * (*flux_state) + 0.08 * shaped);
    }
    clamp_f64(shaped, -SAFETY_CEILING, SAFETY_CEILING)
}

#[derive(Debug, Clone, Copy)]
pub struct TubePreampChannel {
    config: TubePreampConfig,
    coupling_hp: OnePoleHp,
    transformer_lp: OnePoleLp,
    warmth_lp: OnePoleLp,
    dc_blocker: OnePoleHp,
    up_aa: BiquadLp,
    down_aa: BiquadLp,
    bias_env_lp: OnePoleLp,
    sag: SagTracker,
    drive_smoother: OnePoleSmoother,
    input_smoother: OnePoleSmoother,
    output_smoother: OnePoleSmoother,
    bias_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    prev_upsample_in: f64,
    flux_state: f64,
    rms_in_sq: f64,
    rms_out_sq: f64,
    rms_coeff: f64,
    telemetry: TubePreampTelemetry,
}

impl TubePreampChannel {
    pub fn new(config: TubePreampConfig) -> Result<Self, TubePreampError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let os_sr = sr * (config.oversampling.factor() as f64);
        let aa_cutoff = sr * 0.44;
        let rms_tau = 0.05 * sr;
        let rms_coeff = if rms_tau > 1.0 {
            exp_f64(-1.0 / rms_tau)
        } else {
            0.0
        };
        Ok(Self {
            config,
            coupling_hp: OnePoleHp::new(config.coupling_hp_hz as f64, sr),
            transformer_lp: OnePoleLp::new(config.transformer_lp_hz as f64, sr),
            warmth_lp: OnePoleLp::new(320.0, sr),
            dc_blocker: OnePoleHp::new(10.0, sr),
            up_aa: BiquadLp::new(aa_cutoff, os_sr),
            down_aa: BiquadLp::new(aa_cutoff, os_sr),
            bias_env_lp: OnePoleLp::new(18.0, sr),
            sag: SagTracker::new(sr, config.sag_release_ms as f64),
            drive_smoother: OnePoleSmoother::new(config.drive_db as f64, sr, 8.0),
            input_smoother: OnePoleSmoother::new(config.input_gain_db as f64, sr, 6.0),
            output_smoother: OnePoleSmoother::new(config.output_trim_db as f64, sr, 6.0),
            bias_smoother: OnePoleSmoother::new(config.bias as f64, sr, 10.0),
            mix_smoother: OnePoleSmoother::new(config.mix as f64, sr, 6.0),
            prev_upsample_in: 0.0,
            flux_state: 0.0,
            rms_in_sq: 0.0,
            rms_out_sq: 0.0,
            rms_coeff,
            telemetry: TubePreampTelemetry::default(),
        })
    }

    pub fn config(&self) -> &TubePreampConfig {
        &self.config
    }

    pub fn telemetry(&self) -> TubePreampTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.rms_in_sq = 0.0;
        self.rms_out_sq = 0.0;
        self.telemetry = TubePreampTelemetry::default();
    }

    pub fn set_config(&mut self, config: TubePreampConfig) -> Result<(), TubePreampError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let os_sr = sr * (config.oversampling.factor() as f64);
        let aa_cutoff = sr * 0.44;
        let rms_tau = 0.05 * sr;
        self.rms_coeff = if rms_tau > 1.0 {
            exp_f64(-1.0 / rms_tau)
        } else {
            0.0
        };
        self.coupling_hp
            .set_cutoff(config.coupling_hp_hz as f64, sr);
        self.transformer_lp
            .set_cutoff(config.transformer_lp_hz as f64, sr);
        self.warmth_lp.set_cutoff(320.0, sr);
        self.dc_blocker.set_cutoff(10.0, sr);
        self.up_aa.set_cutoff(aa_cutoff, os_sr);
        self.down_aa.set_cutoff(aa_cutoff, os_sr);
        self.bias_env_lp.set_cutoff(18.0, sr);
        self.sag.configure(sr, config.sag_release_ms as f64);
        self.drive_smoother.set_sample_rate(sr, 8.0);
        self.input_smoother.set_sample_rate(sr, 6.0);
        self.output_smoother.set_sample_rate(sr, 6.0);
        self.bias_smoother.set_sample_rate(sr, 10.0);
        self.mix_smoother.set_sample_rate(sr, 6.0);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.coupling_hp.reset();
        self.transformer_lp.reset();
        self.warmth_lp.reset();
        self.dc_blocker.reset();
        self.up_aa.reset();
        self.down_aa.reset();
        self.bias_env_lp.reset();
        self.sag.reset();
        self.drive_smoother.reset(self.config.drive_db as f64);
        self.input_smoother.reset(self.config.input_gain_db as f64);
        self.output_smoother
            .reset(self.config.output_trim_db as f64);
        self.bias_smoother.reset(self.config.bias as f64);
        self.mix_smoother.reset(self.config.mix as f64);
        self.prev_upsample_in = 0.0;
        self.flux_state = 0.0;
        self.rms_in_sq = 0.0;
        self.rms_out_sq = 0.0;
        self.telemetry = TubePreampTelemetry::default();
    }

    fn process_sample_with_rail(
        &mut self,
        input: f32,
        external_rail_gain: Option<f64>,
    ) -> Result<f32, TubePreampError> {
        if !input.is_finite() {
            return Err(TubePreampError::NonFiniteSample);
        }
        let dry = input as f64;
        let in_gain = db_to_lin(self.input_smoother.next(self.config.input_gain_db as f64));
        let drive_db = self.drive_smoother.next(self.config.drive_db as f64);
        let drive_lin = db_to_lin(drive_db);
        let out_trim = db_to_lin(self.output_smoother.next(self.config.output_trim_db as f64));
        let base_bias = self.bias_smoother.next(self.config.bias as f64);
        let mix = self.mix_smoother.next(self.config.mix as f64);

        let coupled = self.coupling_hp.process(dry * in_gain);
        let driven = coupled * drive_lin;

        let demand = abs_f64(driven) * 0.65;
        let internal_env = self.sag.update(demand);
        let rail_gain =
            external_rail_gain.unwrap_or_else(|| self.sag.rail_gain(self.config.sag_amount as f64));

        let bias_shift = self.bias_env_lp.process(abs_f64(driven)) * 0.06;
        let eff_bias = clamp_f64(base_bias - bias_shift, -0.95, 0.95);

        let os = self.config.oversampling.factor();
        let mut wet_sum = 0.0;
        let mut step = 1;
        while step <= os {
            let frac = (step as f64) / (os as f64);
            let interp = self.prev_upsample_in + (driven - self.prev_upsample_in) * frac;
            let pre = if os > 1 {
                self.up_aa.process(interp)
            } else {
                interp
            };
            let shaped = shape_tube(
                pre,
                self.config.topology,
                eff_bias,
                rail_gain,
                &mut self.flux_state,
            );
            let post = if os > 1 {
                self.down_aa.process(shaped)
            } else {
                shaped
            };
            wet_sum = post;
            step += 1;
        }
        self.prev_upsample_in = driven;

        let auto_comp = if self.config.auto_gain_compensation {
            let comp_db = -drive_db * 0.62;
            clamp_f64(db_to_lin(comp_db), 0.12, 4.0)
        } else {
            1.0
        };
        let mut wet = wet_sum * auto_comp;

        let low = self.warmth_lp.process(wet);
        wet += low * (self.config.warmth as f64) * 0.35;

        wet = self.transformer_lp.process(wet);

        let before_dc = wet;
        if self.config.dc_block_enabled {
            wet = self.dc_blocker.process(wet);
        }
        let dc_removed = abs_f64(before_dc - wet);

        let mut out = (dry * (1.0 - mix) + wet * mix) * out_trim;
        if abs_f64(out) > SAFETY_CEILING {
            out = clamp_f64(out, -SAFETY_CEILING, SAFETY_CEILING);
            self.telemetry.clipped_guard_count =
                self.telemetry.clipped_guard_count.saturating_add(1);
        }
        out = flush_denormal(out);

        let in_abs = abs_f64(dry) as f32;
        let out_abs = abs_f64(out) as f32;
        if in_abs > self.telemetry.input_peak_lin {
            self.telemetry.input_peak_lin = in_abs;
        }
        if out_abs > self.telemetry.output_peak_lin {
            self.telemetry.output_peak_lin = out_abs;
        }
        self.rms_in_sq = flush_denormal(dry * dry + self.rms_coeff * (self.rms_in_sq - dry * dry));
        self.rms_out_sq =
            flush_denormal(out * out + self.rms_coeff * (self.rms_out_sq - out * out));
        self.telemetry.input_rms_lin = sqrt_f64(self.rms_in_sq) as f32;
        self.telemetry.output_rms_lin = sqrt_f64(self.rms_out_sq) as f32;
        let sag_db = -lin_to_db(rail_gain);
        self.telemetry.sag_reduction_db = if sag_db > 0.0 { sag_db as f32 } else { 0.0 };
        self.telemetry.dc_offset_removed = dc_removed as f32;
        let sat_ratio = clamp_f64(
            abs_f64(internal_env) * 0.7 + abs_f64(driven) * 0.25,
            0.0,
            1.0,
        );
        self.telemetry.harmonic_drive_ratio = sat_ratio as f32;
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);

        Ok(out as f32)
    }

    pub fn process_sample(&mut self, input: f32) -> Result<f32, TubePreampError> {
        self.process_sample_with_rail(input, None)
    }

    pub fn process_block(&mut self, samples: &mut [f32]) -> Result<(), TubePreampError> {
        for s in samples.iter_mut() {
            *s = self.process_sample(*s)?;
        }
        Ok(())
    }

    pub fn process_buffer(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), TubePreampError> {
        if input.len() != output.len() {
            return Err(TubePreampError::StereoLengthMismatch);
        }
        for (inp, out) in input.iter().zip(output.iter_mut()) {
            *out = self.process_sample(*inp)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TubePreampStereo {
    left: TubePreampChannel,
    right: TubePreampChannel,
    shared_sag: SagTracker,
    last_shared_rail_gain: f64,
}

impl TubePreampStereo {
    pub fn new(config: TubePreampConfig) -> Result<Self, TubePreampError> {
        let left = TubePreampChannel::new(config)?;
        let right = TubePreampChannel::new(config)?;
        let shared_sag =
            SagTracker::new(config.sample_rate_hz as f64, config.sag_release_ms as f64);
        Ok(Self {
            left,
            right,
            shared_sag,
            last_shared_rail_gain: 1.0,
        })
    }

    pub fn config(&self) -> &TubePreampConfig {
        self.left.config()
    }

    pub fn set_config(&mut self, config: TubePreampConfig) -> Result<(), TubePreampError> {
        self.left.set_config(config)?;
        self.right.set_config(config)?;
        self.shared_sag
            .configure(config.sample_rate_hz as f64, config.sag_release_ms as f64);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.shared_sag.reset();
        self.last_shared_rail_gain = 1.0;
    }

    pub fn telemetry_left(&self) -> TubePreampTelemetry {
        self.left.telemetry()
    }

    pub fn telemetry_right(&self) -> TubePreampTelemetry {
        self.right.telemetry()
    }

    pub fn linked_sag_reduction_db(&self) -> f32 {
        let db = -lin_to_db(self.last_shared_rail_gain);
        if db > 0.0 { db as f32 } else { 0.0 }
    }

    pub fn process_frame(
        &mut self,
        left_in: f32,
        right_in: f32,
    ) -> Result<(f32, f32), TubePreampError> {
        if !left_in.is_finite() || !right_in.is_finite() {
            return Err(TubePreampError::NonFiniteSample);
        }
        let drive_lin =
            db_to_lin((self.left.config.input_gain_db + self.left.config.drive_db) as f64);
        let l_abs = abs_f64(left_in as f64) * drive_lin;
        let r_abs = abs_f64(right_in as f64) * drive_lin;
        let demand = (if l_abs > r_abs { l_abs } else { r_abs }) * 0.65;
        self.shared_sag.update(demand);
        let rail = self
            .shared_sag
            .rail_gain(self.left.config.sag_amount as f64);
        self.last_shared_rail_gain = rail;
        let out_l = self.left.process_sample_with_rail(left_in, Some(rail))?;
        let out_r = self.right.process_sample_with_rail(right_in, Some(rail))?;
        Ok((out_l, out_r))
    }

    pub fn process_stereo_blocks(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TubePreampError> {
        if left.len() != right.len() {
            return Err(TubePreampError::StereoLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_frame(*l, *r)?;
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), TubePreampError> {
        if interleaved.len() % 2 != 0 {
            return Err(TubePreampError::StereoLengthMismatch);
        }
        let frames = interleaved.len() / 2;
        let mut i = 0;
        while i < frames {
            let idx = i * 2;
            let (ol, or) = self.process_frame(interleaved[idx], interleaved[idx + 1])?;
            interleaved[idx] = ol;
            interleaved[idx + 1] = or;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
