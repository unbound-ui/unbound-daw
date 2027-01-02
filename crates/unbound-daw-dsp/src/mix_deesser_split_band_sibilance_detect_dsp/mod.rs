#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = 3.14159265358979323846;
const TAU: f64 = 6.28318530717958647692;
const HALF_PI: f64 = 1.57079632679489661923;
const LN_2: f64 = 0.69314718055994530942;
const LN_10: f64 = 2.30258509299404568402;
const BUTTERWORTH_Q: f64 = 0.70710678118654752440;
const MIN_LEVEL: f64 = 1.0e-12;
const FLOOR_DB: f64 = -120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeEsserError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidQ,
    InvalidThreshold,
    InvalidRatio,
    InvalidKnee,
    InvalidMaxReduction,
    InvalidTimeMs,
    InvalidHfEmphasis,
    InvalidMix,
    InvalidOutputTrim,
    BufferLengthMismatch,
    NonFiniteSample,
}

impl DeEsserError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000Hz 至 384000Hz 之间",
            Self::InvalidFrequency => "分频或检测频率无效，必须位于合法奈奎斯特区间内",
            Self::InvalidQ => "滤波器 Q 值无效，必须在 0.3 至 12.0 之间",
            Self::InvalidThreshold => "门限阈值无效，必须在 -60dB 至 0dB 之间",
            Self::InvalidRatio => "压缩比率无效，必须在 1.0 至 20.0 之间",
            Self::InvalidKnee => "软拐点宽度无效，必须在 0dB 至 24dB 之间",
            Self::InvalidMaxReduction => "最大衰减量无效，必须在 0dB 至 30dB 之间",
            Self::InvalidTimeMs => "起振、释放或保持时间参数无效",
            Self::InvalidHfEmphasis => "高频侧链加重增益无效，必须在 -12dB 至 12dB 之间",
            Self::InvalidMix => "干湿比混合系数无效，必须在 0.0 至 1.0 之间",
            Self::InvalidOutputTrim => "输出修剪增益无效，必须在 -24dB 至 12dB 之间",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
            Self::NonFiniteSample => "检测到非有限音频采样值（NaN 或无穷大）",
        }
    }
}

impl fmt::Display for DeEsserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeEsserMode {
    SplitBand,
    WideBand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectionFilterMode {
    BandPass,
    HighShelf,
    HighPass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidechainSource {
    Internal,
    External,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeEsserConfig {
    pub sample_rate_hz: f64,
    pub crossover_freq_hz: f64,
    pub detect_freq_hz: f64,
    pub detect_q: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub max_reduction_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub hold_ms: f64,
    pub hf_emphasis_db: f64,
    pub mix: f64,
    pub output_trim_db: f64,
    pub mode: DeEsserMode,
    pub detect_mode: DetectionFilterMode,
    pub listen_sidechain: bool,
    pub adaptive_ratio: bool,
}

impl Default for DeEsserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            crossover_freq_hz: 4_500.0,
            detect_freq_hz: 6_800.0,
            detect_q: 1.8,
            threshold_db: -24.0,
            ratio: 4.0,
            knee_db: 6.0,
            max_reduction_db: 12.0,
            attack_ms: 1.2,
            release_ms: 45.0,
            hold_ms: 8.0,
            hf_emphasis_db: 0.0,
            mix: 1.0,
            output_trim_db: 0.0,
            mode: DeEsserMode::SplitBand,
            detect_mode: DetectionFilterMode::BandPass,
            listen_sidechain: false,
            adaptive_ratio: false,
        }
    }
}

impl DeEsserConfig {
    pub fn validate(&self) -> Result<(), DeEsserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(DeEsserError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * 0.475;
        if !self.crossover_freq_hz.is_finite()
            || self.crossover_freq_hz < 1_000.0
            || self.crossover_freq_hz > max_freq
        {
            return Err(DeEsserError::InvalidFrequency);
        }
        if !self.detect_freq_hz.is_finite()
            || self.detect_freq_hz < 1_500.0
            || self.detect_freq_hz > max_freq
        {
            return Err(DeEsserError::InvalidFrequency);
        }
        if !self.detect_q.is_finite() || self.detect_q < 0.3 || self.detect_q > 12.0 {
            return Err(DeEsserError::InvalidQ);
        }
        if !self.threshold_db.is_finite() || self.threshold_db < -60.0 || self.threshold_db > 0.0 {
            return Err(DeEsserError::InvalidThreshold);
        }
        if !self.ratio.is_finite() || self.ratio < 1.0 || self.ratio > 20.0 {
            return Err(DeEsserError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < 0.0 || self.knee_db > 24.0 {
            return Err(DeEsserError::InvalidKnee);
        }
        if !self.max_reduction_db.is_finite()
            || self.max_reduction_db < 0.0
            || self.max_reduction_db > 30.0
        {
            return Err(DeEsserError::InvalidMaxReduction);
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.05 || self.attack_ms > 50.0 {
            return Err(DeEsserError::InvalidTimeMs);
        }
        if !self.release_ms.is_finite() || self.release_ms < 1.0 || self.release_ms > 500.0 {
            return Err(DeEsserError::InvalidTimeMs);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 || self.hold_ms > 100.0 {
            return Err(DeEsserError::InvalidTimeMs);
        }
        if !self.hf_emphasis_db.is_finite()
            || self.hf_emphasis_db < -12.0
            || self.hf_emphasis_db > 12.0
        {
            return Err(DeEsserError::InvalidHfEmphasis);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(DeEsserError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < -24.0
            || self.output_trim_db > 12.0
        {
            return Err(DeEsserError::InvalidOutputTrim);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoDeEsserFrameResult {
    pub left: f64,
    pub right: f64,
    pub gain_reduction_db: f64,
    pub sidechain_level_db: f64,
    pub sibilance_active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct DeEsserTelemetry {
    pub processed_frames: u64,
    pub sibilant_frames: u64,
    pub peak_reduction_db: f64,
    pub last_reduction_db: f64,
    pub peak_sidechain_db: f64,
    pub average_reduction_db: f64,
    pub sibilance_duty_ratio: f64,
}

#[derive(Clone, Copy, Debug)]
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

    fn low_pass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TAU * clamp_f64(freq_hz / sample_rate_hz, 1.0e-5, 0.49);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (one_minus_cos * 0.5) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (one_minus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn high_pass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TAU * clamp_f64(freq_hz / sample_rate_hz, 1.0e-5, 0.49);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (one_plus_cos * 0.5) * inv_a0,
            b1: (-one_plus_cos) * inv_a0,
            b2: (one_plus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn band_pass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TAU * clamp_f64(freq_hz / sample_rate_hz, 1.0e-5, 0.49);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: alpha * inv_a0,
            b1: 0.0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn high_shelf(sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-6 {
            return Self::identity();
        }
        let a = pow10_f64(gain_db / 40.0);
        let omega = TAU * clamp_f64(freq_hz / sample_rate_hz, 1.0e-5, 0.49);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let a_plus_1 = a + 1.0;
        let a_minus_1 = a - 1.0;
        let a0 = a_plus_1 - a_minus_1 * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (a * (a_plus_1 + a_minus_1 * cos_w + two_sqrt_a_alpha)) * inv_a0,
            b1: (-2.0 * a * (a_minus_1 + a_plus_1 * cos_w)) * inv_a0,
            b2: (a * (a_plus_1 + a_minus_1 * cos_w - two_sqrt_a_alpha)) * inv_a0,
            a1: (2.0 * (a_minus_1 - a_plus_1 * cos_w)) * inv_a0,
            a2: (a_plus_1 - a_minus_1 * cos_w - two_sqrt_a_alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * out + self.z2;
        self.z2 = self.b2 * input - self.a2 * out;
        out
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn copy_coeffs_from(&mut self, src: &Biquad) {
        self.b0 = src.b0;
        self.b1 = src.b1;
        self.b2 = src.b2;
        self.a1 = src.a1;
        self.a2 = src.a2;
    }
}

#[derive(Clone, Copy, Debug)]
struct LinkwitzRiley4 {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
}

impl LinkwitzRiley4 {
    fn new(sample_rate_hz: f64, crossover_freq_hz: f64) -> Self {
        let lp = Biquad::low_pass(sample_rate_hz, crossover_freq_hz, BUTTERWORTH_Q);
        let hp = Biquad::high_pass(sample_rate_hz, crossover_freq_hz, BUTTERWORTH_Q);
        Self {
            lp1: lp,
            lp2: lp,
            hp1: hp,
            hp2: hp,
        }
    }

    fn update(&mut self, sample_rate_hz: f64, crossover_freq_hz: f64) {
        let lp = Biquad::low_pass(sample_rate_hz, crossover_freq_hz, BUTTERWORTH_Q);
        let hp = Biquad::high_pass(sample_rate_hz, crossover_freq_hz, BUTTERWORTH_Q);
        self.lp1.copy_coeffs_from(&lp);
        self.lp2.copy_coeffs_from(&lp);
        self.hp1.copy_coeffs_from(&hp);
        self.hp2.copy_coeffs_from(&hp);
    }

    fn split(&mut self, input: f64) -> (f64, f64) {
        let low = self.lp2.process(self.lp1.process(input));
        let high = self.hp2.process(self.hp1.process(input));
        (low, high)
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }
}

#[derive(Clone, Debug)]
pub struct SplitBandDeEsser {
    config: DeEsserConfig,
    lr_left: LinkwitzRiley4,
    lr_right: LinkwitzRiley4,
    detect_left: Biquad,
    detect_right: Biquad,
    emphasis_left: Biquad,
    emphasis_right: Biquad,
    env_level: f64,
    gain_smooth: f64,
    attack_coeff: f64,
    release_coeff: f64,
    env_attack_coeff: f64,
    env_release_coeff: f64,
    hold_samples: u32,
    hold_counter: u32,
    output_trim_lin: f64,
    telemetry: DeEsserTelemetry,
    reduction_sum_db: f64,
}

impl SplitBandDeEsser {
    pub fn new(config: DeEsserConfig) -> Result<Self, DeEsserError> {
        config.validate()?;
        let lr_left = LinkwitzRiley4::new(config.sample_rate_hz, config.crossover_freq_hz);
        let lr_right = LinkwitzRiley4::new(config.sample_rate_hz, config.crossover_freq_hz);
        let detect_proto = build_detect_filter(&config);
        let emphasis_proto = Biquad::high_shelf(
            config.sample_rate_hz,
            config.crossover_freq_hz,
            BUTTERWORTH_Q,
            config.hf_emphasis_db,
        );
        let (attack_coeff, release_coeff, env_attack_coeff, env_release_coeff, hold_samples) =
            compute_time_coeffs(&config);
        Ok(Self {
            config,
            lr_left,
            lr_right,
            detect_left: detect_proto,
            detect_right: detect_proto,
            emphasis_left: emphasis_proto,
            emphasis_right: emphasis_proto,
            env_level: 0.0,
            gain_smooth: 1.0,
            attack_coeff,
            release_coeff,
            env_attack_coeff,
            env_release_coeff,
            hold_samples,
            hold_counter: 0,
            output_trim_lin: db_to_linear(config.output_trim_db),
            telemetry: DeEsserTelemetry {
                processed_frames: 0,
                sibilant_frames: 0,
                peak_reduction_db: 0.0,
                last_reduction_db: 0.0,
                peak_sidechain_db: FLOOR_DB,
                average_reduction_db: 0.0,
                sibilance_duty_ratio: 0.0,
            },
            reduction_sum_db: 0.0,
        })
    }

    pub fn config(&self) -> &DeEsserConfig {
        &self.config
    }

    pub fn telemetry(&self) -> DeEsserTelemetry {
        self.telemetry
    }

    pub fn update_config(&mut self, config: DeEsserConfig) -> Result<(), DeEsserError> {
        config.validate()?;
        self.lr_left
            .update(config.sample_rate_hz, config.crossover_freq_hz);
        self.lr_right
            .update(config.sample_rate_hz, config.crossover_freq_hz);
        let detect_proto = build_detect_filter(&config);
        self.detect_left.copy_coeffs_from(&detect_proto);
        self.detect_right.copy_coeffs_from(&detect_proto);
        let emphasis_proto = Biquad::high_shelf(
            config.sample_rate_hz,
            config.crossover_freq_hz,
            BUTTERWORTH_Q,
            config.hf_emphasis_db,
        );
        self.emphasis_left.copy_coeffs_from(&emphasis_proto);
        self.emphasis_right.copy_coeffs_from(&emphasis_proto);
        let (attack_coeff, release_coeff, env_attack_coeff, env_release_coeff, hold_samples) =
            compute_time_coeffs(&config);
        self.attack_coeff = attack_coeff;
        self.release_coeff = release_coeff;
        self.env_attack_coeff = env_attack_coeff;
        self.env_release_coeff = env_release_coeff;
        self.hold_samples = hold_samples;
        self.output_trim_lin = db_to_linear(config.output_trim_db);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.lr_left.reset();
        self.lr_right.reset();
        self.detect_left.reset();
        self.detect_right.reset();
        self.emphasis_left.reset();
        self.emphasis_right.reset();
        self.env_level = 0.0;
        self.gain_smooth = 1.0;
        self.hold_counter = 0;
        self.reduction_sum_db = 0.0;
        self.telemetry = DeEsserTelemetry {
            processed_frames: 0,
            sibilant_frames: 0,
            peak_reduction_db: 0.0,
            last_reduction_db: 0.0,
            peak_sidechain_db: FLOOR_DB,
            average_reduction_db: 0.0,
            sibilance_duty_ratio: 0.0,
        };
    }

    pub fn process_sample_stereo(
        &mut self,
        left: f64,
        right: f64,
    ) -> Result<StereoDeEsserFrameResult, DeEsserError> {
        self.process_sample_stereo_with_sidechain(left, right, left, right)
    }

    pub fn process_sample_mono(&mut self, sample: f64) -> Result<(f64, f64), DeEsserError> {
        let res = self.process_sample_stereo(sample, sample)?;
        Ok((res.left, res.gain_reduction_db))
    }

    pub fn process_sample_stereo_with_sidechain(
        &mut self,
        left: f64,
        right: f64,
        sidechain_left: f64,
        sidechain_right: f64,
    ) -> Result<StereoDeEsserFrameResult, DeEsserError> {
        if !left.is_finite()
            || !right.is_finite()
            || !sidechain_left.is_finite()
            || !sidechain_right.is_finite()
        {
            return Err(DeEsserError::NonFiniteSample);
        }

        let sc_emph_l = self.emphasis_left.process(sidechain_left);
        let sc_emph_r = self.emphasis_right.process(sidechain_right);
        let sc_l = self.detect_left.process(sc_emph_l);
        let sc_r = self.detect_right.process(sc_emph_r);

        let sc_peak = max_f64(abs_f64(sc_l), abs_f64(sc_r));
        let sc_rms = sqrt_f64(0.5 * (sc_l * sc_l + sc_r * sc_r));
        let detector_in = 0.65 * sc_peak + 0.35 * sc_rms;

        if detector_in > self.env_level {
            self.env_level = self.env_attack_coeff * self.env_level
                + (1.0 - self.env_attack_coeff) * detector_in;
        } else {
            self.env_level = self.env_release_coeff * self.env_level
                + (1.0 - self.env_release_coeff) * detector_in;
        }

        let sidechain_level_db = linear_to_db(self.env_level);
        let target_reduction_db = compute_reduction_db(&self.config, sidechain_level_db);
        let target_gain = db_to_linear(-target_reduction_db);

        if target_gain < self.gain_smooth {
            self.gain_smooth =
                self.attack_coeff * self.gain_smooth + (1.0 - self.attack_coeff) * target_gain;
            self.hold_counter = self.hold_samples;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
        } else {
            self.gain_smooth =
                self.release_coeff * self.gain_smooth + (1.0 - self.release_coeff) * target_gain;
        }

        let applied_gain = clamp_f64(self.gain_smooth, db_to_linear(-30.0), 1.0);
        let gain_reduction_db = max_f64(0.0, -linear_to_db(applied_gain));
        let sibilance_active = gain_reduction_db > 0.25;

        let (wet_l, wet_r) = if self.config.listen_sidechain {
            (sc_l, sc_r)
        } else {
            match self.config.mode {
                DeEsserMode::SplitBand => {
                    let (low_l, high_l) = self.lr_left.split(left);
                    let (low_r, high_r) = self.lr_right.split(right);
                    (low_l + high_l * applied_gain, low_r + high_r * applied_gain)
                }
                DeEsserMode::WideBand => (left * applied_gain, right * applied_gain),
            }
        };

        let mix = self.config.mix;
        let dry_mix = 1.0 - mix;
        let out_l = (left * dry_mix + wet_l * mix) * self.output_trim_lin;
        let out_r = (right * dry_mix + wet_r * mix) * self.output_trim_lin;

        self.telemetry.processed_frames += 1;
        if sibilance_active {
            self.telemetry.sibilant_frames += 1;
        }
        self.telemetry.last_reduction_db = gain_reduction_db;
        if gain_reduction_db > self.telemetry.peak_reduction_db {
            self.telemetry.peak_reduction_db = gain_reduction_db;
        }
        if sidechain_level_db > self.telemetry.peak_sidechain_db {
            self.telemetry.peak_sidechain_db = sidechain_level_db;
        }
        self.reduction_sum_db += gain_reduction_db;
        let total_frames = self.telemetry.processed_frames as f64;
        self.telemetry.average_reduction_db = self.reduction_sum_db / total_frames;
        self.telemetry.sibilance_duty_ratio =
            (self.telemetry.sibilant_frames as f64) / total_frames;

        Ok(StereoDeEsserFrameResult {
            left: out_l,
            right: out_r,
            gain_reduction_db,
            sidechain_level_db,
            sibilance_active,
        })
    }

    pub fn process_block_stereo(
        &mut self,
        in_left: &[f64],
        in_right: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<f64, DeEsserError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(DeEsserError::BufferLengthMismatch);
        }
        let mut peak_gr = 0.0;
        for i in 0..len {
            let res = self.process_sample_stereo(in_left[i], in_right[i])?;
            out_left[i] = res.left;
            out_right[i] = res.right;
            if res.gain_reduction_db > peak_gr {
                peak_gr = res.gain_reduction_db;
            }
        }
        Ok(peak_gr)
    }

    pub fn process_block_stereo_with_sidechain(
        &mut self,
        in_left: &[f64],
        in_right: &[f64],
        sc_left: &[f64],
        sc_right: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<f64, DeEsserError> {
        let len = in_left.len();
        if in_right.len() != len
            || sc_left.len() != len
            || sc_right.len() != len
            || out_left.len() != len
            || out_right.len() != len
        {
            return Err(DeEsserError::BufferLengthMismatch);
        }
        let mut peak_gr = 0.0;
        for i in 0..len {
            let res = self.process_sample_stereo_with_sidechain(
                in_left[i],
                in_right[i],
                sc_left[i],
                sc_right[i],
            )?;
            out_left[i] = res.left;
            out_right[i] = res.right;
            if res.gain_reduction_db > peak_gr {
                peak_gr = res.gain_reduction_db;
            }
        }
        Ok(peak_gr)
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<f64, DeEsserError> {
        if input.len() != output.len() {
            return Err(DeEsserError::BufferLengthMismatch);
        }
        let mut peak_gr = 0.0;
        for i in 0..input.len() {
            let (sample, gr) = self.process_sample_mono(input[i])?;
            output[i] = sample;
            if gr > peak_gr {
                peak_gr = gr;
            }
        }
        Ok(peak_gr)
    }
}

fn build_detect_filter(config: &DeEsserConfig) -> Biquad {
    match config.detect_mode {
        DetectionFilterMode::BandPass => Biquad::band_pass(
            config.sample_rate_hz,
            config.detect_freq_hz,
            config.detect_q,
        ),
        DetectionFilterMode::HighShelf => Biquad::high_shelf(
            config.sample_rate_hz,
            config.detect_freq_hz,
            BUTTERWORTH_Q,
            6.0,
        ),
        DetectionFilterMode::HighPass => Biquad::high_pass(
            config.sample_rate_hz,
            config.detect_freq_hz,
            config.detect_q,
        ),
    }
}

fn compute_time_coeffs(config: &DeEsserConfig) -> (f64, f64, f64, f64, u32) {
    let attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
    let release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
    let env_attack_coeff =
        time_ms_to_coeff(max_f64(0.1, config.attack_ms * 0.5), config.sample_rate_hz);
    let env_release_coeff =
        time_ms_to_coeff(max_f64(2.0, config.release_ms * 0.6), config.sample_rate_hz);
    let hold_raw = config.hold_ms * 0.001 * config.sample_rate_hz;
    let hold_samples = if hold_raw <= 0.0 {
        0
    } else {
        floor_f64(hold_raw + 0.5) as u32
    };
    (
        attack_coeff,
        release_coeff,
        env_attack_coeff,
        env_release_coeff,
        hold_samples,
    )
}

fn compute_reduction_db(config: &DeEsserConfig, level_db: f64) -> f64 {
    if config.max_reduction_db <= 0.0 || config.ratio <= 1.0 {
        return 0.0;
    }
    let over_db = level_db - config.threshold_db;
    let knee = config.knee_db;
    let effective_ratio = if config.adaptive_ratio && over_db > 0.0 {
        clamp_f64(config.ratio + over_db * 0.25, 1.0, 20.0)
    } else {
        config.ratio
    };
    let slope = 1.0 - (1.0 / effective_ratio);
    let raw_reduction = if knee > 0.0 && over_db > -0.5 * knee && over_db < 0.5 * knee {
        let x = over_db + 0.5 * knee;
        slope * (x * x) / (2.0 * knee)
    } else if over_db > 0.0 {
        slope * over_db
    } else {
        0.0
    };
    clamp_f64(raw_reduction, 0.0, config.max_reduction_db)
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    min_f64(max_f64(x, lo), hi)
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    if (i as f64) > x {
        (i - 1) as f64
    } else {
        i as f64
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    let mut est = if x >= 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..16 {
        est = 0.5 * (est + x / est);
    }
    est
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let k = floor_f64((angle + HALF_PI) / PI);
    let r = angle - k * PI;
    let r2 = r * r;
    let mut s_term = r;
    let mut s = r;
    let mut c_term = 1.0;
    let mut c = 1.0;
    for i in 1..=10 {
        let d1 = (2 * i) as f64;
        let d2 = (2 * i + 1) as f64;
        c_term *= -r2 / ((d1 - 1.0) * d1);
        c += c_term;
        s_term *= -r2 / (d1 * d2);
        s += s_term;
    }
    let k_int = k as i64;
    if (k_int & 1) != 0 { (-s, -c) } else { (s, c) }
}

fn exp_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -80.0, 80.0);
    let k = floor_f64(clamped / LN_2 + 0.5);
    let r = clamped - k * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..=16 {
        term *= r / (i as f64);
        sum += term;
    }
    let mut k_int = k as i64;
    let mut scale = 1.0;
    if k_int > 0 {
        while k_int > 0 {
            scale *= 2.0;
            k_int -= 1;
        }
    } else {
        while k_int < 0 {
            scale *= 0.5;
            k_int += 1;
        }
    }
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return -1.0e9;
    }
    let mut m = x;
    let mut exp2_count: i64 = 0;
    while m >= 2.0 {
        m *= 0.5;
        exp2_count += 1;
    }
    while m < 0.5 {
        m *= 2.0;
        exp2_count -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    for i in 1..=16 {
        term *= y2;
        sum += term / ((2 * i + 1) as f64);
    }
    2.0 * sum + (exp2_count as f64) * LN_2
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn linear_to_db(linear: f64) -> f64 {
    let safe = max_f64(abs_f64(linear), MIN_LEVEL);
    20.0 * (ln_f64(safe) / LN_10)
}

fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

fn time_ms_to_coeff(ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = max_f64(1.0, ms * 0.001 * sample_rate_hz);
    exp_f64(-1.0 / samples)
}

#[cfg(test)]
mod tests;
