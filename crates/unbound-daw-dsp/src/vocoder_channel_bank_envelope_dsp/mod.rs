#![no_std]

#[cfg(test)]
mod tests;

const MAX_BANDS: usize = 24;
const MIN_BANDS: usize = 4;
const MAX_STAGES: usize = 3;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_LOW_FREQ_HZ: f64 = 40.0;
const MAX_LOW_FREQ_HZ: f64 = 2_000.0;
const MIN_HIGH_FREQ_HZ: f64 = 1_000.0;
const MAX_HIGH_FREQ_HZ: f64 = 20_000.0;
const MIN_Q: f64 = 0.5;
const MAX_Q: f64 = 20.0;
const MIN_ATTACK_MS: f64 = 0.1;
const MAX_ATTACK_MS: f64 = 200.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 2_000.0;
const MIN_FORMANT_SEMITONES: f64 = -24.0;
const MAX_FORMANT_SEMITONES: f64 = 24.0;
const MIN_FLOOR_DB: f64 = -96.0;
const MAX_FLOOR_DB: f64 = -12.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 24.0;
const PI: f64 = 3.141_592_653_589_793;
const TWO_PI: f64 = 6.283_185_307_179_586;
const HALF_PI: f64 = 1.570_796_326_794_896_6;
const LN_2: f64 = 0.693_147_180_559_945_3;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const LN_10: f64 = 2.302_585_092_994_046;
const SQRT_2: f64 = 1.414_213_562_373_095_1;
const DENORMAL_F32: f32 = 1.0e-24;
const DENORMAL_F64: f64 = 1.0e-30;
const SIBILANCE_HPF_HZ: f64 = 4_500.0;
const SIBILANCE_HPF_Q: f64 = 0.707_106_781_186_547_6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VocoderError {
    InvalidSampleRate,
    InvalidBandCount,
    InvalidLowFrequency,
    InvalidHighFrequency,
    InvalidFrequencyOrder,
    FrequencyAboveNyquist,
    InvalidFilterQ,
    InvalidAttackTime,
    InvalidReleaseTime,
    InvalidFormantShift,
    InvalidEnvelopeFloor,
    InvalidSibilanceEnhance,
    InvalidInputGain,
    InvalidOutputGain,
    InvalidWetMix,
    InvalidBandIndex,
    InvalidMatrixWeight,
    InvalidBandGain,
    BlockLengthMismatch,
}

impl VocoderError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间。",
            Self::InvalidBandCount => "通道频段数量无效，必须在 4 至 24 之间。",
            Self::InvalidLowFrequency => "最低频段频率无效，必须在 40 Hz 至 2000 Hz 之间。",
            Self::InvalidHighFrequency => "最高频段频率无效，必须在 1000 Hz 至 20000 Hz 之间。",
            Self::InvalidFrequencyOrder => "最高频段频率必须严格高于最低频段频率。",
            Self::FrequencyAboveNyquist => "最高频段频率超过当前采样率允许的安全奈奎斯特上限。",
            Self::InvalidFilterQ => "带通滤波器品质因数 Q 无效，必须在 0.5 至 20.0 之间。",
            Self::InvalidAttackTime => "包络启动时间无效，必须在 0.1 ms 至 200.0 ms 之间。",
            Self::InvalidReleaseTime => "包络释放时间无效，必须在 1.0 ms 至 2000.0 ms 之间。",
            Self::InvalidFormantShift => "共振峰偏移量无效，必须在 -24.0 至 +24.0 半音之间。",
            Self::InvalidEnvelopeFloor => "包络底噪门限无效，必须在 -96.0 dB 至 -12.0 dB 之间。",
            Self::InvalidSibilanceEnhance => "齿音增强系数无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidInputGain => "输入增益无效，必须在 -24.0 dB 至 +24.0 dB 之间。",
            Self::InvalidOutputGain => "输出增益无效，必须在 -24.0 dB 至 +24.0 dB 之间。",
            Self::InvalidWetMix => "湿声混合比例无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidBandIndex => "频段索引越界，超出当前激活的通道数量。",
            Self::InvalidMatrixWeight => {
                "矩阵路由权重无效，必须为有限数值且位于 -2.0 至 2.0 之间。"
            }
            Self::InvalidBandGain => "单频段增益无效，必须在 -24.0 dB 至 +24.0 dB 之间。",
            Self::BlockLengthMismatch => {
                "批处理缓冲区长度不一致，调制信号、载波与输出长度必须相同。"
            }
        }
    }
}

impl core::fmt::Display for VocoderError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for VocoderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandSpacingMode {
    Logarithmic,
    Erb,
    Mel,
}

impl BandSpacingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Logarithmic => "对数等比分布",
            Self::Erb => "等效矩形带宽 ERB",
            Self::Mel => "梅尔感知刻度 Mel",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterSlope {
    Pole2,
    Pole4,
    Pole6,
}

impl FilterSlope {
    pub fn stage_count(self) -> usize {
        match self {
            Self::Pole2 => 1,
            Self::Pole4 => 2,
            Self::Pole6 => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pole2 => "12 dB/八度（二阶）",
            Self::Pole4 => "24 dB/八度（四阶）",
            Self::Pole6 => "36 dB/八度（六阶）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeDetectorMode {
    Peak,
    Rms,
    Hybrid,
}

impl EnvelopeDetectorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Peak => "峰值检波",
            Self::Rms => "均方根检波",
            Self::Hybrid => "混合检波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixRoutingMode {
    Identity,
    FormantShift,
    ReverseMirror,
    Custom,
}

impl MatrixRoutingMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Identity => "一一对应直通",
            Self::FormantShift => "共振峰平移插值",
            Self::ReverseMirror => "高低频镜像反转",
            Self::Custom => "自定义矩阵路由",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VocoderPreset {
    ClassicRobot16,
    CrispVocal12,
    WarmAnalog24,
    BassTalker8,
}

impl VocoderPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClassicRobot16 => "经典机械 16 段",
            Self::CrispVocal12 => "清晰人声 12 段",
            Self::WarmAnalog24 => "温暖模拟 24 段",
            Self::BassTalker8 => "厚重低音 8 段",
        }
    }

    pub fn build_config(self, sample_rate_hz: f64) -> VocoderConfig {
        match self {
            Self::ClassicRobot16 => VocoderConfig {
                sample_rate_hz,
                band_count: 16,
                low_freq_hz: 120.0,
                high_freq_hz: 8_000.0,
                spacing_mode: BandSpacingMode::Logarithmic,
                filter_slope: FilterSlope::Pole4,
                filter_q: 4.5,
                detector_mode: EnvelopeDetectorMode::Peak,
                attack_ms: 4.0,
                release_ms: 35.0,
                formant_shift_semitones: 0.0,
                envelope_floor_db: -60.0,
                sibilance_enhance: 0.25,
                input_gain_db: 0.0,
                output_gain_db: 0.0,
                wet_mix: 1.0,
                makeup_auto_scale: true,
                matrix_mode: MatrixRoutingMode::Identity,
                freeze_envelope: false,
                bypass: false,
            },
            Self::CrispVocal12 => VocoderConfig {
                sample_rate_hz,
                band_count: 12,
                low_freq_hz: 180.0,
                high_freq_hz: 9_500.0,
                spacing_mode: BandSpacingMode::Erb,
                filter_slope: FilterSlope::Pole4,
                filter_q: 3.6,
                detector_mode: EnvelopeDetectorMode::Hybrid,
                attack_ms: 2.5,
                release_ms: 28.0,
                formant_shift_semitones: 1.5,
                envelope_floor_db: -54.0,
                sibilance_enhance: 0.45,
                input_gain_db: 1.5,
                output_gain_db: 0.0,
                wet_mix: 0.9,
                makeup_auto_scale: true,
                matrix_mode: MatrixRoutingMode::FormantShift,
                freeze_envelope: false,
                bypass: false,
            },
            Self::WarmAnalog24 => VocoderConfig {
                sample_rate_hz,
                band_count: 24,
                low_freq_hz: 90.0,
                high_freq_hz: 10_500.0,
                spacing_mode: BandSpacingMode::Mel,
                filter_slope: FilterSlope::Pole6,
                filter_q: 5.8,
                detector_mode: EnvelopeDetectorMode::Rms,
                attack_ms: 8.0,
                release_ms: 75.0,
                formant_shift_semitones: 0.0,
                envelope_floor_db: -66.0,
                sibilance_enhance: 0.15,
                input_gain_db: 0.0,
                output_gain_db: 1.0,
                wet_mix: 1.0,
                makeup_auto_scale: true,
                matrix_mode: MatrixRoutingMode::Identity,
                freeze_envelope: false,
                bypass: false,
            },
            Self::BassTalker8 => VocoderConfig {
                sample_rate_hz,
                band_count: 8,
                low_freq_hz: 70.0,
                high_freq_hz: 4_200.0,
                spacing_mode: BandSpacingMode::Logarithmic,
                filter_slope: FilterSlope::Pole2,
                filter_q: 2.8,
                detector_mode: EnvelopeDetectorMode::Peak,
                attack_ms: 5.0,
                release_ms: 60.0,
                formant_shift_semitones: -4.0,
                envelope_floor_db: -58.0,
                sibilance_enhance: 0.1,
                input_gain_db: 2.0,
                output_gain_db: 0.0,
                wet_mix: 1.0,
                makeup_auto_scale: true,
                matrix_mode: MatrixRoutingMode::FormantShift,
                freeze_envelope: false,
                bypass: false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocoderConfig {
    pub sample_rate_hz: f64,
    pub band_count: usize,
    pub low_freq_hz: f64,
    pub high_freq_hz: f64,
    pub spacing_mode: BandSpacingMode,
    pub filter_slope: FilterSlope,
    pub filter_q: f64,
    pub detector_mode: EnvelopeDetectorMode,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub formant_shift_semitones: f64,
    pub envelope_floor_db: f64,
    pub sibilance_enhance: f64,
    pub input_gain_db: f64,
    pub output_gain_db: f64,
    pub wet_mix: f64,
    pub makeup_auto_scale: bool,
    pub matrix_mode: MatrixRoutingMode,
    pub freeze_envelope: bool,
    pub bypass: bool,
}

impl Default for VocoderConfig {
    fn default() -> Self {
        VocoderPreset::ClassicRobot16.build_config(48_000.0)
    }
}

impl VocoderConfig {
    pub fn validate(&self) -> Result<(), VocoderError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(VocoderError::InvalidSampleRate);
        }
        if self.band_count < MIN_BANDS || self.band_count > MAX_BANDS {
            return Err(VocoderError::InvalidBandCount);
        }
        if !self.low_freq_hz.is_finite()
            || self.low_freq_hz < MIN_LOW_FREQ_HZ
            || self.low_freq_hz > MAX_LOW_FREQ_HZ
        {
            return Err(VocoderError::InvalidLowFrequency);
        }
        if !self.high_freq_hz.is_finite()
            || self.high_freq_hz < MIN_HIGH_FREQ_HZ
            || self.high_freq_hz > MAX_HIGH_FREQ_HZ
        {
            return Err(VocoderError::InvalidHighFrequency);
        }
        if self.high_freq_hz <= self.low_freq_hz {
            return Err(VocoderError::InvalidFrequencyOrder);
        }
        if self.high_freq_hz >= self.sample_rate_hz * 0.46 {
            return Err(VocoderError::FrequencyAboveNyquist);
        }
        if !self.filter_q.is_finite() || self.filter_q < MIN_Q || self.filter_q > MAX_Q {
            return Err(VocoderError::InvalidFilterQ);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(VocoderError::InvalidAttackTime);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(VocoderError::InvalidReleaseTime);
        }
        if !self.formant_shift_semitones.is_finite()
            || self.formant_shift_semitones < MIN_FORMANT_SEMITONES
            || self.formant_shift_semitones > MAX_FORMANT_SEMITONES
        {
            return Err(VocoderError::InvalidFormantShift);
        }
        if !self.envelope_floor_db.is_finite()
            || self.envelope_floor_db < MIN_FLOOR_DB
            || self.envelope_floor_db > MAX_FLOOR_DB
        {
            return Err(VocoderError::InvalidEnvelopeFloor);
        }
        if !self.sibilance_enhance.is_finite()
            || self.sibilance_enhance < 0.0
            || self.sibilance_enhance > 1.0
        {
            return Err(VocoderError::InvalidSibilanceEnhance);
        }
        if !self.input_gain_db.is_finite()
            || self.input_gain_db < MIN_GAIN_DB
            || self.input_gain_db > MAX_GAIN_DB
        {
            return Err(VocoderError::InvalidInputGain);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_GAIN_DB
            || self.output_gain_db > MAX_GAIN_DB
        {
            return Err(VocoderError::InvalidOutputGain);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(VocoderError::InvalidWetMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocoderTelemetry {
    pub processed_frames: u64,
    pub active_bands: usize,
    pub modulator_peak_abs: f32,
    pub carrier_peak_abs: f32,
    pub output_peak_abs: f32,
    pub mean_envelope: f32,
    pub max_envelope: f32,
    pub sibilance_level: f32,
    pub soft_clip_count: u64,
    pub latency_samples: u32,
    pub band_envelopes: [f32; MAX_BANDS],
    pub band_center_freqs_hz: [f64; MAX_BANDS],
}

pub fn sanitize_sample(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    if value.abs() < DENORMAL_F32 {
        return 0.0;
    }
    value
}

pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    if value.abs() < DENORMAL_F64 {
        return 0.0;
    }
    value
}

pub fn wrap_pi(mut angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    if angle > PI || angle < -PI {
        let turns = ((angle + PI) / TWO_PI) as i64;
        angle -= (turns as f64) * TWO_PI;
        if angle > PI {
            angle -= TWO_PI;
        } else if angle < -PI {
            angle += TWO_PI;
        }
    }
    angle
}

pub fn approx_sin(angle: f64) -> f64 {
    let mut x = wrap_pi(angle);
    if x > HALF_PI {
        x = PI - x;
    } else if x < -HALF_PI {
        x = -PI - x;
    }
    let x2 = x * x;
    let term1 = x;
    let term2 = -term1 * x2 / 6.0;
    let term3 = -term2 * x2 / 20.0;
    let term4 = -term3 * x2 / 42.0;
    let term5 = -term4 * x2 / 72.0;
    let term6 = -term5 * x2 / 110.0;
    let term7 = -term6 * x2 / 156.0;
    term1 + term2 + term3 + term4 + term5 + term6 + term7
}

pub fn approx_cos(angle: f64) -> f64 {
    approx_sin(angle + HALF_PI)
}

pub fn approx_exp(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-88.0, 88.0);
    let scaled = clamped * INV_LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = clamped - (k as f64) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let r6 = r5 * r;
    let r7 = r6 * r;
    let poly = 1.0 + r + r2 * 0.5 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0 + r7 / 5040.0;
    let exp_biased = k + 1023;
    if exp_biased <= 0 {
        return 0.0;
    }
    if exp_biased >= 2047 {
        return f64::MAX;
    }
    let pow2 = f64::from_bits((exp_biased as u64) << 52);
    poly * pow2
}

pub fn approx_ln(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -1.0e9;
    }
    let bits = x.to_bits();
    let mut e = ((bits >> 52) & 0x7FF) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | 0x3FF0_0000_0000_0000);
    if m > SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let t3 = t * t2;
    let t5 = t3 * t2;
    let t7 = t5 * t2;
    let t9 = t7 * t2;
    let t11 = t9 * t2;
    let ln_m = 2.0 * (t + t3 / 3.0 + t5 / 5.0 + t7 / 7.0 + t9 / 9.0 + t11 / 11.0);
    ln_m + (e as f64) * LN_2
}

pub fn approx_pow(base: f64, exponent: f64) -> f64 {
    if !base.is_finite() || !exponent.is_finite() {
        return 0.0;
    }
    if base <= 0.0 {
        return 0.0;
    }
    approx_exp(exponent * approx_ln(base))
}

pub fn approx_sqrt(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let guess_bits = (x.to_bits() >> 1) + (511u64 << 52);
    let mut g = f64::from_bits(guess_bits);
    if g <= 0.0 || !g.is_finite() {
        g = 1.0;
    }
    let mut iter = 0;
    while iter < 5 {
        g = 0.5 * (g + x / g);
        iter += 1;
    }
    g
}

pub fn approx_tanh(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 10.0 {
        return 1.0;
    }
    if x <= -10.0 {
        return -1.0;
    }
    let e2 = approx_exp(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    approx_exp(db * LN_10 / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1.0e-12 {
        return -240.0;
    }
    20.0 * approx_ln(linear) / LN_10
}

fn hz_to_erb_rate(freq_hz: f64) -> f64 {
    21.4 * approx_ln(0.004_37 * freq_hz + 1.0) / LN_10
}

fn erb_rate_to_hz(erb: f64) -> f64 {
    (approx_exp(erb * LN_10 / 21.4) - 1.0) / 0.004_37
}

fn hz_to_mel(freq_hz: f64) -> f64 {
    2_595.0 * approx_ln(1.0 + freq_hz / 700.0) / LN_10
}

fn mel_to_hz(mel: f64) -> f64 {
    700.0 * (approx_exp(mel * LN_10 / 2_595.0) - 1.0)
}

pub fn compute_band_centers(
    band_count: usize,
    low_freq_hz: f64,
    high_freq_hz: f64,
    mode: BandSpacingMode,
) -> [f64; MAX_BANDS] {
    let mut freqs = [0.0; MAX_BANDS];
    let clamped_count = band_count.clamp(MIN_BANDS, MAX_BANDS);
    if clamped_count == 1 {
        freqs[0] = low_freq_hz;
        return freqs;
    }
    let denom = (clamped_count - 1) as f64;
    let mut idx = 0;
    while idx < clamped_count {
        let ratio = (idx as f64) / denom;
        let freq = match mode {
            BandSpacingMode::Logarithmic => {
                let lo = approx_ln(low_freq_hz);
                let hi = approx_ln(high_freq_hz);
                approx_exp(lo + ratio * (hi - lo))
            }
            BandSpacingMode::Erb => {
                let lo = hz_to_erb_rate(low_freq_hz);
                let hi = hz_to_erb_rate(high_freq_hz);
                erb_rate_to_hz(lo + ratio * (hi - lo))
            }
            BandSpacingMode::Mel => {
                let lo = hz_to_mel(low_freq_hz);
                let hi = hz_to_mel(high_freq_hz);
                mel_to_hz(lo + ratio * (hi - lo))
            }
        };
        freqs[idx] = sanitize_f64(freq);
        idx += 1;
    }
    freqs
}

#[derive(Debug, Clone, Copy)]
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
    const fn zeroed() -> Self {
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

    fn set_bandpass(&mut self, sample_rate_hz: f64, center_freq_hz: f64, q: f64) {
        let safe_freq = center_freq_hz.clamp(20.0, sample_rate_hz * 0.47);
        let safe_q = q.clamp(0.25, 40.0);
        let omega = TWO_PI * safe_freq / sample_rate_hz;
        let sin_w = approx_sin(omega);
        let cos_w = approx_cos(omega);
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        self.b0 = alpha * inv_a0;
        self.b1 = 0.0;
        self.b2 = -alpha * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_highpass(&mut self, sample_rate_hz: f64, cutoff_hz: f64, q: f64) {
        let safe_freq = cutoff_hz.clamp(20.0, sample_rate_hz * 0.47);
        let safe_q = q.clamp(0.25, 40.0);
        let omega = TWO_PI * safe_freq / sample_rate_hz;
        let sin_w = approx_sin(omega);
        let cos_w = approx_cos(omega);
        let alpha = sin_w / (2.0 * safe_q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        self.b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.b1 = -(1.0 + cos_w) * inv_a0;
        self.b2 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = sanitize_f64(self.b0 * x + self.z1);
        self.z1 = sanitize_f64(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_f64(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct BandFilterCascade {
    stages: [BiquadFilter; MAX_STAGES],
    active_stages: usize,
}

impl BandFilterCascade {
    const fn zeroed() -> Self {
        Self {
            stages: [BiquadFilter::zeroed(); MAX_STAGES],
            active_stages: 1,
        }
    }

    fn configure_bandpass(
        &mut self,
        sample_rate_hz: f64,
        center_freq_hz: f64,
        q: f64,
        slope: FilterSlope,
    ) {
        self.active_stages = slope.stage_count();
        let mut idx = 0;
        while idx < MAX_STAGES {
            self.stages[idx].set_bandpass(sample_rate_hz, center_freq_hz, q);
            idx += 1;
        }
    }

    fn reset(&mut self) {
        let mut idx = 0;
        while idx < MAX_STAGES {
            self.stages[idx].reset();
            idx += 1;
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        let mut signal = input;
        let mut idx = 0;
        while idx < self.active_stages {
            signal = self.stages[idx].process(signal);
            idx += 1;
        }
        signal
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeFollower {
    peak_state: f64,
    rms_sq_state: f64,
    current_value: f64,
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
    floor_lin: f64,
    mode: EnvelopeDetectorMode,
}

impl EnvelopeFollower {
    const fn zeroed() -> Self {
        Self {
            peak_state: 0.0,
            rms_sq_state: 0.0,
            current_value: 0.0,
            attack_coeff: 0.99,
            release_coeff: 0.999,
            rms_coeff: 0.995,
            floor_lin: 0.001,
            mode: EnvelopeDetectorMode::Peak,
        }
    }

    fn configure(
        &mut self,
        sample_rate_hz: f64,
        attack_ms: f64,
        release_ms: f64,
        floor_db: f64,
        mode: EnvelopeDetectorMode,
    ) {
        let attack_sec = (attack_ms * 0.001).max(0.000_05);
        let release_sec = (release_ms * 0.001).max(0.000_5);
        let rms_sec = (attack_sec + release_sec) * 0.25;
        self.attack_coeff = approx_exp(-1.0 / (attack_sec * sample_rate_hz));
        self.release_coeff = approx_exp(-1.0 / (release_sec * sample_rate_hz));
        self.rms_coeff = approx_exp(-1.0 / (rms_sec * sample_rate_hz));
        self.floor_lin = db_to_linear(floor_db);
        self.mode = mode;
    }

    fn reset(&mut self) {
        self.peak_state = 0.0;
        self.rms_sq_state = 0.0;
        self.current_value = 0.0;
    }

    fn update(&mut self, input: f64, freeze: bool) -> f64 {
        if freeze {
            return self.current_value;
        }
        let abs_val = sanitize_f64(input.abs());
        let coeff = if abs_val > self.peak_state {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.peak_state = sanitize_f64(coeff * self.peak_state + (1.0 - coeff) * abs_val);
        let sq = abs_val * abs_val;
        self.rms_sq_state =
            sanitize_f64(self.rms_coeff * self.rms_sq_state + (1.0 - self.rms_coeff) * sq);
        let rms_val = approx_sqrt(self.rms_sq_state);
        let raw_env = match self.mode {
            EnvelopeDetectorMode::Peak => self.peak_state,
            EnvelopeDetectorMode::Rms => rms_val,
            EnvelopeDetectorMode::Hybrid => 0.55 * self.peak_state + 0.45 * rms_val,
        };
        let gated = if raw_env < self.floor_lin {
            0.0
        } else {
            raw_env
        };
        self.current_value = sanitize_f64(gated);
        self.current_value
    }
}

pub struct VocoderChannelBankDsp {
    config: VocoderConfig,
    center_freqs_hz: [f64; MAX_BANDS],
    mod_filters: [BandFilterCascade; MAX_BANDS],
    car_filters: [BandFilterCascade; MAX_BANDS],
    env_followers: [EnvelopeFollower; MAX_BANDS],
    sibilance_mod_hpf: BiquadFilter,
    sibilance_car_hpf: BiquadFilter,
    sibilance_env: EnvelopeFollower,
    routing_matrix: [[f32; MAX_BANDS]; MAX_BANDS],
    band_gains: [f64; MAX_BANDS],
    band_mutes: [bool; MAX_BANDS],
    input_gain_lin: f64,
    output_gain_lin: f64,
    makeup_scale: f64,
    processed_frames: u64,
    modulator_peak_abs: f32,
    carrier_peak_abs: f32,
    output_peak_abs: f32,
    soft_clip_count: u64,
}

impl VocoderChannelBankDsp {
    pub fn new(config: VocoderConfig) -> Result<Self, VocoderError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            center_freqs_hz: [0.0; MAX_BANDS],
            mod_filters: [BandFilterCascade::zeroed(); MAX_BANDS],
            car_filters: [BandFilterCascade::zeroed(); MAX_BANDS],
            env_followers: [EnvelopeFollower::zeroed(); MAX_BANDS],
            sibilance_mod_hpf: BiquadFilter::zeroed(),
            sibilance_car_hpf: BiquadFilter::zeroed(),
            sibilance_env: EnvelopeFollower::zeroed(),
            routing_matrix: [[0.0; MAX_BANDS]; MAX_BANDS],
            band_gains: [1.0; MAX_BANDS],
            band_mutes: [false; MAX_BANDS],
            input_gain_lin: 1.0,
            output_gain_lin: 1.0,
            makeup_scale: 1.0,
            processed_frames: 0,
            modulator_peak_abs: 0.0,
            carrier_peak_abs: 0.0,
            output_peak_abs: 0.0,
            soft_clip_count: 0,
        };
        dsp.apply_config_internal(true);
        Ok(dsp)
    }

    pub fn from_preset(preset: VocoderPreset, sample_rate_hz: f64) -> Result<Self, VocoderError> {
        Self::new(preset.build_config(sample_rate_hz))
    }

    pub fn reconfigure(&mut self, config: VocoderConfig) -> Result<(), VocoderError> {
        config.validate()?;
        let preserve_custom = matches!(config.matrix_mode, MatrixRoutingMode::Custom);
        self.config = config;
        self.apply_config_internal(!preserve_custom);
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut idx = 0;
        while idx < MAX_BANDS {
            self.mod_filters[idx].reset();
            self.car_filters[idx].reset();
            self.env_followers[idx].reset();
            idx += 1;
        }
        self.sibilance_mod_hpf.reset();
        self.sibilance_car_hpf.reset();
        self.sibilance_env.reset();
        self.processed_frames = 0;
        self.modulator_peak_abs = 0.0;
        self.carrier_peak_abs = 0.0;
        self.output_peak_abs = 0.0;
        self.soft_clip_count = 0;
    }

    pub fn config(&self) -> &VocoderConfig {
        &self.config
    }

    pub fn band_center_freqs(&self) -> &[f64; MAX_BANDS] {
        &self.center_freqs_hz
    }

    pub fn set_freeze_envelope(&mut self, freeze: bool) {
        self.config.freeze_envelope = freeze;
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn set_band_gain_db(&mut self, band: usize, gain_db: f64) -> Result<(), VocoderError> {
        if band >= self.config.band_count {
            return Err(VocoderError::InvalidBandIndex);
        }
        if !gain_db.is_finite() || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
            return Err(VocoderError::InvalidBandGain);
        }
        self.band_gains[band] = db_to_linear(gain_db);
        Ok(())
    }

    pub fn set_band_mute(&mut self, band: usize, muted: bool) -> Result<(), VocoderError> {
        if band >= self.config.band_count {
            return Err(VocoderError::InvalidBandIndex);
        }
        self.band_mutes[band] = muted;
        Ok(())
    }

    pub fn set_matrix_weight(
        &mut self,
        mod_band: usize,
        car_band: usize,
        weight: f32,
    ) -> Result<(), VocoderError> {
        if mod_band >= self.config.band_count || car_band >= self.config.band_count {
            return Err(VocoderError::InvalidBandIndex);
        }
        if !weight.is_finite() || weight < -2.0 || weight > 2.0 {
            return Err(VocoderError::InvalidMatrixWeight);
        }
        self.routing_matrix[mod_band][car_band] = weight;
        self.config.matrix_mode = MatrixRoutingMode::Custom;
        Ok(())
    }

    pub fn matrix_weight(&self, mod_band: usize, car_band: usize) -> Result<f32, VocoderError> {
        if mod_band >= self.config.band_count || car_band >= self.config.band_count {
            return Err(VocoderError::InvalidBandIndex);
        }
        Ok(self.routing_matrix[mod_band][car_band])
    }

    pub fn latency_samples(&self) -> u32 {
        (self.config.filter_slope.stage_count() as u32) * 2
    }

    pub fn process_sample(&mut self, modulator: f32, carrier: f32) -> f32 {
        let mod_in = sanitize_sample(modulator);
        let car_in = sanitize_sample(carrier);

        let mod_abs = mod_in.abs();
        if mod_abs > self.modulator_peak_abs {
            self.modulator_peak_abs = mod_abs;
        }
        let car_abs = car_in.abs();
        if car_abs > self.carrier_peak_abs {
            self.carrier_peak_abs = car_abs;
        }

        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypass {
            if car_abs > self.output_peak_abs {
                self.output_peak_abs = car_abs;
            }
            return car_in;
        }

        let mod_scaled = (mod_in as f64) * self.input_gain_lin;
        let car_f64 = car_in as f64;
        let band_count = self.config.band_count;
        let freeze = self.config.freeze_envelope;

        let mut env_buf = [0.0; MAX_BANDS];
        let mut car_buf = [0.0; MAX_BANDS];
        let mut idx = 0;
        while idx < band_count {
            let mod_band = self.mod_filters[idx].process(mod_scaled);
            env_buf[idx] = self.env_followers[idx].update(mod_band, freeze);
            car_buf[idx] = self.car_filters[idx].process(car_f64);
            idx += 1;
        }

        let sib_mod = self.sibilance_mod_hpf.process(mod_scaled);
        let sib_env = self.sibilance_env.update(sib_mod, freeze);
        let sib_car = self.sibilance_car_hpf.process(car_f64);

        let mut wet_sum = 0.0;
        let mut c_idx = 0;
        while c_idx < band_count {
            if !self.band_mutes[c_idx] {
                let mut weighted_env = 0.0;
                let mut m_idx = 0;
                while m_idx < band_count {
                    let w = self.routing_matrix[m_idx][c_idx] as f64;
                    if w != 0.0 {
                        weighted_env += env_buf[m_idx] * w;
                    }
                    m_idx += 1;
                }
                wet_sum += car_buf[c_idx] * weighted_env * self.band_gains[c_idx];
            }
            c_idx += 1;
        }

        wet_sum += sib_car * sib_env * self.config.sibilance_enhance * 1.5;
        let mut wet_out = wet_sum * self.makeup_scale * self.output_gain_lin;
        if wet_out.abs() > 1.0 {
            self.soft_clip_count = self.soft_clip_count.saturating_add(1);
            wet_out = approx_tanh(wet_out);
        }

        let mixed = car_f64 * (1.0 - self.config.wet_mix) + wet_out * self.config.wet_mix;
        let out_sample = sanitize_sample(mixed as f32);
        let out_abs = out_sample.abs();
        if out_abs > self.output_peak_abs {
            self.output_peak_abs = out_abs;
        }
        out_sample
    }

    pub fn process_stereo_sample(
        &mut self,
        mod_l: f32,
        mod_r: f32,
        car_l: f32,
        car_r: f32,
    ) -> (f32, f32) {
        let mod_mono = 0.5 * (sanitize_sample(mod_l) + sanitize_sample(mod_r));
        let car_mono = 0.5 * (sanitize_sample(car_l) + sanitize_sample(car_r));
        let processed = self.process_sample(mod_mono, car_mono);
        (processed, processed)
    }

    pub fn process_block(
        &mut self,
        modulator: &[f32],
        carrier: &[f32],
        output: &mut [f32],
    ) -> Result<(), VocoderError> {
        if modulator.len() != carrier.len() || modulator.len() != output.len() {
            return Err(VocoderError::BlockLengthMismatch);
        }
        let mut idx = 0;
        while idx < output.len() {
            output[idx] = self.process_sample(modulator[idx], carrier[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> VocoderTelemetry {
        let band_count = self.config.band_count;
        let mut band_envelopes = [0.0; MAX_BANDS];
        let mut env_sum = 0.0;
        let mut env_max = 0.0;
        let mut idx = 0;
        while idx < band_count {
            let val = sanitize_sample(self.env_followers[idx].current_value as f32);
            band_envelopes[idx] = val;
            env_sum += val;
            if val > env_max {
                env_max = val;
            }
            idx += 1;
        }
        let mean_envelope = if band_count > 0 {
            env_sum / (band_count as f32)
        } else {
            0.0
        };
        VocoderTelemetry {
            processed_frames: self.processed_frames,
            active_bands: band_count,
            modulator_peak_abs: self.modulator_peak_abs,
            carrier_peak_abs: self.carrier_peak_abs,
            output_peak_abs: self.output_peak_abs,
            mean_envelope,
            max_envelope: env_max,
            sibilance_level: sanitize_sample(self.sibilance_env.current_value as f32),
            soft_clip_count: self.soft_clip_count,
            latency_samples: self.latency_samples(),
            band_envelopes,
            band_center_freqs_hz: self.center_freqs_hz,
        }
    }

    fn apply_config_internal(&mut self, rebuild_matrix: bool) {
        self.center_freqs_hz = compute_band_centers(
            self.config.band_count,
            self.config.low_freq_hz,
            self.config.high_freq_hz,
            self.config.spacing_mode,
        );
        self.input_gain_lin = db_to_linear(self.config.input_gain_db);
        self.output_gain_lin = db_to_linear(self.config.output_gain_db);
        self.makeup_scale = if self.config.makeup_auto_scale {
            approx_sqrt(self.config.band_count as f64) * 1.4
        } else {
            1.0
        };

        let mut idx = 0;
        while idx < self.config.band_count {
            let freq = self.center_freqs_hz[idx];
            self.mod_filters[idx].configure_bandpass(
                self.config.sample_rate_hz,
                freq,
                self.config.filter_q,
                self.config.filter_slope,
            );
            self.car_filters[idx].configure_bandpass(
                self.config.sample_rate_hz,
                freq,
                self.config.filter_q,
                self.config.filter_slope,
            );
            self.env_followers[idx].configure(
                self.config.sample_rate_hz,
                self.config.attack_ms,
                self.config.release_ms,
                self.config.envelope_floor_db,
                self.config.detector_mode,
            );
            idx += 1;
        }

        let sib_freq = SIBILANCE_HPF_HZ.min(self.config.sample_rate_hz * 0.42);
        self.sibilance_mod_hpf
            .set_highpass(self.config.sample_rate_hz, sib_freq, SIBILANCE_HPF_Q);
        self.sibilance_car_hpf
            .set_highpass(self.config.sample_rate_hz, sib_freq, SIBILANCE_HPF_Q);
        self.sibilance_env.configure(
            self.config.sample_rate_hz,
            self.config.attack_ms.min(3.0),
            self.config.release_ms.min(35.0),
            self.config.envelope_floor_db,
            EnvelopeDetectorMode::Peak,
        );

        if rebuild_matrix {
            self.rebuild_routing_matrix();
        }
    }

    fn rebuild_routing_matrix(&mut self) {
        let mut r = 0;
        while r < MAX_BANDS {
            let mut c = 0;
            while c < MAX_BANDS {
                self.routing_matrix[r][c] = 0.0;
                c += 1;
            }
            r += 1;
        }

        let count = self.config.band_count;
        match self.config.matrix_mode {
            MatrixRoutingMode::Identity => {
                let mut idx = 0;
                while idx < count {
                    self.routing_matrix[idx][idx] = 1.0;
                    idx += 1;
                }
            }
            MatrixRoutingMode::ReverseMirror => {
                let mut idx = 0;
                while idx < count {
                    self.routing_matrix[idx][count - 1 - idx] = 1.0;
                    idx += 1;
                }
            }
            MatrixRoutingMode::FormantShift => {
                let ratio = approx_pow(2.0, self.config.formant_shift_semitones / 12.0);
                let mut m_idx = 0;
                while m_idx < count {
                    let target_freq = self.center_freqs_hz[m_idx] * ratio;
                    if target_freq <= self.center_freqs_hz[0] {
                        self.routing_matrix[m_idx][0] = 1.0;
                    } else if target_freq >= self.center_freqs_hz[count - 1] {
                        self.routing_matrix[m_idx][count - 1] = 1.0;
                    } else {
                        let mut c_idx = 0;
                        while c_idx + 1 < count {
                            let f0 = self.center_freqs_hz[c_idx];
                            let f1 = self.center_freqs_hz[c_idx + 1];
                            if target_freq >= f0 && target_freq <= f1 {
                                let span = (f1 - f0).max(1.0);
                                let alpha = ((target_freq - f0) / span) as f32;
                                self.routing_matrix[m_idx][c_idx] = 1.0 - alpha;
                                self.routing_matrix[m_idx][c_idx + 1] = alpha;
                                break;
                            }
                            c_idx += 1;
                        }
                    }
                    m_idx += 1;
                }
            }
            MatrixRoutingMode::Custom => {}
        }
    }
}
