#![cfg_attr(not(test), no_std)]

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const EPS_LINEAR: f64 = 1.0e-12;
const DB_FLOOR: f64 = -120.0;
const MAX_DELAY_SAMPLES: f64 = 256.0;
const MAX_LOOKAHEAD_SAMPLES: usize = 128;
const DELAY_BUF_LEN: usize = 512;
const CORR_WIN_LEN: usize = 128;
const CORR_MAX_LAG: usize = 32;

fn clamp_f64(value: f64, lo: f64, hi: f64) -> f64 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

fn sanitize_f64(value: f64) -> f64 {
    if value.is_finite() {
        if value.abs() < 1.0e-24 { 0.0 } else { value }
    } else {
        0.0
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = if x >= 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 24 {
        let next = 0.5 * (g + x / g);
        if (next - g).abs() <= next * 1.0e-15 {
            return next;
        }
        g = next;
        i += 1;
    }
    g
}

fn round_f64(v: f64) -> f64 {
    if v >= 0.0 {
        (v + 0.5) as i64 as f64
    } else {
        (v - 0.5) as i64 as f64
    }
}

fn exp_f64(x: f64) -> f64 {
    if x.is_nan() {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = round_f64(x / LN_2);
    let k = k_f as i32;
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 20 {
        term *= r / (n as f64);
        sum += term;
        if term.abs() < 1.0e-16 {
            break;
        }
        n += 1;
    }
    let mut scale = 1.0;
    if k >= 0 {
        let mut i = 0;
        while i < k {
            scale *= 2.0;
            i += 1;
        }
        sum * scale
    } else {
        let mut i = 0;
        while i < -k {
            scale *= 0.5;
            i += 1;
        }
        sum * scale
    }
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let mut v = x;
    let mut k = 0i32;
    while v >= 2.0 {
        v *= 0.5;
        k += 1;
    }
    while v < 0.5 {
        v *= 2.0;
        k -= 1;
    }
    let t = (v - 1.0) / (v + 1.0);
    let t2 = t * t;
    let mut pow = t;
    let mut sum = 0.0;
    let mut n = 1;
    while n <= 25 {
        sum += pow / (n as f64);
        pow *= t2;
        if pow.abs() < 1.0e-16 {
            break;
        }
        n += 2;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut a = angle % TAU;
    if a > PI {
        a -= TAU;
    } else if a < -PI {
        a += TAU;
    }
    let mut flip = 1.0;
    if a > PI * 0.5 {
        a = PI - a;
        flip = -1.0;
    } else if a < -PI * 0.5 {
        a = -PI - a;
        flip = -1.0;
    }
    let a2 = a * a;
    let sin_val = a * (1.0 - a2 / 6.0 * (1.0 - a2 / 20.0 * (1.0 - a2 / 42.0 * (1.0 - a2 / 72.0))));
    let cos_abs = 1.0
        - a2 * 0.5 * (1.0 - a2 / 12.0 * (1.0 - a2 / 30.0 * (1.0 - a2 / 56.0 * (1.0 - a2 / 90.0))));
    (sin_val, cos_abs * flip)
}

fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        1.0
    } else if x < -18.0 {
        -1.0
    } else {
        let e2x = exp_f64(2.0 * x);
        (e2x - 1.0) / (e2x + 1.0)
    }
}

fn db_to_linear(db: f64) -> f64 {
    if db <= DB_FLOOR {
        0.0
    } else {
        pow10_f64(db * 0.05)
    }
}

fn linear_to_db(lin: f64) -> f64 {
    let a = lin.abs();
    if a <= EPS_LINEAR {
        DB_FLOOR
    } else {
        clamp_f64(20.0 * log10_f64(a), DB_FLOOR, 60.0)
    }
}

fn time_ms_to_coeff(ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (ms * 0.001) * sample_rate_hz;
    if samples <= 0.0 {
        0.0
    } else {
        clamp_f64(exp_f64(-1.0 / samples), 0.0, 0.999999)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NyDrumCrushError {
    InvalidSampleRate,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidMakeupDb,
    InvalidDrive,
    InvalidFilterFreqHz,
    InvalidShelfGainDb,
    InvalidMix,
    InvalidTrimDb,
    InvalidPhaseDelaySamples,
    InvalidLookaheadSamples,
    InvalidBlockLength,
}

impl NyDrumCrushError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidThresholdDb => "压缩阈值必须在 -60.0 dB 至 0.0 dB 之间",
            Self::InvalidRatio => "压缩比必须在 1.0 至 40.0 之间",
            Self::InvalidKneeDb => "拐点宽度必须在 0.0 dB 至 24.0 dB 之间",
            Self::InvalidAttackMs => "起音时间必须在 0.1 ms 至 200.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间必须在 5.0 ms 至 2000.0 ms 之间",
            Self::InvalidMakeupDb => "补偿增益必须在 -24.0 dB 至 36.0 dB 之间",
            Self::InvalidDrive => "饱和驱动量必须在 0.0 至 1.0 之间",
            Self::InvalidFilterFreqHz => "滤波器截止频率超出合法范围或超过奈奎斯特频率",
            Self::InvalidShelfGainDb => "搁架均衡增益必须在 -12.0 dB 至 12.0 dB 之间",
            Self::InvalidMix => "并行干湿混合比例必须在 0.0 至 1.0 之间",
            Self::InvalidTrimDb => "通道微调或输出增益必须在 -24.0 dB 至 12.0 dB 之间",
            Self::InvalidPhaseDelaySamples => "相位对齐延迟样本数必须在 0.0 至 256.0 之间",
            Self::InvalidLookaheadSamples => "前瞻样本数不能超过 128",
            Self::InvalidBlockLength => "左右声道缓冲切片长度必须完全一致",
        }
    }
}

impl core::fmt::Display for NyDrumCrushError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    Unlinked,
    LinkedMax,
    LinkedRms,
    MidSideLinked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrushTopology {
    CleanVca,
    PunchFet,
    WarmGlue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqTiltMode {
    Bypass,
    NySmile,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolarityMode {
    Normal,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorMode {
    Blend,
    DryOnly,
    WetOnly,
    Delta,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NyDrumCrushConfig {
    pub sample_rate_hz: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub makeup_db: f64,
    pub drive: f64,
    pub sidechain_hpf_hz: f64,
    pub wet_low_shelf_hz: f64,
    pub wet_low_shelf_db: f64,
    pub wet_high_shelf_hz: f64,
    pub wet_high_shelf_db: f64,
    pub eq_tilt_mode: EqTiltMode,
    pub stereo_link: StereoLinkMode,
    pub topology: CrushTopology,
    pub dry_delay_samples: f64,
    pub wet_delay_samples: f64,
    pub auto_phase_align: bool,
    pub lookahead_samples: usize,
    pub wet_polarity: PolarityMode,
    pub dry_trim_db: f64,
    pub wet_trim_db: f64,
    pub output_trim_db: f64,
    pub mix: f64,
    pub monitor: MonitorMode,
    pub bypass: bool,
    pub normalize_correlation: bool,
}

impl NyDrumCrushConfig {
    pub fn ny_classic(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            threshold_db: -24.0,
            ratio: 10.0,
            knee_db: 6.0,
            attack_ms: 4.0,
            release_ms: 95.0,
            makeup_db: 10.0,
            drive: 0.25,
            sidechain_hpf_hz: 110.0,
            wet_low_shelf_hz: 110.0,
            wet_low_shelf_db: 4.5,
            wet_high_shelf_hz: 8500.0,
            wet_high_shelf_db: 3.5,
            eq_tilt_mode: EqTiltMode::NySmile,
            stereo_link: StereoLinkMode::LinkedMax,
            topology: CrushTopology::PunchFet,
            dry_delay_samples: 0.0,
            wet_delay_samples: 0.0,
            auto_phase_align: true,
            lookahead_samples: 16,
            wet_polarity: PolarityMode::Normal,
            dry_trim_db: 0.0,
            wet_trim_db: -3.0,
            output_trim_db: 0.0,
            mix: 0.45,
            monitor: MonitorMode::Blend,
            bypass: false,
            normalize_correlation: true,
        }
    }

    pub fn parallel_punch(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            threshold_db: -28.0,
            ratio: 16.0,
            knee_db: 3.0,
            attack_ms: 1.5,
            release_ms: 70.0,
            makeup_db: 12.0,
            drive: 0.4,
            sidechain_hpf_hz: 140.0,
            wet_low_shelf_hz: 100.0,
            wet_low_shelf_db: 5.0,
            wet_high_shelf_hz: 7000.0,
            wet_high_shelf_db: 4.0,
            eq_tilt_mode: EqTiltMode::NySmile,
            stereo_link: StereoLinkMode::LinkedRms,
            topology: CrushTopology::PunchFet,
            dry_delay_samples: 0.0,
            wet_delay_samples: 0.0,
            auto_phase_align: true,
            lookahead_samples: 24,
            wet_polarity: PolarityMode::Normal,
            dry_trim_db: 0.0,
            wet_trim_db: -2.0,
            output_trim_db: -1.0,
            mix: 0.5,
            monitor: MonitorMode::Blend,
            bypass: false,
            normalize_correlation: true,
        }
    }

    pub fn gentle_glue(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            threshold_db: -16.0,
            ratio: 4.0,
            knee_db: 9.0,
            attack_ms: 12.0,
            release_ms: 160.0,
            makeup_db: 4.0,
            drive: 0.12,
            sidechain_hpf_hz: 85.0,
            wet_low_shelf_hz: 120.0,
            wet_low_shelf_db: 2.0,
            wet_high_shelf_hz: 9000.0,
            wet_high_shelf_db: 1.5,
            eq_tilt_mode: EqTiltMode::Custom,
            stereo_link: StereoLinkMode::LinkedMax,
            topology: CrushTopology::WarmGlue,
            dry_delay_samples: 0.0,
            wet_delay_samples: 0.0,
            auto_phase_align: true,
            lookahead_samples: 8,
            wet_polarity: PolarityMode::Normal,
            dry_trim_db: 0.0,
            wet_trim_db: 0.0,
            output_trim_db: 0.0,
            mix: 0.35,
            monitor: MonitorMode::Blend,
            bypass: false,
            normalize_correlation: true,
        }
    }

    pub fn validate(&self) -> Result<(), NyDrumCrushError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8000.0
            || self.sample_rate_hz > 384000.0
        {
            return Err(NyDrumCrushError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.49;
        if !self.threshold_db.is_finite() || self.threshold_db < -60.0 || self.threshold_db > 0.0 {
            return Err(NyDrumCrushError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < 1.0 || self.ratio > 40.0 {
            return Err(NyDrumCrushError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < 0.0 || self.knee_db > 24.0 {
            return Err(NyDrumCrushError::InvalidKneeDb);
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.1 || self.attack_ms > 200.0 {
            return Err(NyDrumCrushError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite() || self.release_ms < 5.0 || self.release_ms > 2000.0 {
            return Err(NyDrumCrushError::InvalidReleaseMs);
        }
        if !self.makeup_db.is_finite() || self.makeup_db < -24.0 || self.makeup_db > 36.0 {
            return Err(NyDrumCrushError::InvalidMakeupDb);
        }
        if !self.drive.is_finite() || self.drive < 0.0 || self.drive > 1.0 {
            return Err(NyDrumCrushError::InvalidDrive);
        }
        if !self.sidechain_hpf_hz.is_finite()
            || (self.sidechain_hpf_hz != 0.0
                && (self.sidechain_hpf_hz < 20.0
                    || self.sidechain_hpf_hz > 500.0
                    || self.sidechain_hpf_hz >= nyquist))
        {
            return Err(NyDrumCrushError::InvalidFilterFreqHz);
        }
        if !self.wet_low_shelf_hz.is_finite()
            || self.wet_low_shelf_hz < 40.0
            || self.wet_low_shelf_hz > 300.0
            || self.wet_low_shelf_hz >= nyquist
        {
            return Err(NyDrumCrushError::InvalidFilterFreqHz);
        }
        if !self.wet_high_shelf_hz.is_finite()
            || self.wet_high_shelf_hz < 2000.0
            || self.wet_high_shelf_hz > 16000.0
            || self.wet_high_shelf_hz >= nyquist
        {
            return Err(NyDrumCrushError::InvalidFilterFreqHz);
        }
        if !self.wet_low_shelf_db.is_finite()
            || self.wet_low_shelf_db < -12.0
            || self.wet_low_shelf_db > 12.0
        {
            return Err(NyDrumCrushError::InvalidShelfGainDb);
        }
        if !self.wet_high_shelf_db.is_finite()
            || self.wet_high_shelf_db < -12.0
            || self.wet_high_shelf_db > 12.0
        {
            return Err(NyDrumCrushError::InvalidShelfGainDb);
        }
        if !self.dry_delay_samples.is_finite()
            || self.dry_delay_samples < 0.0
            || self.dry_delay_samples > MAX_DELAY_SAMPLES
        {
            return Err(NyDrumCrushError::InvalidPhaseDelaySamples);
        }
        if !self.wet_delay_samples.is_finite()
            || self.wet_delay_samples < 0.0
            || self.wet_delay_samples > MAX_DELAY_SAMPLES
        {
            return Err(NyDrumCrushError::InvalidPhaseDelaySamples);
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(NyDrumCrushError::InvalidLookaheadSamples);
        }
        if !self.dry_trim_db.is_finite() || self.dry_trim_db < -24.0 || self.dry_trim_db > 12.0 {
            return Err(NyDrumCrushError::InvalidTrimDb);
        }
        if !self.wet_trim_db.is_finite() || self.wet_trim_db < -24.0 || self.wet_trim_db > 12.0 {
            return Err(NyDrumCrushError::InvalidTrimDb);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < -24.0
            || self.output_trim_db > 12.0
        {
            return Err(NyDrumCrushError::InvalidTrimDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(NyDrumCrushError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn bypass() -> Self {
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

    fn highpass(freq_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let w0 = TAU * clamp_f64(freq_hz, 10.0, sample_rate_hz * 0.49) / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * clamp_f64(q, 0.25, 10.0));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = ((1.0 + cos_w0) * 0.5) * inv_a0;
        let b1 = (-(1.0 + cos_w0)) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn low_shelf(freq_hz: f64, gain_db: f64, sample_rate_hz: f64) -> Self {
        if gain_db.abs() < 1.0e-4 {
            return Self::bypass();
        }
        let a_amp = pow10_f64(gain_db * 0.025);
        let w0 = TAU * clamp_f64(freq_hz, 20.0, sample_rate_hz * 0.49) / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 * 0.5 * sqrt_f64((a_amp + 1.0 / a_amp) * (1.0 / 0.707 - 1.0) + 2.0);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a_amp) * alpha;
        let a0 = (a_amp + 1.0) + (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (a_amp * ((a_amp + 1.0) - (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha)) * inv_a0,
            b1: (2.0 * a_amp * ((a_amp - 1.0) - (a_amp + 1.0) * cos_w0)) * inv_a0,
            b2: (a_amp * ((a_amp + 1.0) - (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha)) * inv_a0,
            a1: (-2.0 * ((a_amp - 1.0) + (a_amp + 1.0) * cos_w0)) * inv_a0,
            a2: ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn high_shelf(freq_hz: f64, gain_db: f64, sample_rate_hz: f64) -> Self {
        if gain_db.abs() < 1.0e-4 {
            return Self::bypass();
        }
        let a_amp = pow10_f64(gain_db * 0.025);
        let w0 = TAU * clamp_f64(freq_hz, 500.0, sample_rate_hz * 0.49) / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 * 0.5 * sqrt_f64((a_amp + 1.0 / a_amp) * (1.0 / 0.707 - 1.0) + 2.0);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a_amp) * alpha;
        let a0 = (a_amp + 1.0) - (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (a_amp * ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha)) * inv_a0,
            b1: (-2.0 * a_amp * ((a_amp - 1.0) + (a_amp + 1.0) * cos_w0)) * inv_a0,
            b2: (a_amp * ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha)) * inv_a0,
            a1: (2.0 * ((a_amp - 1.0) - (a_amp + 1.0) * cos_w0)) * inv_a0,
            a2: ((a_amp + 1.0) - (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = sanitize_f64(self.b0 * input + self.z1);
        self.z1 = sanitize_f64(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = sanitize_f64(self.b2 * input - self.a2 * out);
        out
    }

    fn group_delay_estimate_samples(freq_hz: f64, gain_db: f64, sample_rate_hz: f64) -> f64 {
        if gain_db.abs() < 1.0e-4 {
            return 0.0;
        }
        let ratio = clamp_f64(freq_hz / sample_rate_hz, 0.0005, 0.45);
        clamp_f64((gain_db.abs() * 0.015) / (ratio * 10.0 + 0.5), 0.0, 4.0)
    }
}

#[derive(Clone, Copy)]
struct FractionalDelayLine {
    buf: [f64; DELAY_BUF_LEN],
    write_pos: usize,
}

impl FractionalDelayLine {
    fn new() -> Self {
        Self {
            buf: [0.0; DELAY_BUF_LEN],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buf = [0.0; DELAY_BUF_LEN];
        self.write_pos = 0;
    }

    fn push(&mut self, sample: f64) {
        self.buf[self.write_pos] = sanitize_f64(sample);
        self.write_pos = (self.write_pos + 1) & (DELAY_BUF_LEN - 1);
    }

    fn read_fractional(&self, delay_samples: f64) -> f64 {
        let d = clamp_f64(delay_samples, 0.0, (DELAY_BUF_LEN - 4) as f64);
        let base_int = d as usize;
        let frac = d - (base_int as f64);
        let mask = DELAY_BUF_LEN - 1;
        let idx_newest = (self.write_pos + DELAY_BUF_LEN - 1) & mask;
        if frac < 1.0e-9 {
            return self.buf[(idx_newest + DELAY_BUF_LEN - base_int) & mask];
        }
        if base_int == 0 {
            let y0 = self.buf[idx_newest];
            let y1 = self.buf[(idx_newest + DELAY_BUF_LEN - 1) & mask];
            return y0 + (y1 - y0) * frac;
        }
        let xm1 = self.buf[(idx_newest + DELAY_BUF_LEN - (base_int - 1)) & mask];
        let x0 = self.buf[(idx_newest + DELAY_BUF_LEN - base_int) & mask];
        let x1 = self.buf[(idx_newest + DELAY_BUF_LEN - (base_int + 1)) & mask];
        let x2 = self.buf[(idx_newest + DELAY_BUF_LEN - (base_int + 2)) & mask];
        let c0 = x0;
        let c1 = (x1 - xm1) * 0.5;
        let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
        let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
        sanitize_f64(((c3 * frac + c2) * frac + c1) * frac + c0)
    }
}

#[derive(Clone, Copy)]
struct CrossCorrelationEstimator {
    dry_ring: [f64; CORR_WIN_LEN],
    wet_ring: [f64; CORR_WIN_LEN],
    pos: usize,
    filled: usize,
    last_correlation: f64,
    last_lag_samples: i32,
}

impl CrossCorrelationEstimator {
    fn new() -> Self {
        Self {
            dry_ring: [0.0; CORR_WIN_LEN],
            wet_ring: [0.0; CORR_WIN_LEN],
            pos: 0,
            filled: 0,
            last_correlation: 1.0,
            last_lag_samples: 0,
        }
    }

    fn reset(&mut self) {
        self.dry_ring = [0.0; CORR_WIN_LEN];
        self.wet_ring = [0.0; CORR_WIN_LEN];
        self.pos = 0;
        self.filled = 0;
        self.last_correlation = 1.0;
        self.last_lag_samples = 0;
    }

    fn push(&mut self, dry_mono: f64, wet_mono: f64) {
        self.dry_ring[self.pos] = sanitize_f64(dry_mono);
        self.wet_ring[self.pos] = sanitize_f64(wet_mono);
        self.pos = (self.pos + 1) & (CORR_WIN_LEN - 1);
        if self.filled < CORR_WIN_LEN {
            self.filled += 1;
        }
        if self.pos & 15 == 0 && self.filled >= CORR_WIN_LEN / 2 {
            self.recompute();
        }
    }

    fn recompute(&mut self) {
        let mask = CORR_WIN_LEN - 1;
        let count = self.filled;
        let mut dry_energy = 0.0;
        let mut wet_energy = 0.0;
        let mut zero_cross = 0.0;
        let mut i = 0;
        while i < count {
            let idx = (self.pos + CORR_WIN_LEN - count + i) & mask;
            let d = self.dry_ring[idx];
            let w = self.wet_ring[idx];
            dry_energy += d * d;
            wet_energy += w * w;
            zero_cross += d * w;
            i += 1;
        }
        let denom = sqrt_f64(dry_energy * wet_energy);
        if denom <= EPS_LINEAR {
            self.last_correlation = 1.0;
            self.last_lag_samples = 0;
            return;
        }
        self.last_correlation = clamp_f64(zero_cross / denom, -1.0, 1.0);
        let max_lag = if count > CORR_MAX_LAG + 8 {
            CORR_MAX_LAG as i32
        } else {
            0
        };
        let mut best_lag = 0i32;
        let mut best_score = zero_cross;
        let mut lag = -max_lag;
        while lag <= max_lag {
            if lag != 0 {
                let mut acc = 0.0;
                let mut j = 0;
                let abs_lag = lag.unsigned_abs() as usize;
                let valid = count - abs_lag;
                while j < valid {
                    let base_idx = (self.pos + CORR_WIN_LEN - count + j) & mask;
                    let (d_idx, w_idx) = if lag > 0 {
                        (base_idx, (base_idx + abs_lag) & mask)
                    } else {
                        ((base_idx + abs_lag) & mask, base_idx)
                    };
                    acc += self.dry_ring[d_idx] * self.wet_ring[w_idx];
                    j += 1;
                }
                if acc > best_score {
                    best_score = acc;
                    best_lag = lag;
                }
            }
            lag += 1;
        }
        self.last_lag_samples = best_lag;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NyDrumCrushTelemetry {
    pub gain_reduction_db_l: f64,
    pub gain_reduction_db_r: f64,
    pub max_gain_reduction_db: f64,
    pub dry_wet_correlation: f64,
    pub estimated_lag_samples: i32,
    pub effective_dry_delay_samples: f64,
    pub effective_wet_delay_samples: f64,
    pub input_peak_dbfs: f64,
    pub output_peak_dbfs: f64,
    pub processed_frames: u64,
}

impl Default for NyDrumCrushTelemetry {
    fn default() -> Self {
        Self {
            gain_reduction_db_l: 0.0,
            gain_reduction_db_r: 0.0,
            max_gain_reduction_db: 0.0,
            dry_wet_correlation: 1.0,
            estimated_lag_samples: 0,
            effective_dry_delay_samples: 0.0,
            effective_wet_delay_samples: 0.0,
            input_peak_dbfs: DB_FLOOR,
            output_peak_dbfs: DB_FLOOR,
            processed_frames: 0,
        }
    }
}

fn compute_gain_reduction_db(input_db: f64, threshold_db: f64, ratio: f64, knee_db: f64) -> f64 {
    if ratio <= 1.0001 {
        return 0.0;
    }
    let slope = 1.0 - 1.0 / ratio;
    let delta = input_db - threshold_db;
    if knee_db <= 1.0e-4 {
        if delta <= 0.0 { 0.0 } else { delta * slope }
    } else {
        let half = knee_db * 0.5;
        if delta <= -half {
            0.0
        } else if delta >= half {
            delta * slope
        } else {
            let x = delta + half;
            (slope * x * x) / (2.0 * knee_db)
        }
    }
}

fn apply_crush_saturation(sample: f64, drive: f64, topology: CrushTopology) -> f64 {
    let s = sanitize_f64(sample);
    if drive <= 1.0e-6 {
        return s;
    }
    match topology {
        CrushTopology::CleanVca => s,
        CrushTopology::PunchFet => {
            let k = 1.0 + drive * 3.0;
            let norm = tanh_f64(k);
            let asym = s + drive * 0.08 * s * s;
            sanitize_f64(tanh_f64(asym * k) / norm)
        }
        CrushTopology::WarmGlue => {
            let k = 1.0 + drive * 1.8;
            let norm = tanh_f64(k);
            sanitize_f64(tanh_f64(s * k) / norm)
        }
    }
}

pub struct NyDrumCrushPhaseAlignDsp {
    config: NyDrumCrushConfig,
    attack_coeff: f64,
    release_coeff: f64,
    makeup_lin: f64,
    dry_trim_lin: f64,
    wet_trim_lin: f64,
    output_trim_lin: f64,
    effective_dry_delay: f64,
    effective_wet_delay: f64,
    sc_hpf_l: Biquad,
    sc_hpf_r: Biquad,
    wet_low_l: Biquad,
    wet_low_r: Biquad,
    wet_high_l: Biquad,
    wet_high_r: Biquad,
    dry_delay_l: FractionalDelayLine,
    dry_delay_r: FractionalDelayLine,
    wet_delay_l: FractionalDelayLine,
    wet_delay_r: FractionalDelayLine,
    lookahead_l: FractionalDelayLine,
    lookahead_r: FractionalDelayLine,
    env_gr_l: f64,
    env_gr_r: f64,
    corr: CrossCorrelationEstimator,
    in_peak_lin: f64,
    out_peak_lin: f64,
    max_gr_db: f64,
    processed_frames: u64,
}

impl NyDrumCrushPhaseAlignDsp {
    pub fn new(config: NyDrumCrushConfig) -> Result<Self, NyDrumCrushError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            makeup_lin: 1.0,
            dry_trim_lin: 1.0,
            wet_trim_lin: 1.0,
            output_trim_lin: 1.0,
            effective_dry_delay: 0.0,
            effective_wet_delay: 0.0,
            sc_hpf_l: Biquad::bypass(),
            sc_hpf_r: Biquad::bypass(),
            wet_low_l: Biquad::bypass(),
            wet_low_r: Biquad::bypass(),
            wet_high_l: Biquad::bypass(),
            wet_high_r: Biquad::bypass(),
            dry_delay_l: FractionalDelayLine::new(),
            dry_delay_r: FractionalDelayLine::new(),
            wet_delay_l: FractionalDelayLine::new(),
            wet_delay_r: FractionalDelayLine::new(),
            lookahead_l: FractionalDelayLine::new(),
            lookahead_r: FractionalDelayLine::new(),
            env_gr_l: 0.0,
            env_gr_r: 0.0,
            corr: CrossCorrelationEstimator::new(),
            in_peak_lin: 0.0,
            out_peak_lin: 0.0,
            max_gr_db: 0.0,
            processed_frames: 0,
        };
        dsp.reconfigure_internal();
        Ok(dsp)
    }

    pub fn config(&self) -> NyDrumCrushConfig {
        self.config
    }

    pub fn set_config(&mut self, config: NyDrumCrushConfig) -> Result<(), NyDrumCrushError> {
        config.validate()?;
        self.config = config;
        self.reconfigure_internal();
        Ok(())
    }

    fn reconfigure_internal(&mut self) {
        let sr = self.config.sample_rate_hz;
        self.attack_coeff = time_ms_to_coeff(self.config.attack_ms, sr);
        self.release_coeff = time_ms_to_coeff(self.config.release_ms, sr);
        self.makeup_lin = db_to_linear(self.config.makeup_db);
        self.dry_trim_lin = db_to_linear(self.config.dry_trim_db);
        self.wet_trim_lin = db_to_linear(self.config.wet_trim_db);
        self.output_trim_lin = db_to_linear(self.config.output_trim_db);

        if self.config.sidechain_hpf_hz > 0.0 {
            self.sc_hpf_l = Biquad::highpass(self.config.sidechain_hpf_hz, 0.707, sr);
            self.sc_hpf_r = Biquad::highpass(self.config.sidechain_hpf_hz, 0.707, sr);
        } else {
            self.sc_hpf_l = Biquad::bypass();
            self.sc_hpf_r = Biquad::bypass();
        }

        let (low_db, high_db) = match self.config.eq_tilt_mode {
            EqTiltMode::Bypass => (0.0, 0.0),
            EqTiltMode::NySmile => (4.5, 3.5),
            EqTiltMode::Custom => (self.config.wet_low_shelf_db, self.config.wet_high_shelf_db),
        };
        self.wet_low_l = Biquad::low_shelf(self.config.wet_low_shelf_hz, low_db, sr);
        self.wet_low_r = Biquad::low_shelf(self.config.wet_low_shelf_hz, low_db, sr);
        self.wet_high_l = Biquad::high_shelf(self.config.wet_high_shelf_hz, high_db, sr);
        self.wet_high_r = Biquad::high_shelf(self.config.wet_high_shelf_hz, high_db, sr);

        let eq_delay =
            Biquad::group_delay_estimate_samples(self.config.wet_low_shelf_hz, low_db, sr)
                + Biquad::group_delay_estimate_samples(self.config.wet_high_shelf_hz, high_db, sr);
        let auto_comp = if self.config.auto_phase_align {
            (self.config.lookahead_samples as f64) + eq_delay
        } else {
            0.0
        };
        self.effective_dry_delay = clamp_f64(
            self.config.dry_delay_samples + auto_comp,
            0.0,
            (DELAY_BUF_LEN - 4) as f64,
        );
        self.effective_wet_delay = clamp_f64(
            self.config.wet_delay_samples,
            0.0,
            (DELAY_BUF_LEN - 4) as f64,
        );
    }

    pub fn estimate_optimal_dry_delay(&self) -> f64 {
        let sr = self.config.sample_rate_hz;
        let (low_db, high_db) = match self.config.eq_tilt_mode {
            EqTiltMode::Bypass => (0.0, 0.0),
            EqTiltMode::NySmile => (4.5, 3.5),
            EqTiltMode::Custom => (self.config.wet_low_shelf_db, self.config.wet_high_shelf_db),
        };
        let eq_delay =
            Biquad::group_delay_estimate_samples(self.config.wet_low_shelf_hz, low_db, sr)
                + Biquad::group_delay_estimate_samples(self.config.wet_high_shelf_hz, high_db, sr);
        clamp_f64(
            (self.config.lookahead_samples as f64) + eq_delay,
            0.0,
            MAX_DELAY_SAMPLES,
        )
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    pub fn reset(&mut self) {
        self.sc_hpf_l.reset();
        self.sc_hpf_r.reset();
        self.wet_low_l.reset();
        self.wet_low_r.reset();
        self.wet_high_l.reset();
        self.wet_high_r.reset();
        self.dry_delay_l.reset();
        self.dry_delay_r.reset();
        self.wet_delay_l.reset();
        self.wet_delay_r.reset();
        self.lookahead_l.reset();
        self.lookahead_r.reset();
        self.env_gr_l = 0.0;
        self.env_gr_r = 0.0;
        self.corr.reset();
        self.in_peak_lin = 0.0;
        self.out_peak_lin = 0.0;
        self.max_gr_db = 0.0;
        self.processed_frames = 0;
    }

    pub fn telemetry(&self) -> NyDrumCrushTelemetry {
        NyDrumCrushTelemetry {
            gain_reduction_db_l: self.env_gr_l,
            gain_reduction_db_r: self.env_gr_r,
            max_gain_reduction_db: self.max_gr_db,
            dry_wet_correlation: self.corr.last_correlation,
            estimated_lag_samples: self.corr.last_lag_samples,
            effective_dry_delay_samples: self.effective_dry_delay,
            effective_wet_delay_samples: self.effective_wet_delay,
            input_peak_dbfs: linear_to_db(self.in_peak_lin),
            output_peak_dbfs: linear_to_db(self.out_peak_lin),
            processed_frames: self.processed_frames,
        }
    }

    fn smooth_env(current: f64, target: f64, attack_c: f64, release_c: f64) -> f64 {
        let coeff = if target > current {
            attack_c
        } else {
            release_c
        };
        sanitize_f64(coeff * current + (1.0 - coeff) * target)
    }

    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = sanitize_f64(left);
        let in_r = sanitize_f64(right);
        let peak_in = in_l.abs().max(in_r.abs());
        if peak_in > self.in_peak_lin {
            self.in_peak_lin = peak_in;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypass {
            if peak_in > self.out_peak_lin {
                self.out_peak_lin = peak_in;
            }
            return (in_l, in_r);
        }

        self.dry_delay_l.push(in_l);
        self.dry_delay_r.push(in_r);
        let dry_aligned_l = self.dry_delay_l.read_fractional(self.effective_dry_delay);
        let dry_aligned_r = self.dry_delay_r.read_fractional(self.effective_dry_delay);

        self.lookahead_l.push(in_l);
        self.lookahead_r.push(in_r);
        let la_delay = self.config.lookahead_samples as f64;
        let wet_src_l = self.lookahead_l.read_fractional(la_delay);
        let wet_src_r = self.lookahead_r.read_fractional(la_delay);

        let sc_l = self.sc_hpf_l.process(in_l);
        let sc_r = self.sc_hpf_r.process(in_r);

        let (det_l, det_r) = match self.config.stereo_link {
            StereoLinkMode::Unlinked => (sc_l.abs(), sc_r.abs()),
            StereoLinkMode::LinkedMax => {
                let m = sc_l.abs().max(sc_r.abs());
                (m, m)
            }
            StereoLinkMode::LinkedRms => {
                let rms = sqrt_f64(0.5 * (sc_l * sc_l + sc_r * sc_r));
                (rms, rms)
            }
            StereoLinkMode::MidSideLinked => {
                let mid = (sc_l + sc_r) * 0.5;
                let side = (sc_l - sc_r) * 0.5;
                let m = mid.abs().max(side.abs() * 0.707);
                (m, m)
            }
        };

        let target_gr_l = compute_gain_reduction_db(
            linear_to_db(det_l),
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
        );
        let target_gr_r = compute_gain_reduction_db(
            linear_to_db(det_r),
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
        );

        self.env_gr_l = Self::smooth_env(
            self.env_gr_l,
            target_gr_l,
            self.attack_coeff,
            self.release_coeff,
        );
        self.env_gr_r = Self::smooth_env(
            self.env_gr_r,
            target_gr_r,
            self.attack_coeff,
            self.release_coeff,
        );

        let cur_max_gr = self.env_gr_l.max(self.env_gr_r);
        if cur_max_gr > self.max_gr_db {
            self.max_gr_db = cur_max_gr;
        }

        let g_l = db_to_linear(-self.env_gr_l) * self.makeup_lin;
        let g_r = db_to_linear(-self.env_gr_r) * self.makeup_lin;

        let sat_l =
            apply_crush_saturation(wet_src_l * g_l, self.config.drive, self.config.topology);
        let sat_r =
            apply_crush_saturation(wet_src_r * g_r, self.config.drive, self.config.topology);

        let eq_l = self.wet_high_l.process(self.wet_low_l.process(sat_l));
        let eq_r = self.wet_high_r.process(self.wet_low_r.process(sat_r));

        let pol = match self.config.wet_polarity {
            PolarityMode::Normal => 1.0,
            PolarityMode::Inverted => -1.0,
        };
        self.wet_delay_l.push(eq_l * pol);
        self.wet_delay_r.push(eq_r * pol);
        let wet_aligned_l = self.wet_delay_l.read_fractional(self.effective_wet_delay);
        let wet_aligned_r = self.wet_delay_r.read_fractional(self.effective_wet_delay);

        let dry_trimmed_l = dry_aligned_l * self.dry_trim_lin;
        let dry_trimmed_r = dry_aligned_r * self.dry_trim_lin;
        let wet_trimmed_l = wet_aligned_l * self.wet_trim_lin;
        let wet_trimmed_r = wet_aligned_r * self.wet_trim_lin;

        let dry_mono = 0.5 * (dry_trimmed_l + dry_trimmed_r);
        let wet_mono = 0.5 * (wet_trimmed_l + wet_trimmed_r);
        self.corr.push(dry_mono, wet_mono);

        let (out_l, out_r) = match self.config.monitor {
            MonitorMode::DryOnly => (dry_trimmed_l, dry_trimmed_r),
            MonitorMode::WetOnly => (wet_trimmed_l, wet_trimmed_r),
            MonitorMode::Delta => (wet_trimmed_l - dry_trimmed_l, wet_trimmed_r - dry_trimmed_r),
            MonitorMode::Blend => {
                let m = self.config.mix;
                let dry_w = 1.0 - m;
                let wet_w = m;
                let corr_comp = if self.config.normalize_correlation {
                    let r = clamp_f64(self.corr.last_correlation, 0.0, 1.0);
                    let denom = sqrt_f64(dry_w * dry_w + wet_w * wet_w + 2.0 * dry_w * wet_w * r);
                    if denom > EPS_LINEAR {
                        clamp_f64(1.0 / denom, 0.707, 1.414)
                    } else {
                        1.0
                    }
                } else {
                    1.0
                };
                (
                    (dry_trimmed_l * dry_w + wet_trimmed_l * wet_w) * corr_comp,
                    (dry_trimmed_r * dry_w + wet_trimmed_r * wet_w) * corr_comp,
                )
            }
        };

        let final_l = sanitize_f64(out_l * self.output_trim_lin);
        let final_r = sanitize_f64(out_r * self.output_trim_lin);
        let peak_out = final_l.abs().max(final_r.abs());
        if peak_out > self.out_peak_lin {
            self.out_peak_lin = peak_out;
        }
        (final_l, final_r)
    }

    pub fn process_block_stereo_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), NyDrumCrushError> {
        if left.len() != right.len() {
            return Err(NyDrumCrushError::InvalidBlockLength);
        }
        let mut i = 0;
        while i < left.len() {
            let (ol, or) = self.process_sample_stereo(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_stereo_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), NyDrumCrushError> {
        if left.len() != right.len() {
            return Err(NyDrumCrushError::InvalidBlockLength);
        }
        let mut i = 0;
        while i < left.len() {
            let (ol, or) = self.process_sample_stereo(left[i] as f64, right[i] as f64);
            left[i] = ol as f32;
            right[i] = or as f32;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
