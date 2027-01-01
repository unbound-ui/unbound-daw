use core::error::Error;
use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const BUTTERWORTH_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const SILENCE_FLOOR_LIN: f64 = 1.0e-12;
const SILENCE_FLOOR_DB: f64 = -240.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CENTER_FREQ_HZ: f64 = 2_000.0;
const MAX_CENTER_FREQ_HZ: f64 = 16_000.0;
const MIN_DETECTOR_Q: f64 = 0.5;
const MAX_DETECTOR_Q: f64 = 12.0;
const MIN_THRESHOLD_DB: f64 = -60.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 24.0;
const MIN_MAX_REDUCTION_DB: f64 = 0.0;
const MAX_MAX_REDUCTION_DB: f64 = 36.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 50.0;
const MIN_RELEASE_MS: f64 = 5.0;
const MAX_RELEASE_MS: f64 = 500.0;
const MIN_SPLIT_FREQ_HZ: f64 = 1_500.0;
const MAX_SPLIT_FREQ_HZ: f64 = 14_000.0;
const MIN_MIX: f64 = 0.0;
const MAX_MIX: f64 = 1.0;
const RMS_WINDOW_MS: f64 = 5.0;
const DB_EPS: f64 = 1.0e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeesserMode {
    Wideband,
    SplitBand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    LinkedMax,
    LinkedRms,
    Independent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonitorMode {
    Normal,
    SidechainListen,
    DeltaListen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeesserError {
    InvalidSampleRate,
    InvalidCenterFreq,
    CenterFreqAboveNyquist,
    InvalidSplitFreq,
    SplitFreqAboveNyquist,
    InvalidDetectorQ,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidMaxReductionDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidMix,
    InvalidBufferLength,
    OddInterleavedLength,
    EmptyBuffer,
}

impl DeesserError {
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是 8000 至 384000 Hz 之间的有限正数",
            Self::InvalidCenterFreq => "齿音检测中心频率必须在 2000 至 16000 Hz 之间",
            Self::CenterFreqAboveNyquist => "齿音检测中心频率必须低于奈奎斯特频率",
            Self::InvalidSplitFreq => "分频交叉频率必须在 1500 至 14000 Hz 之间",
            Self::SplitFreqAboveNyquist => "分频交叉频率必须低于奈奎斯特频率",
            Self::InvalidDetectorQ => "齿音检测带通 Q 值必须在 0.5 至 12.0 之间",
            Self::InvalidThresholdDb => "触发阈值必须在 -60.0 至 0.0 dB 之间",
            Self::InvalidRatio => "压缩比率必须在 1.0 至 20.0 之间",
            Self::InvalidKneeDb => "软拐点宽度必须在 0.0 至 24.0 dB 之间",
            Self::InvalidMaxReductionDb => "最大衰减上限必须在 0.0 至 36.0 dB 之间",
            Self::InvalidAttackMs => "起音时间必须在 0.05 至 50.0 毫秒之间",
            Self::InvalidReleaseMs => "释放时间必须在 5.0 至 500.0 毫秒之间",
            Self::InvalidMix => "干湿混合比例必须在 0.0 至 1.0 之间",
            Self::InvalidBufferLength => "左右声道缓冲区长度必须一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
            Self::EmptyBuffer => "音频缓冲区不能为空",
        }
    }
}

impl fmt::Display for DeesserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for DeesserError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeesserConfig {
    pub sample_rate_hz: f64,
    pub mode: DeesserMode,
    pub detector_mode: DetectorMode,
    pub stereo_link: StereoLinkMode,
    pub monitor_mode: MonitorMode,
    pub center_freq_hz: f64,
    pub detector_q: f64,
    pub split_freq_hz: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub max_reduction_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub mix: f64,
    pub bypass: bool,
}

impl Default for DeesserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: DeesserMode::SplitBand,
            detector_mode: DetectorMode::Peak,
            stereo_link: StereoLinkMode::LinkedMax,
            monitor_mode: MonitorMode::Normal,
            center_freq_hz: 6_500.0,
            detector_q: 2.5,
            split_freq_hz: 4_500.0,
            threshold_db: -24.0,
            ratio: 4.0,
            knee_db: 3.0,
            max_reduction_db: 12.0,
            attack_ms: 1.5,
            release_ms: 45.0,
            mix: 1.0,
            bypass: false,
        }
    }
}

impl DeesserConfig {
    pub fn validate(&self) -> Result<(), DeesserError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DeesserError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.center_freq_hz.is_finite()
            || self.center_freq_hz < MIN_CENTER_FREQ_HZ
            || self.center_freq_hz > MAX_CENTER_FREQ_HZ
        {
            return Err(DeesserError::InvalidCenterFreq);
        }
        if self.center_freq_hz >= nyquist * 0.95 {
            return Err(DeesserError::CenterFreqAboveNyquist);
        }
        if !self.split_freq_hz.is_finite()
            || self.split_freq_hz < MIN_SPLIT_FREQ_HZ
            || self.split_freq_hz > MAX_SPLIT_FREQ_HZ
        {
            return Err(DeesserError::InvalidSplitFreq);
        }
        if self.split_freq_hz >= nyquist * 0.95 {
            return Err(DeesserError::SplitFreqAboveNyquist);
        }
        if !self.detector_q.is_finite()
            || self.detector_q < MIN_DETECTOR_Q
            || self.detector_q > MAX_DETECTOR_Q
        {
            return Err(DeesserError::InvalidDetectorQ);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DeesserError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DeesserError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(DeesserError::InvalidKneeDb);
        }
        if !self.max_reduction_db.is_finite()
            || self.max_reduction_db < MIN_MAX_REDUCTION_DB
            || self.max_reduction_db > MAX_MAX_REDUCTION_DB
        {
            return Err(DeesserError::InvalidMaxReductionDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DeesserError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DeesserError::InvalidReleaseMs);
        }
        if !self.mix.is_finite() || self.mix < MIN_MIX || self.mix > MAX_MIX {
            return Err(DeesserError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeesserMetrics {
    pub processed_frames: u64,
    pub current_reduction_db_left: f32,
    pub current_reduction_db_right: f32,
    pub peak_reduction_db: f32,
    pub detector_level_db_left: f32,
    pub detector_level_db_right: f32,
    pub non_finite_sanitized: u64,
    pub denormals_flushed: u64,
    pub clamp_events: u64,
}

impl Default for DeesserMetrics {
    fn default() -> Self {
        Self {
            processed_frames: 0,
            current_reduction_db_left: 0.0,
            current_reduction_db_right: 0.0,
            peak_reduction_db: 0.0,
            detector_level_db_left: SILENCE_FLOOR_DB as f32,
            detector_level_db_right: SILENCE_FLOOR_DB as f32,
            non_finite_sanitized: 0,
            denormals_flushed: 0,
            clamp_events: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn bandpass(sample_rate_hz: f64, center_freq_hz: f64, q: f64) -> Self {
        let w0 = TAU * center_freq_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: alpha / a0,
            b1: 0.0,
            b2: -alpha / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    fn lowpass_butterworth(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let w0 = TAU * cutoff_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let one_minus = 1.0 - cos_w0;
        Self {
            b0: (one_minus * 0.5) / a0,
            b1: one_minus / a0,
            b2: (one_minus * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    fn highpass_butterworth(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let w0 = TAU * cutoff_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let one_plus = 1.0 + cos_w0;
        Self {
            b0: (one_plus * 0.5) / a0,
            b1: -one_plus / a0,
            b2: (one_plus * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    fn magnitude_at(&self, sample_rate_hz: f64, freq_hz: f64) -> f64 {
        let w = TAU * freq_hz / sample_rate_hz;
        let (sin_w1, cos_w1) = sin_cos_f64(w);
        let (sin_w2, cos_w2) = sin_cos_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * cos_w1 + self.b2 * cos_w2;
        let num_im = -self.b1 * sin_w1 - self.b2 * sin_w2;
        let den_re = 1.0 + self.a1 * cos_w1 + self.a2 * cos_w2;
        let den_im = -self.a1 * sin_w1 - self.a2 * sin_w2;
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq <= SILENCE_FLOOR_LIN * SILENCE_FLOOR_LIN {
            return 0.0;
        }
        sqrt_f64(num_sq / den_sq)
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    const fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, coeffs: BiquadCoeffs, input: f64, denormals: &mut u64) -> f64 {
        let y = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * y + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * y;
        self.z1 = flush_denormal(next_z1, denormals);
        self.z2 = flush_denormal(next_z2, denormals);
        flush_denormal(y, denormals)
    }
}

#[derive(Clone, Copy, Debug)]
struct Lr4CrossoverState {
    lp1: BiquadState,
    lp2: BiquadState,
    hp1: BiquadState,
    hp2: BiquadState,
}

impl Lr4CrossoverState {
    const fn new() -> Self {
        Self {
            lp1: BiquadState::new(),
            lp2: BiquadState::new(),
            hp1: BiquadState::new(),
            hp2: BiquadState::new(),
        }
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    fn split(
        &mut self,
        lp_coeffs: BiquadCoeffs,
        hp_coeffs: BiquadCoeffs,
        input: f64,
        denormals: &mut u64,
    ) -> (f64, f64) {
        let low_mid = self.lp1.process(lp_coeffs, input, denormals);
        let low = self.lp2.process(lp_coeffs, low_mid, denormals);
        let high_mid = self.hp1.process(hp_coeffs, input, denormals);
        let high = self.hp2.process(hp_coeffs, high_mid, denormals);
        (low, high)
    }
}

#[derive(Clone, Copy, Debug)]
struct ChannelState {
    detector_filter: BiquadState,
    crossover: Lr4CrossoverState,
    rms_sq: f64,
    envelope_reduction_db: f64,
    last_detector_db: f64,
}

impl ChannelState {
    const fn new() -> Self {
        Self {
            detector_filter: BiquadState::new(),
            crossover: Lr4CrossoverState::new(),
            rms_sq: 0.0,
            envelope_reduction_db: 0.0,
            last_detector_db: SILENCE_FLOOR_DB,
        }
    }

    fn reset(&mut self) {
        self.detector_filter.reset();
        self.crossover.reset();
        self.rms_sq = 0.0;
        self.envelope_reduction_db = 0.0;
        self.last_detector_db = SILENCE_FLOOR_DB;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DeesserProcessor {
    config: DeesserConfig,
    detector_coeffs: BiquadCoeffs,
    split_lp_coeffs: BiquadCoeffs,
    split_hp_coeffs: BiquadCoeffs,
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
    left: ChannelState,
    right: ChannelState,
    metrics: DeesserMetrics,
}

impl DeesserProcessor {
    pub fn new(config: DeesserConfig) -> Result<Self, DeesserError> {
        config.validate()?;
        let detector_coeffs = BiquadCoeffs::bandpass(
            config.sample_rate_hz,
            config.center_freq_hz,
            config.detector_q,
        );
        let split_lp_coeffs =
            BiquadCoeffs::lowpass_butterworth(config.sample_rate_hz, config.split_freq_hz);
        let split_hp_coeffs =
            BiquadCoeffs::highpass_butterworth(config.sample_rate_hz, config.split_freq_hz);
        let attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        let release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        let rms_coeff = time_ms_to_coeff(RMS_WINDOW_MS, config.sample_rate_hz);
        Ok(Self {
            config,
            detector_coeffs,
            split_lp_coeffs,
            split_hp_coeffs,
            attack_coeff,
            release_coeff,
            rms_coeff,
            left: ChannelState::new(),
            right: ChannelState::new(),
            metrics: DeesserMetrics::default(),
        })
    }

    pub fn reconfigure(&mut self, config: DeesserConfig) -> Result<(), DeesserError> {
        config.validate()?;
        self.detector_coeffs = BiquadCoeffs::bandpass(
            config.sample_rate_hz,
            config.center_freq_hz,
            config.detector_q,
        );
        self.split_lp_coeffs =
            BiquadCoeffs::lowpass_butterworth(config.sample_rate_hz, config.split_freq_hz);
        self.split_hp_coeffs =
            BiquadCoeffs::highpass_butterworth(config.sample_rate_hz, config.split_freq_hz);
        self.attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        self.rms_coeff = time_ms_to_coeff(RMS_WINDOW_MS, config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.metrics = DeesserMetrics::default();
    }

    pub const fn config(&self) -> DeesserConfig {
        self.config
    }

    pub const fn metrics(&self) -> DeesserMetrics {
        self.metrics
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn set_mode(&mut self, mode: DeesserMode) {
        self.config.mode = mode;
    }

    pub fn set_monitor_mode(&mut self, monitor_mode: MonitorMode) {
        self.config.monitor_mode = monitor_mode;
    }

    pub fn detector_magnitude_at(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= self.config.sample_rate_hz * 0.5 {
            return 0.0;
        }
        self.detector_coeffs
            .magnitude_at(self.config.sample_rate_hz, freq_hz)
    }

    pub fn process_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let mut sanitized = 0_u64;
        let mut denormals = 0_u64;
        let in_l = sanitize_sample(left_in as f64, &mut sanitized, &mut denormals);
        let in_r = sanitize_sample(right_in as f64, &mut sanitized, &mut denormals);

        self.metrics.non_finite_sanitized =
            self.metrics.non_finite_sanitized.saturating_add(sanitized);
        self.metrics.processed_frames = self.metrics.processed_frames.saturating_add(1);

        let sc_l = self
            .left
            .detector_filter
            .process(self.detector_coeffs, in_l, &mut denormals);
        let sc_r = self
            .right
            .detector_filter
            .process(self.detector_coeffs, in_r, &mut denormals);

        let level_l = match self.config.detector_mode {
            DetectorMode::Peak => abs_f64(sc_l),
            DetectorMode::Rms => {
                let next_sq =
                    self.rms_coeff * self.left.rms_sq + (1.0 - self.rms_coeff) * sc_l * sc_l;
                self.left.rms_sq = flush_denormal(next_sq, &mut denormals);
                sqrt_f64(self.left.rms_sq)
            }
        };
        let level_r = match self.config.detector_mode {
            DetectorMode::Peak => abs_f64(sc_r),
            DetectorMode::Rms => {
                let next_sq =
                    self.rms_coeff * self.right.rms_sq + (1.0 - self.rms_coeff) * sc_r * sc_r;
                self.right.rms_sq = flush_denormal(next_sq, &mut denormals);
                sqrt_f64(self.right.rms_sq)
            }
        };

        let db_l = linear_to_db(level_l);
        let db_r = linear_to_db(level_r);
        self.left.last_detector_db = db_l;
        self.right.last_detector_db = db_r;

        let (det_db_l, det_db_r) = match self.config.stereo_link {
            StereoLinkMode::LinkedMax => {
                let m = max_f64(db_l, db_r);
                (m, m)
            }
            StereoLinkMode::LinkedRms => {
                let lin = sqrt_f64((level_l * level_l + level_r * level_r) * 0.5);
                let db = linear_to_db(lin);
                (db, db)
            }
            StereoLinkMode::Independent => (db_l, db_r),
        };

        let (target_l, clamped_l) = compute_reduction_db(
            det_db_l,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
            self.config.max_reduction_db,
        );
        let (target_r, clamped_r) = compute_reduction_db(
            det_db_r,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
            self.config.max_reduction_db,
        );
        if clamped_l || clamped_r {
            self.metrics.clamp_events = self.metrics.clamp_events.saturating_add(1);
        }

        self.left.envelope_reduction_db = smooth_envelope(
            self.left.envelope_reduction_db,
            target_l,
            self.attack_coeff,
            self.release_coeff,
            &mut denormals,
        );
        self.right.envelope_reduction_db = smooth_envelope(
            self.right.envelope_reduction_db,
            target_r,
            self.attack_coeff,
            self.release_coeff,
            &mut denormals,
        );

        let gain_l = db_to_linear(-self.left.envelope_reduction_db);
        let gain_r = db_to_linear(-self.right.envelope_reduction_db);

        let (wet_l, wet_r) = match self.config.mode {
            DeesserMode::Wideband => (in_l * gain_l, in_r * gain_r),
            DeesserMode::SplitBand => {
                let (low_l, high_l) = self.left.crossover.split(
                    self.split_lp_coeffs,
                    self.split_hp_coeffs,
                    in_l,
                    &mut denormals,
                );
                let (low_r, high_r) = self.right.crossover.split(
                    self.split_lp_coeffs,
                    self.split_hp_coeffs,
                    in_r,
                    &mut denormals,
                );
                (low_l + high_l * gain_l, low_r + high_r * gain_r)
            }
        };

        let mix = self.config.mix;
        let processed_l = in_l * (1.0 - mix) + wet_l * mix;
        let processed_r = in_r * (1.0 - mix) + wet_r * mix;

        let (out_l, out_r) = if self.config.bypass {
            (in_l, in_r)
        } else {
            match self.config.monitor_mode {
                MonitorMode::Normal => (processed_l, processed_r),
                MonitorMode::SidechainListen => (sc_l, sc_r),
                MonitorMode::DeltaListen => (in_l - processed_l, in_r - processed_r),
            }
        };

        self.metrics.denormals_flushed = self.metrics.denormals_flushed.saturating_add(denormals);
        self.metrics.current_reduction_db_left = self.left.envelope_reduction_db as f32;
        self.metrics.current_reduction_db_right = self.right.envelope_reduction_db as f32;
        let frame_peak_gr = max_f64(
            self.left.envelope_reduction_db,
            self.right.envelope_reduction_db,
        ) as f32;
        if frame_peak_gr > self.metrics.peak_reduction_db {
            self.metrics.peak_reduction_db = frame_peak_gr;
        }
        self.metrics.detector_level_db_left = self.left.last_detector_db as f32;
        self.metrics.detector_level_db_right = self.right.last_detector_db as f32;

        (out_l as f32, out_r as f32)
    }

    pub fn process_mono(&mut self, samples: &mut [f32]) -> Result<(), DeesserError> {
        if samples.is_empty() {
            return Err(DeesserError::EmptyBuffer);
        }
        for sample in samples.iter_mut() {
            let (out_l, _) = self.process_frame(*sample, *sample);
            *sample = out_l;
        }
        Ok(())
    }

    pub fn process_stereo_slices(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DeesserError> {
        if left.is_empty() || right.is_empty() {
            return Err(DeesserError::EmptyBuffer);
        }
        if left.len() != right.len() {
            return Err(DeesserError::InvalidBufferLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), DeesserError> {
        if interleaved.is_empty() {
            return Err(DeesserError::EmptyBuffer);
        }
        if !interleaved.len().is_multiple_of(2) {
            return Err(DeesserError::OddInterleavedLength);
        }
        for pair in interleaved.chunks_exact_mut(2) {
            let (out_l, out_r) = self.process_frame(pair[0], pair[1]);
            pair[0] = out_l;
            pair[1] = out_r;
        }
        Ok(())
    }
}

fn compute_reduction_db(
    level_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    max_reduction_db: f64,
) -> (f64, bool) {
    if ratio <= 1.0 + DB_EPS || max_reduction_db <= 0.0 {
        return (0.0, false);
    }
    let over = level_db - threshold_db;
    let slope = 1.0 - 1.0 / ratio;
    let raw = if knee_db <= DB_EPS {
        if over > 0.0 { over * slope } else { 0.0 }
    } else {
        let half_knee = knee_db * 0.5;
        if over <= -half_knee {
            0.0
        } else if over >= half_knee {
            over * slope
        } else {
            let t = over + half_knee;
            (t * t / (2.0 * knee_db)) * slope
        }
    };
    if raw >= max_reduction_db {
        (max_reduction_db, true)
    } else {
        (max_f64(raw, 0.0), false)
    }
}

fn smooth_envelope(
    current: f64,
    target: f64,
    attack_coeff: f64,
    release_coeff: f64,
    denormals: &mut u64,
) -> f64 {
    let coeff = if target > current {
        attack_coeff
    } else {
        release_coeff
    };
    let next = coeff * current + (1.0 - coeff) * target;
    flush_denormal(next, denormals)
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = time_ms * 0.001 * sample_rate_hz;
    if samples <= 1.0 {
        return 0.0;
    }
    exp_f64(-1.0 / samples)
}

fn flush_denormal(value: f64, denormals: &mut u64) -> f64 {
    if value != 0.0 && abs_f64(value) < DENORMAL_THRESHOLD {
        *denormals = denormals.saturating_add(1);
        0.0
    } else {
        value
    }
}

fn sanitize_sample(value: f64, sanitized: &mut u64, denormals: &mut u64) -> f64 {
    if !value.is_finite() {
        *sanitized = sanitized.saturating_add(1);
        0.0
    } else {
        flush_denormal(value, denormals)
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let mut guess = f64::from_bits((bits >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 6 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = angle;
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let k_turns = trunc_f64(x / TAU);
    x -= k_turns * TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    let mut sin_sign = 1.0;
    let mut cos_sign = 1.0;
    if x > FRAC_PI_2 {
        x = PI - x;
        cos_sign = -1.0;
    } else if x < -FRAC_PI_2 {
        x = -PI - x;
        cos_sign = -1.0;
    }
    if x < 0.0 {
        x = -x;
        sin_sign = -1.0;
    }
    let x2 = x * x;
    let s = x
        * (1.0
            - x2 / 6.0
                * (1.0
                    - x2 / 20.0
                        * (1.0
                            - x2 / 42.0
                                * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0 * (1.0 - x2 / 156.0))))));
    let c = 1.0
        - x2 / 2.0
            * (1.0
                - x2 / 12.0
                    * (1.0
                        - x2 / 30.0 * (1.0 - x2 / 56.0 * (1.0 - x2 / 90.0 * (1.0 - x2 / 132.0)))));
    (s * sin_sign, c * cos_sign)
}

fn trunc_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let sign = bits & (1_u64 << 63);
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    if exp < 0 {
        return f64::from_bits(sign);
    }
    if exp >= 52 {
        return x;
    }
    let mask = !((1_u64 << (52 - exp)) - 1);
    f64::from_bits(bits & mask)
}

fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        trunc_f64(x + 0.5)
    } else {
        trunc_f64(x - 0.5)
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    let clamped = if x > 700.0 {
        700.0
    } else if x < -700.0 {
        -700.0
    } else {
        x
    };
    let k_f = round_f64(clamped / LN_2);
    let k = k_f as i32;
    let r = clamped - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return SILENCE_FLOOR_DB;
    }
    let mut val = x;
    let mut exp_offset = 0_i32;
    while val < 1.0e-300 {
        val *= 4.503_599_627_370_496e15;
        exp_offset -= 52;
    }
    let bits = val.to_bits();
    let e = (((bits >> 52) & 0x7ff) as i32) - 1023 + exp_offset;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut power = y;
    let mut sum = y;
    let mut denom = 3;
    while denom <= 25 {
        power *= y2;
        sum += power / (denom as f64);
        denom += 2;
    }
    2.0 * sum + (e as f64) * LN_2
}

pub fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= SILENCE_FLOOR_LIN {
        return SILENCE_FLOOR_DB;
    }
    let db = (20.0 / LN_10) * ln_f64(linear);
    if db < SILENCE_FLOOR_DB {
        SILENCE_FLOOR_DB
    } else {
        db
    }
}
