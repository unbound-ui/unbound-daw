#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, LN_10, PI};
use core::fmt;

const MAX_LOOKAHEAD_SAMPLES: usize = 256;
const LOOKAHEAD_RING_LEN: usize = MAX_LOOKAHEAD_SAMPLES + 1;
const MAX_CHANNELS: usize = 2;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_SPLIT_FREQ_HZ: f32 = 800.0;
const MAX_SPLIT_FREQ_HZ: f32 = 16_000.0;
const MIN_BAND_FREQ_HZ: f32 = 1_000.0;
const MAX_BAND_FREQ_HZ: f32 = 20_000.0;
const EPS_ENERGY: f64 = 1.0e-18;
const EPS_LIN: f32 = 1.0e-12;
const SILENCE_DB: f32 = -120.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeEsserError {
    InvalidSampleRate,
    InvalidSplitFrequency,
    InvalidBandRange,
    InvalidFilterQ,
    InvalidThreshold,
    InvalidRelativeThreshold,
    InvalidRelativeWeight,
    InvalidRatio,
    InvalidKnee,
    InvalidMaxReduction,
    InvalidEnvelopeTime,
    InvalidLookahead,
    InvalidStereoLink,
    InvalidMakeupGain,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl DeEsserError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidSplitFrequency => {
                "分频点频率无效，必须在 800 Hz 至 16000 Hz 且低于 0.45 倍采样率"
            }
            Self::InvalidBandRange => {
                "齿音检测频带范围无效，必须满足下限低于上限且低于 0.48 倍采样率"
            }
            Self::InvalidFilterQ => "检测滤波器品质因数无效，必须在 0.2 至 8.0 之间",
            Self::InvalidThreshold => "绝对阈值无效，必须在 -60 dB 至 0 dB 之间",
            Self::InvalidRelativeThreshold => "相对能量比阈值无效，必须在 -36 dB 至 12 dB 之间",
            Self::InvalidRelativeWeight => "相对能量权重无效，必须在 0.0 至 1.0 之间",
            Self::InvalidRatio => "压缩比率无效，必须在 1.0 至 20.0 之间",
            Self::InvalidKnee => "软拐点宽度无效，必须在 0 dB 至 24 dB 之间",
            Self::InvalidMaxReduction => "最大衰减量无效，必须在 0 dB 至 36 dB 之间",
            Self::InvalidEnvelopeTime => {
                "包络时间参数无效，启动时间 0.05-100 ms、保持 0-100 ms、释放 5-1000 ms"
            }
            Self::InvalidLookahead => "前瞻采样数无效，必须在 0 至 256 之间",
            Self::InvalidStereoLink => "立体声联动系数无效，必须在 0.0 至 1.0 之间",
            Self::InvalidMakeupGain => "补偿增益无效，必须在 -12 dB 至 12 dB 之间",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
            Self::NonFiniteInput => "检测到非有限输入采样值",
        }
    }
}

impl fmt::Display for DeEsserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DeEsserMode {
    #[default]
    SplitBand,
    Wideband,
    ListenSibilance,
    ListenRemoved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetectorMode {
    Absolute,
    RelativeRatio,
    #[default]
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeEsserConfig {
    pub sample_rate_hz: f32,
    pub split_freq_hz: f32,
    pub detect_low_hz: f32,
    pub detect_high_hz: f32,
    pub detect_q: f32,
    pub threshold_db: f32,
    pub relative_threshold_db: f32,
    pub relative_weight: f32,
    pub ratio: f32,
    pub knee_db: f32,
    pub max_reduction_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub lookahead_samples: usize,
    pub stereo_link: f32,
    pub makeup_gain_db: f32,
    pub mode: DeEsserMode,
    pub detector_mode: DetectorMode,
    pub bypass: bool,
}

impl Default for DeEsserConfig {
    fn default() -> Self {
        Self::vocal_preset(48_000.0)
    }
}

impl DeEsserConfig {
    pub fn vocal_preset(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            split_freq_hz: 4_200.0,
            detect_low_hz: 4_500.0,
            detect_high_hz: 10_500.0,
            detect_q: 1.2,
            threshold_db: -24.0,
            relative_threshold_db: -6.0,
            relative_weight: 0.7,
            ratio: 4.0,
            knee_db: 3.0,
            max_reduction_db: 12.0,
            attack_ms: 1.5,
            hold_ms: 2.0,
            release_ms: 45.0,
            lookahead_samples: 0,
            stereo_link: 1.0,
            makeup_gain_db: 0.0,
            mode: DeEsserMode::SplitBand,
            detector_mode: DetectorMode::Hybrid,
            bypass: false,
        }
    }

    pub fn master_bus_preset(sample_rate_hz: f32) -> Self {
        let nyquist_cap = sample_rate_hz * 0.45;
        let high_cap = sample_rate_hz * 0.46;
        Self {
            sample_rate_hz,
            split_freq_hz: clamp_f32(5_500.0, MIN_SPLIT_FREQ_HZ, nyquist_cap),
            detect_low_hz: 5_200.0,
            detect_high_hz: clamp_f32(12_000.0, 5_500.0, high_cap),
            detect_q: 0.9,
            threshold_db: -20.0,
            relative_threshold_db: -4.0,
            relative_weight: 0.65,
            ratio: 2.5,
            knee_db: 6.0,
            max_reduction_db: 6.0,
            attack_ms: 3.0,
            hold_ms: 1.5,
            release_ms: 60.0,
            lookahead_samples: 0,
            stereo_link: 1.0,
            makeup_gain_db: 0.0,
            mode: DeEsserMode::SplitBand,
            detector_mode: DetectorMode::Hybrid,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), DeEsserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DeEsserError::InvalidSampleRate);
        }
        let max_split = self.sample_rate_hz * 0.45;
        let split_upper = if max_split < MAX_SPLIT_FREQ_HZ {
            max_split
        } else {
            MAX_SPLIT_FREQ_HZ
        };
        if !self.split_freq_hz.is_finite()
            || self.split_freq_hz < MIN_SPLIT_FREQ_HZ
            || self.split_freq_hz > split_upper
        {
            return Err(DeEsserError::InvalidSplitFrequency);
        }
        let max_band = self.sample_rate_hz * 0.48;
        let band_upper = if max_band < MAX_BAND_FREQ_HZ {
            max_band
        } else {
            MAX_BAND_FREQ_HZ
        };
        if !self.detect_low_hz.is_finite()
            || !self.detect_high_hz.is_finite()
            || self.detect_low_hz < MIN_BAND_FREQ_HZ
            || self.detect_high_hz > band_upper
            || self.detect_low_hz >= self.detect_high_hz
        {
            return Err(DeEsserError::InvalidBandRange);
        }
        if !self.detect_q.is_finite() || self.detect_q < 0.2 || self.detect_q > 8.0 {
            return Err(DeEsserError::InvalidFilterQ);
        }
        if !self.threshold_db.is_finite() || self.threshold_db < -60.0 || self.threshold_db > 0.0 {
            return Err(DeEsserError::InvalidThreshold);
        }
        if !self.relative_threshold_db.is_finite()
            || self.relative_threshold_db < -36.0
            || self.relative_threshold_db > 12.0
        {
            return Err(DeEsserError::InvalidRelativeThreshold);
        }
        if !self.relative_weight.is_finite()
            || self.relative_weight < 0.0
            || self.relative_weight > 1.0
        {
            return Err(DeEsserError::InvalidRelativeWeight);
        }
        if !self.ratio.is_finite() || self.ratio < 1.0 || self.ratio > 20.0 {
            return Err(DeEsserError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < 0.0 || self.knee_db > 24.0 {
            return Err(DeEsserError::InvalidKnee);
        }
        if !self.max_reduction_db.is_finite()
            || self.max_reduction_db < 0.0
            || self.max_reduction_db > 36.0
        {
            return Err(DeEsserError::InvalidMaxReduction);
        }
        if !self.attack_ms.is_finite()
            || !self.hold_ms.is_finite()
            || !self.release_ms.is_finite()
            || self.attack_ms < 0.05
            || self.attack_ms > 100.0
            || self.hold_ms < 0.0
            || self.hold_ms > 100.0
            || self.release_ms < 5.0
            || self.release_ms > 1_000.0
        {
            return Err(DeEsserError::InvalidEnvelopeTime);
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(DeEsserError::InvalidLookahead);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(DeEsserError::InvalidStereoLink);
        }
        if !self.makeup_gain_db.is_finite()
            || self.makeup_gain_db < -12.0
            || self.makeup_gain_db > 12.0
        {
            return Err(DeEsserError::InvalidMakeupGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DeEsserTelemetry {
    pub sibilance_level_db: f32,
    pub reference_level_db: f32,
    pub relative_ratio_db: f32,
    pub gain_reduction_db: f32,
    pub peak_reduction_db: f32,
    pub sibilance_active: bool,
    pub active_ratio: f32,
    pub latency_samples: usize,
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

    fn set_lowpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let w0 = 2.0 * PI * clamp_f64(freq_hz, 10.0, sample_rate * 0.49) / sample_rate;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = (1.0 - cos_w0) * 0.5 * inv_a0;
        self.b1 = (1.0 - cos_w0) * inv_a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cos_w0 * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_highpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let w0 = 2.0 * PI * clamp_f64(freq_hz, 10.0, sample_rate * 0.49) / sample_rate;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = (1.0 + cos_w0) * 0.5 * inv_a0;
        self.b1 = -(1.0 + cos_w0) * inv_a0;
        self.b2 = self.b0;
        self.a1 = -2.0 * cos_w0 * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_bandpass(&mut self, sample_rate: f64, center_hz: f64, q: f64) {
        let w0 = 2.0 * PI * clamp_f64(center_hz, 20.0, sample_rate * 0.49) / sample_rate;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = alpha * inv_a0;
        self.b1 = 0.0;
        self.b2 = -alpha * inv_a0;
        self.a1 = -2.0 * cos_w0 * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if y.is_finite() {
            y
        } else {
            self.reset();
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct LinkwitzRiley4 {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
}

impl LinkwitzRiley4 {
    fn new(sample_rate: f64, split_freq_hz: f64) -> Self {
        let mut s = Self {
            lp1: Biquad::identity(),
            lp2: Biquad::identity(),
            hp1: Biquad::identity(),
            hp2: Biquad::identity(),
        };
        s.update(sample_rate, split_freq_hz);
        s
    }

    fn update(&mut self, sample_rate: f64, split_freq_hz: f64) {
        let q = core::f64::consts::FRAC_1_SQRT_2;
        self.lp1.set_lowpass(sample_rate, split_freq_hz, q);
        self.lp2.set_lowpass(sample_rate, split_freq_hz, q);
        self.hp1.set_highpass(sample_rate, split_freq_hz, q);
        self.hp2.set_highpass(sample_rate, split_freq_hz, q);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    fn split(&mut self, x: f64) -> (f64, f64) {
        let low = self.lp2.process(self.lp1.process(x));
        let high = self.hp2.process(self.hp1.process(x));
        (low, high)
    }
}

#[derive(Debug, Clone, Copy)]
struct SidechainFilter {
    hp: Biquad,
    lp: Biquad,
    bp: Biquad,
}

impl SidechainFilter {
    fn new(sample_rate: f64, low_hz: f64, high_hz: f64, q: f64) -> Self {
        let mut s = Self {
            hp: Biquad::identity(),
            lp: Biquad::identity(),
            bp: Biquad::identity(),
        };
        s.update(sample_rate, low_hz, high_hz, q);
        s
    }

    fn update(&mut self, sample_rate: f64, low_hz: f64, high_hz: f64, q: f64) {
        let butter_q = core::f64::consts::FRAC_1_SQRT_2;
        let center_hz = sqrt_f64(low_hz * high_hz);
        self.hp.set_highpass(sample_rate, low_hz, butter_q);
        self.lp.set_lowpass(sample_rate, high_hz, butter_q);
        self.bp.set_bandpass(sample_rate, center_hz, q);
    }

    fn reset(&mut self) {
        self.hp.reset();
        self.lp.reset();
        self.bp.reset();
    }

    fn process(&mut self, x: f64) -> f64 {
        let band = self.lp.process(self.hp.process(x));
        let focus = self.bp.process(x);
        0.5 * (band + focus)
    }
}

#[derive(Debug, Clone, Copy)]
struct DelayLine {
    buf: [f32; LOOKAHEAD_RING_LEN],
    write_idx: usize,
}

impl DelayLine {
    fn new() -> Self {
        Self {
            buf: [0.0; LOOKAHEAD_RING_LEN],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buf = [0.0; LOOKAHEAD_RING_LEN];
        self.write_idx = 0;
    }

    fn push_and_read(&mut self, sample: f32, delay_samples: usize) -> f32 {
        self.buf[self.write_idx] = sample;
        let d = if delay_samples > MAX_LOOKAHEAD_SAMPLES {
            MAX_LOOKAHEAD_SAMPLES
        } else {
            delay_samples
        };
        let read_idx = (self.write_idx + LOOKAHEAD_RING_LEN - d) % LOOKAHEAD_RING_LEN;
        let out = self.buf[read_idx];
        self.write_idx += 1;
        if self.write_idx >= LOOKAHEAD_RING_LEN {
            self.write_idx = 0;
        }
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    crossover: LinkwitzRiley4,
    sidechain: SidechainFilter,
    delay: DelayLine,
    sib_energy: f64,
    ref_energy: f64,
    gr_db: f64,
    hold_counter: usize,
    last_sib_db: f32,
    last_ref_db: f32,
    last_ratio_db: f32,
    last_sib_sample: f32,
}

impl ChannelState {
    fn new(cfg: &DeEsserConfig) -> Self {
        let sr = cfg.sample_rate_hz as f64;
        Self {
            crossover: LinkwitzRiley4::new(sr, cfg.split_freq_hz as f64),
            sidechain: SidechainFilter::new(
                sr,
                cfg.detect_low_hz as f64,
                cfg.detect_high_hz as f64,
                cfg.detect_q as f64,
            ),
            delay: DelayLine::new(),
            sib_energy: 0.0,
            ref_energy: 0.0,
            gr_db: 0.0,
            hold_counter: 0,
            last_sib_db: SILENCE_DB,
            last_ref_db: SILENCE_DB,
            last_ratio_db: 0.0,
            last_sib_sample: 0.0,
        }
    }

    fn update_filters(&mut self, cfg: &DeEsserConfig) {
        let sr = cfg.sample_rate_hz as f64;
        self.crossover.update(sr, cfg.split_freq_hz as f64);
        self.sidechain.update(
            sr,
            cfg.detect_low_hz as f64,
            cfg.detect_high_hz as f64,
            cfg.detect_q as f64,
        );
    }

    fn reset(&mut self) {
        self.crossover.reset();
        self.sidechain.reset();
        self.delay.reset();
        self.sib_energy = 0.0;
        self.ref_energy = 0.0;
        self.gr_db = 0.0;
        self.hold_counter = 0;
        self.last_sib_db = SILENCE_DB;
        self.last_ref_db = SILENCE_DB;
        self.last_ratio_db = 0.0;
        self.last_sib_sample = 0.0;
    }
}

pub struct SplitBandDeEsser {
    config: DeEsserConfig,
    channels: [ChannelState; MAX_CHANNELS],
    attack_coeff: f64,
    release_coeff: f64,
    energy_attack_coeff: f64,
    energy_release_coeff: f64,
    hold_samples: usize,
    makeup_lin: f32,
    peak_reduction_db: f32,
    telemetry: DeEsserTelemetry,
}

impl SplitBandDeEsser {
    pub fn new(config: DeEsserConfig) -> Result<Self, DeEsserError> {
        config.validate()?;
        let mut s = Self {
            config,
            channels: [ChannelState::new(&config), ChannelState::new(&config)],
            attack_coeff: 0.0,
            release_coeff: 0.0,
            energy_attack_coeff: 0.0,
            energy_release_coeff: 0.0,
            hold_samples: 0,
            makeup_lin: 1.0,
            peak_reduction_db: 0.0,
            telemetry: DeEsserTelemetry {
                sibilance_level_db: SILENCE_DB,
                reference_level_db: SILENCE_DB,
                relative_ratio_db: 0.0,
                gain_reduction_db: 0.0,
                peak_reduction_db: 0.0,
                sibilance_active: false,
                active_ratio: 0.0,
                latency_samples: config.lookahead_samples,
            },
        };
        s.recompute_coeffs();
        Ok(s)
    }

    pub fn set_config(&mut self, config: DeEsserConfig) -> Result<(), DeEsserError> {
        config.validate()?;
        self.config = config;
        for ch in &mut self.channels {
            ch.update_filters(&self.config);
        }
        self.recompute_coeffs();
        self.telemetry.latency_samples = self.config.lookahead_samples;
        Ok(())
    }

    pub fn config(&self) -> DeEsserConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    pub fn telemetry(&self) -> DeEsserTelemetry {
        self.telemetry
    }

    pub fn reset_peak_hold(&mut self) {
        self.peak_reduction_db = 0.0;
        self.telemetry.peak_reduction_db = 0.0;
    }

    pub fn reset(&mut self) {
        for ch in &mut self.channels {
            ch.reset();
        }
        self.peak_reduction_db = 0.0;
        self.telemetry = DeEsserTelemetry {
            sibilance_level_db: SILENCE_DB,
            reference_level_db: SILENCE_DB,
            relative_ratio_db: 0.0,
            gain_reduction_db: 0.0,
            peak_reduction_db: 0.0,
            sibilance_active: false,
            active_ratio: 0.0,
            latency_samples: self.config.lookahead_samples,
        };
    }

    fn recompute_coeffs(&mut self) {
        let sr = self.config.sample_rate_hz as f64;
        self.attack_coeff = time_const_coeff(self.config.attack_ms as f64, sr);
        self.release_coeff = time_const_coeff(self.config.release_ms as f64, sr);
        self.energy_attack_coeff = time_const_coeff(0.8, sr);
        self.energy_release_coeff = time_const_coeff(25.0, sr);
        let hold_raw = (self.config.hold_ms as f64) * sr * 0.001;
        self.hold_samples = if hold_raw <= 0.0 {
            0
        } else {
            (hold_raw + 0.5) as usize
        };
        self.makeup_lin = db_to_linear(self.config.makeup_gain_db);
    }

    fn detect_channel(&mut self, idx: usize, input: f32) -> f64 {
        let x = input as f64;
        let sib = self.channels[idx].sidechain.process(x);
        self.channels[idx].last_sib_sample = sib as f32;
        let sib_sq = sib * sib;
        let ref_sq = x * x;

        let e_att = self.energy_attack_coeff;
        let e_rel = self.energy_release_coeff;

        let prev_sib = self.channels[idx].sib_energy;
        let sib_e = if sib_sq > prev_sib {
            e_att * prev_sib + (1.0 - e_att) * sib_sq
        } else {
            e_rel * prev_sib + (1.0 - e_rel) * sib_sq
        };
        self.channels[idx].sib_energy = if sib_e.is_finite() { sib_e } else { 0.0 };

        let prev_ref = self.channels[idx].ref_energy;
        let ref_e = if ref_sq > prev_ref {
            e_att * prev_ref + (1.0 - e_att) * ref_sq
        } else {
            e_rel * prev_ref + (1.0 - e_rel) * ref_sq
        };
        self.channels[idx].ref_energy = if ref_e.is_finite() { ref_e } else { 0.0 };

        let sib_rms = sqrt_f64(self.channels[idx].sib_energy + EPS_ENERGY);
        let ref_rms = sqrt_f64(self.channels[idx].ref_energy + EPS_ENERGY);
        let sib_db = linear_to_db(sib_rms as f32);
        let ref_db = linear_to_db(ref_rms as f32);
        let ratio_db = compute_relative_ratio_db(sib_rms as f32, ref_rms as f32);

        self.channels[idx].last_sib_db = sib_db;
        self.channels[idx].last_ref_db = ref_db;
        self.channels[idx].last_ratio_db = ratio_db;

        let over_abs = sib_db - self.config.threshold_db;
        let over_rel = ratio_db - self.config.relative_threshold_db;
        let over_db = match self.config.detector_mode {
            DetectorMode::Absolute => over_abs,
            DetectorMode::RelativeRatio => {
                if ref_db < -72.0 {
                    -120.0
                } else {
                    over_rel
                }
            }
            DetectorMode::Hybrid => {
                if sib_db < self.config.threshold_db - 12.0 || ref_db < -72.0 {
                    -120.0
                } else {
                    let w = self.config.relative_weight;
                    (1.0 - w) * over_abs + w * over_rel
                }
            }
        };

        compute_soft_knee_reduction_db(
            over_db,
            self.config.ratio,
            self.config.knee_db,
            self.config.max_reduction_db,
        ) as f64
    }

    fn smooth_gain_reduction(&mut self, idx: usize, target_gr_db: f64) -> f64 {
        let cur = self.channels[idx].gr_db;
        let next = if target_gr_db >= cur {
            self.channels[idx].hold_counter = self.hold_samples;
            self.attack_coeff * cur + (1.0 - self.attack_coeff) * target_gr_db
        } else if self.channels[idx].hold_counter > 0 {
            self.channels[idx].hold_counter -= 1;
            cur
        } else {
            self.release_coeff * cur + (1.0 - self.release_coeff) * target_gr_db
        };
        let clamped = clamp_f64(next, 0.0, self.config.max_reduction_db as f64);
        self.channels[idx].gr_db = clamped;
        clamped
    }

    fn apply_channel(&mut self, idx: usize, raw_input: f32, gr_db: f64) -> f32 {
        let delayed = self.channels[idx]
            .delay
            .push_and_read(raw_input, self.config.lookahead_samples);
        if self.config.bypass {
            return delayed;
        }
        let gain_lin = db_to_linear(-gr_db as f32);
        let wet = match self.config.mode {
            DeEsserMode::SplitBand => {
                let (low, high) = self.channels[idx].crossover.split(delayed as f64);
                (low + high * (gain_lin as f64)) as f32 * self.makeup_lin
            }
            DeEsserMode::Wideband => delayed * gain_lin * self.makeup_lin,
            DeEsserMode::ListenSibilance => self.channels[idx].last_sib_sample,
            DeEsserMode::ListenRemoved => {
                let (low, high) = self.channels[idx].crossover.split(delayed as f64);
                let processed = (low + high * (gain_lin as f64)) as f32;
                delayed - processed
            }
        };
        if wet.is_finite() { wet } else { 0.0 }
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let clean = sanitize_f32(input);
        let target_gr = self.detect_channel(0, clean);
        let gr_db = self.smooth_gain_reduction(0, target_gr);
        let out = self.apply_channel(0, clean, gr_db);
        let gr_f32 = gr_db as f32;
        if gr_f32 > self.peak_reduction_db {
            self.peak_reduction_db = gr_f32;
        }
        let active = gr_f32 > 0.05;
        self.telemetry = DeEsserTelemetry {
            sibilance_level_db: self.channels[0].last_sib_db,
            reference_level_db: self.channels[0].last_ref_db,
            relative_ratio_db: self.channels[0].last_ratio_db,
            gain_reduction_db: gr_f32,
            peak_reduction_db: self.peak_reduction_db,
            sibilance_active: active,
            active_ratio: if active { 1.0 } else { 0.0 },
            latency_samples: self.config.lookahead_samples,
        };
        out
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let clean_l = sanitize_f32(left);
        let clean_r = sanitize_f32(right);
        let target_l = self.detect_channel(0, clean_l);
        let target_r = self.detect_channel(1, clean_r);
        let link = self.config.stereo_link as f64;
        let max_target = if target_l > target_r {
            target_l
        } else {
            target_r
        };
        let eff_l = (1.0 - link) * target_l + link * max_target;
        let eff_r = (1.0 - link) * target_r + link * max_target;

        let gr_l = self.smooth_gain_reduction(0, eff_l);
        let gr_r = self.smooth_gain_reduction(1, eff_r);

        let out_l = self.apply_channel(0, clean_l, gr_l);
        let out_r = self.apply_channel(1, clean_r, gr_r);

        let gr_max = (if gr_l > gr_r { gr_l } else { gr_r }) as f32;
        if gr_max > self.peak_reduction_db {
            self.peak_reduction_db = gr_max;
        }
        let sib_db = if self.channels[0].last_sib_db > self.channels[1].last_sib_db {
            self.channels[0].last_sib_db
        } else {
            self.channels[1].last_sib_db
        };
        let ref_db = if self.channels[0].last_ref_db > self.channels[1].last_ref_db {
            self.channels[0].last_ref_db
        } else {
            self.channels[1].last_ref_db
        };
        let ratio_db = if self.channels[0].last_ratio_db > self.channels[1].last_ratio_db {
            self.channels[0].last_ratio_db
        } else {
            self.channels[1].last_ratio_db
        };
        let active = gr_max > 0.05;
        self.telemetry = DeEsserTelemetry {
            sibilance_level_db: sib_db,
            reference_level_db: ref_db,
            relative_ratio_db: ratio_db,
            gain_reduction_db: gr_max,
            peak_reduction_db: self.peak_reduction_db,
            sibilance_active: active,
            active_ratio: if active { 1.0 } else { 0.0 },
            latency_samples: self.config.lookahead_samples,
        };
        (out_l, out_r)
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<DeEsserTelemetry, DeEsserError> {
        if input.len() != output.len() {
            return Err(DeEsserError::BufferLengthMismatch);
        }
        if input.iter().any(|s| !s.is_finite()) {
            return Err(DeEsserError::NonFiniteInput);
        }
        if input.is_empty() {
            return Ok(self.telemetry);
        }
        let mut active_count: usize = 0;
        let mut max_gr: f32 = 0.0;
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_mono_sample(*src);
            if self.telemetry.sibilance_active {
                active_count += 1;
            }
            if self.telemetry.gain_reduction_db > max_gr {
                max_gr = self.telemetry.gain_reduction_db;
            }
        }
        self.telemetry.gain_reduction_db = max_gr;
        self.telemetry.active_ratio = (active_count as f32) / (input.len() as f32);
        Ok(self.telemetry)
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<DeEsserTelemetry, DeEsserError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(DeEsserError::BufferLengthMismatch);
        }
        if left_in.iter().any(|s| !s.is_finite()) || right_in.iter().any(|s| !s.is_finite()) {
            return Err(DeEsserError::NonFiniteInput);
        }
        if len == 0 {
            return Ok(self.telemetry);
        }
        let mut active_count: usize = 0;
        let mut max_gr: f32 = 0.0;
        for i in 0..len {
            let (l, r) = self.process_stereo_sample(left_in[i], right_in[i]);
            left_out[i] = l;
            right_out[i] = r;
            if self.telemetry.sibilance_active {
                active_count += 1;
            }
            if self.telemetry.gain_reduction_db > max_gr {
                max_gr = self.telemetry.gain_reduction_db;
            }
        }
        self.telemetry.gain_reduction_db = max_gr;
        self.telemetry.active_ratio = (active_count as f32) / (len as f32);
        Ok(self.telemetry)
    }
}

pub fn compute_soft_knee_reduction_db(
    over_db: f32,
    ratio: f32,
    knee_db: f32,
    max_reduction_db: f32,
) -> f32 {
    if !over_db.is_finite() || !ratio.is_finite() || !knee_db.is_finite() || ratio <= 1.0 {
        return 0.0;
    }
    let slope = 1.0 - 1.0 / ratio;
    let raw_gr = if knee_db <= 1.0e-4 {
        if over_db <= 0.0 { 0.0 } else { over_db * slope }
    } else {
        let half_knee = knee_db * 0.5;
        if over_db <= -half_knee {
            0.0
        } else if over_db >= half_knee {
            over_db * slope
        } else {
            let x = over_db + half_knee;
            (slope * x * x) / (2.0 * knee_db)
        }
    };
    clamp_f32(raw_gr, 0.0, max_reduction_db.max(0.0))
}

pub fn compute_relative_ratio_db(sibilance_rms: f32, reference_rms: f32) -> f32 {
    let sib = if sibilance_rms.is_finite() && sibilance_rms > EPS_LIN {
        sibilance_rms
    } else {
        EPS_LIN
    };
    let ref_v = if reference_rms.is_finite() && reference_rms > EPS_LIN {
        reference_rms
    } else {
        EPS_LIN
    };
    clamp_f32(linear_to_db(sib) - linear_to_db(ref_v), -60.0, 24.0)
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= SILENCE_DB {
        return 0.0;
    }
    let clamped = clamp_f32(db, SILENCE_DB, 36.0);
    pow10_f64((clamped as f64) * 0.05) as f32
}

pub fn linear_to_db(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= EPS_LIN {
        return SILENCE_DB;
    }
    let db = 20.0 * log10_f64(linear as f64);
    clamp_f32(db as f32, SILENCE_DB, 36.0)
}

fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn time_const_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let samples = time_ms * sample_rate_hz * 0.001;
    exp_f64(-1.0 / samples)
}

fn sin_cos_reduced(x: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI;
    let inv_two_pi = 1.0 / two_pi;
    let k = floor_f64(x * inv_two_pi + 0.5);
    let mut r = x - k * two_pi;
    let mut sign_cos = 1.0;
    if r > PI * 0.5 {
        r = PI - r;
        sign_cos = -1.0;
    } else if r < -PI * 0.5 {
        r = -PI - r;
        sign_cos = -1.0;
    }
    let r2 = r * r;
    let mut s_term = r;
    let mut s_sum = r;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut n = 1;
    while n <= 10 {
        s_term *= -r2 / ((2 * n) as f64 * (2 * n + 1) as f64);
        s_sum += s_term;
        c_term *= -r2 / ((2 * n - 1) as f64 * (2 * n) as f64);
        c_sum += c_term;
        n += 1;
    }
    (s_sum, sign_cos * c_sum)
}

fn sin_f64(x: f64) -> f64 {
    sin_cos_reduced(x).0
}

fn cos_f64(x: f64) -> f64 {
    sin_cos_reduced(x).1
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let k = floor_f64(x / LN_2 + 0.5);
    let r = x - k * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_int = (k as i64) + 1023;
    if exp_int <= 0 {
        return 0.0;
    }
    if exp_int >= 2047 {
        return f64::MAX;
    }
    let scale = f64::from_bits((exp_int as u64) << 52);
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return -1.0e300;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i64;
    let mut mant = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    let mut exp = exp_biased - 1023;
    if mant > core::f64::consts::SQRT_2 {
        mant *= 0.5;
        exp += 1;
    }
    let t = (mant - 1.0) / (mant + 1.0);
    let t2 = t * t;
    let mut pow = t;
    let mut sum = t;
    let mut k = 3;
    while k <= 21 {
        pow *= t2;
        sum += pow / (k as f64);
        k += 2;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut g = f64::from_bits((bits >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 5 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

#[cfg(test)]
mod tests;
