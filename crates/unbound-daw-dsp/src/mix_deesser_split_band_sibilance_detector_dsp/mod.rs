#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_FREQ_HZ: f32 = 2_500.0;
const MAX_FREQ_HZ: f32 = 12_000.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_Q: f32 = 0.5;
const MAX_Q: f32 = 8.0;
const MIN_THRESHOLD_DB: f32 = -60.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_REL_THRESHOLD_DB: f32 = -24.0;
const MAX_REL_THRESHOLD_DB: f32 = 12.0;
const MIN_RANGE_DB: f32 = 0.0;
const MAX_RANGE_DB: f32 = 36.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 20.0;
const MIN_ATTACK_MS: f32 = 0.05;
const MAX_ATTACK_MS: f32 = 20.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 300.0;
const MIN_KNEE_DB: f32 = 0.0;
const MAX_KNEE_DB: f32 = 12.0;
const DENORMAL_EPS_F32: f32 = 1.0e-20;
const DENORMAL_EPS_F64: f64 = 1.0e-24;
const MIN_LINEAR_LEVEL: f64 = 1.0e-6;
const FLOOR_DB: f32 = -120.0;
const ACTIVE_GR_EPS_DB: f32 = 0.1;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_10: f64 = 1.0 / LN_10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeEsserError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidQ,
    InvalidThreshold,
    InvalidRelativeThreshold,
    InvalidRange,
    InvalidRatio,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidKneeDb,
    BufferLengthMismatch,
    NonFiniteParameter,
}

impl DeEsserError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidFrequency => "齿音检测频率必须在 2500 Hz 至 12000 Hz 之间",
            Self::InvalidQ => "侧链滤波器 Q 值必须在 0.5 至 8.0 之间",
            Self::InvalidThreshold => "绝对阈值必须在 -60.0 dB 至 0.0 dB 之间",
            Self::InvalidRelativeThreshold => "相对阈值必须在 -24.0 dB 至 12.0 dB 之间",
            Self::InvalidRange => "最大衰减深度必须在 0.0 dB 至 36.0 dB 之间",
            Self::InvalidRatio => "压缩比率必须在 1.0 至 20.0 之间",
            Self::InvalidAttackMs => "起音时间必须在 0.05 ms 至 20.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间必须在 5.0 ms 至 300.0 ms 之间",
            Self::InvalidKneeDb => "软拐点宽度必须在 0.0 dB 至 12.0 dB 之间",
            Self::BufferLengthMismatch => "左右声道缓冲长度不一致",
            Self::NonFiniteParameter => "参数包含非有限数值（NaN 或 Inf）",
        }
    }
}

impl fmt::Display for DeEsserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainFilterMode {
    Bandpass,
    Highpass,
}

impl SidechainFilterMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bandpass => "带通侧链",
            Self::Highpass => "高通侧链",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThresholdMode {
    Absolute,
    Relative,
}

impl ThresholdMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Absolute => "绝对阈值",
            Self::Relative => "宽带相对阈值",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessMode {
    SplitBand,
    Wideband,
}

impl ProcessMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SplitBand => "分频段衰减",
            Self::Wideband => "宽带衰减",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

impl DetectorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Peak => "峰值检测",
            Self::Rms => "均方根检测",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeEsserConfig {
    pub sample_rate_hz: f32,
    pub frequency_hz: f32,
    pub q: f32,
    pub sidechain_mode: SidechainFilterMode,
    pub threshold_mode: ThresholdMode,
    pub process_mode: ProcessMode,
    pub detector_mode: DetectorMode,
    pub threshold_db: f32,
    pub relative_threshold_db: f32,
    pub range_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub knee_db: f32,
    pub listen: bool,
    pub bypass: bool,
}

impl Default for DeEsserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            frequency_hz: 6_500.0,
            q: 1.4,
            sidechain_mode: SidechainFilterMode::Bandpass,
            threshold_mode: ThresholdMode::Absolute,
            process_mode: ProcessMode::SplitBand,
            detector_mode: DetectorMode::Peak,
            threshold_db: -18.0,
            relative_threshold_db: -6.0,
            range_db: 12.0,
            ratio: 6.0,
            attack_ms: 0.5,
            release_ms: 45.0,
            knee_db: 3.0,
            listen: false,
            bypass: false,
        }
    }
}

impl DeEsserConfig {
    pub fn validate(&self) -> Result<(), DeEsserError> {
        let checks = [
            self.sample_rate_hz,
            self.frequency_hz,
            self.q,
            self.threshold_db,
            self.relative_threshold_db,
            self.range_db,
            self.ratio,
            self.attack_ms,
            self.release_ms,
            self.knee_db,
        ];
        for v in checks {
            if !v.is_finite() {
                return Err(DeEsserError::NonFiniteParameter);
            }
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(DeEsserError::InvalidSampleRate);
        }
        if !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(&self.frequency_hz) {
            return Err(DeEsserError::InvalidFrequency);
        }
        if !(MIN_Q..=MAX_Q).contains(&self.q) {
            return Err(DeEsserError::InvalidQ);
        }
        if !(MIN_THRESHOLD_DB..=MAX_THRESHOLD_DB).contains(&self.threshold_db) {
            return Err(DeEsserError::InvalidThreshold);
        }
        if !(MIN_REL_THRESHOLD_DB..=MAX_REL_THRESHOLD_DB).contains(&self.relative_threshold_db) {
            return Err(DeEsserError::InvalidRelativeThreshold);
        }
        if !(MIN_RANGE_DB..=MAX_RANGE_DB).contains(&self.range_db) {
            return Err(DeEsserError::InvalidRange);
        }
        if !(MIN_RATIO..=MAX_RATIO).contains(&self.ratio) {
            return Err(DeEsserError::InvalidRatio);
        }
        if !(MIN_ATTACK_MS..=MAX_ATTACK_MS).contains(&self.attack_ms) {
            return Err(DeEsserError::InvalidAttackMs);
        }
        if !(MIN_RELEASE_MS..=MAX_RELEASE_MS).contains(&self.release_ms) {
            return Err(DeEsserError::InvalidReleaseMs);
        }
        if !(MIN_KNEE_DB..=MAX_KNEE_DB).contains(&self.knee_db) {
            return Err(DeEsserError::InvalidKneeDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeEsserTelemetry {
    pub sidechain_level_db: f32,
    pub broadband_level_db: f32,
    pub gain_reduction_db: f32,
    pub linear_gain: f32,
    pub active_sibilance: bool,
    pub peak_reduction_db: f32,
    pub processed_samples: u64,
}

impl Default for DeEsserTelemetry {
    fn default() -> Self {
        Self {
            sidechain_level_db: FLOOR_DB,
            broadband_level_db: FLOOR_DB,
            gain_reduction_db: 0.0,
            linear_gain: 1.0,
            active_sibilance: false,
            peak_reduction_db: 0.0,
            processed_samples: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }
}

impl BiquadCoeffs {
    fn design(sample_rate_hz: f32, frequency_hz: f32, q: f32, mode: SidechainFilterMode) -> Self {
        let sr = sample_rate_hz as f64;
        let max_fc = sr * MAX_NYQUIST_RATIO;
        let fc = (frequency_hz as f64).clamp(100.0, max_fc);
        let q_val = (q as f64).clamp(MIN_Q as f64, MAX_Q as f64);
        let w0 = 2.0 * PI * fc / sr;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q_val);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;

        match mode {
            SidechainFilterMode::Bandpass => Self {
                b0: alpha * inv_a0,
                b1: 0.0,
                b2: -alpha * inv_a0,
                a1: (-2.0 * cos_w0) * inv_a0,
                a2: (1.0 - alpha) * inv_a0,
            },
            SidechainFilterMode::Highpass => {
                let half_one_plus_cos = 0.5 * (1.0 + cos_w0);
                Self {
                    b0: half_one_plus_cos * inv_a0,
                    b1: -(1.0 + cos_w0) * inv_a0,
                    b2: half_one_plus_cos * inv_a0,
                    a1: (-2.0 * cos_w0) * inv_a0,
                    a2: (1.0 - alpha) * inv_a0,
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, coeffs: BiquadCoeffs, input: f64) -> f64 {
        let out = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * out + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * out;
        self.z1 = flush_denormal_f64(next_z1);
        self.z2 = flush_denormal_f64(next_z2);
        flush_denormal_f64(out)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SplitBandDeEsser {
    config: DeEsserConfig,
    coeffs: BiquadCoeffs,
    filter_left: BiquadState,
    filter_right: BiquadState,
    attack_coeff: f64,
    release_coeff: f64,
    sc_env: f64,
    bb_env: f64,
    gr_db_env: f64,
    peak_reduction_db: f32,
    processed_samples: u64,
}

impl SplitBandDeEsser {
    pub fn new(config: DeEsserConfig) -> Result<Self, DeEsserError> {
        config.validate()?;
        let coeffs = BiquadCoeffs::design(
            config.sample_rate_hz,
            config.frequency_hz,
            config.q,
            config.sidechain_mode,
        );
        let attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        let release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        Ok(Self {
            config,
            coeffs,
            filter_left: BiquadState::default(),
            filter_right: BiquadState::default(),
            attack_coeff,
            release_coeff,
            sc_env: 0.0,
            bb_env: 0.0,
            gr_db_env: 0.0,
            peak_reduction_db: 0.0,
            processed_samples: 0,
        })
    }

    pub fn with_sample_rate(sample_rate_hz: f32) -> Result<Self, DeEsserError> {
        let cfg = DeEsserConfig {
            sample_rate_hz,
            ..DeEsserConfig::default()
        };
        Self::new(cfg)
    }

    pub fn config(&self) -> DeEsserConfig {
        self.config
    }

    pub fn update_config(&mut self, config: DeEsserConfig) -> Result<(), DeEsserError> {
        config.validate()?;
        self.config = config;
        self.recompute_dsp_params();
        Ok(())
    }

    pub fn set_frequency_hz(&mut self, frequency_hz: f32) -> Result<(), DeEsserError> {
        if !frequency_hz.is_finite() {
            return Err(DeEsserError::NonFiniteParameter);
        }
        if !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(&frequency_hz) {
            return Err(DeEsserError::InvalidFrequency);
        }
        self.config.frequency_hz = frequency_hz;
        self.recompute_filter();
        Ok(())
    }

    pub fn set_q(&mut self, q: f32) -> Result<(), DeEsserError> {
        if !q.is_finite() {
            return Err(DeEsserError::NonFiniteParameter);
        }
        if !(MIN_Q..=MAX_Q).contains(&q) {
            return Err(DeEsserError::InvalidQ);
        }
        self.config.q = q;
        self.recompute_filter();
        Ok(())
    }

    pub fn set_threshold_db(&mut self, threshold_db: f32) -> Result<(), DeEsserError> {
        if !threshold_db.is_finite() {
            return Err(DeEsserError::NonFiniteParameter);
        }
        if !(MIN_THRESHOLD_DB..=MAX_THRESHOLD_DB).contains(&threshold_db) {
            return Err(DeEsserError::InvalidThreshold);
        }
        self.config.threshold_db = threshold_db;
        Ok(())
    }

    pub fn set_relative_threshold_db(
        &mut self,
        relative_threshold_db: f32,
    ) -> Result<(), DeEsserError> {
        if !relative_threshold_db.is_finite() {
            return Err(DeEsserError::NonFiniteParameter);
        }
        if !(MIN_REL_THRESHOLD_DB..=MAX_REL_THRESHOLD_DB).contains(&relative_threshold_db) {
            return Err(DeEsserError::InvalidRelativeThreshold);
        }
        self.config.relative_threshold_db = relative_threshold_db;
        Ok(())
    }

    pub fn set_range_db(&mut self, range_db: f32) -> Result<(), DeEsserError> {
        if !range_db.is_finite() {
            return Err(DeEsserError::NonFiniteParameter);
        }
        if !(MIN_RANGE_DB..=MAX_RANGE_DB).contains(&range_db) {
            return Err(DeEsserError::InvalidRange);
        }
        self.config.range_db = range_db;
        Ok(())
    }

    pub fn set_ratio(&mut self, ratio: f32) -> Result<(), DeEsserError> {
        if !ratio.is_finite() {
            return Err(DeEsserError::NonFiniteParameter);
        }
        if !(MIN_RATIO..=MAX_RATIO).contains(&ratio) {
            return Err(DeEsserError::InvalidRatio);
        }
        self.config.ratio = ratio;
        Ok(())
    }

    pub fn set_attack_ms(&mut self, attack_ms: f32) -> Result<(), DeEsserError> {
        if !attack_ms.is_finite() {
            return Err(DeEsserError::NonFiniteParameter);
        }
        if !(MIN_ATTACK_MS..=MAX_ATTACK_MS).contains(&attack_ms) {
            return Err(DeEsserError::InvalidAttackMs);
        }
        self.config.attack_ms = attack_ms;
        self.attack_coeff = time_ms_to_coeff(attack_ms, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_release_ms(&mut self, release_ms: f32) -> Result<(), DeEsserError> {
        if !release_ms.is_finite() {
            return Err(DeEsserError::NonFiniteParameter);
        }
        if !(MIN_RELEASE_MS..=MAX_RELEASE_MS).contains(&release_ms) {
            return Err(DeEsserError::InvalidReleaseMs);
        }
        self.config.release_ms = release_ms;
        self.release_coeff = time_ms_to_coeff(release_ms, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_sidechain_mode(&mut self, mode: SidechainFilterMode) {
        if self.config.sidechain_mode != mode {
            self.config.sidechain_mode = mode;
            self.recompute_filter();
        }
    }

    pub fn set_threshold_mode(&mut self, mode: ThresholdMode) {
        self.config.threshold_mode = mode;
    }

    pub fn set_process_mode(&mut self, mode: ProcessMode) {
        self.config.process_mode = mode;
    }

    pub fn set_detector_mode(&mut self, mode: DetectorMode) {
        if self.config.detector_mode != mode {
            self.config.detector_mode = mode;
            self.sc_env = 0.0;
            self.bb_env = 0.0;
        }
    }

    pub fn set_listen(&mut self, listen: bool) {
        self.config.listen = listen;
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn reset(&mut self) {
        self.filter_left.reset();
        self.filter_right.reset();
        self.sc_env = 0.0;
        self.bb_env = 0.0;
        self.gr_db_env = 0.0;
        self.peak_reduction_db = 0.0;
        self.processed_samples = 0;
    }

    pub fn reset_peak_meter(&mut self) {
        self.peak_reduction_db = 0.0;
    }

    pub fn telemetry(&self) -> DeEsserTelemetry {
        let sc_db = env_to_db(self.sc_env, self.config.detector_mode);
        let bb_db = env_to_db(self.bb_env, self.config.detector_mode);
        let gr_db = flush_denormal_f32(self.gr_db_env as f32).clamp(0.0, self.config.range_db);
        let linear_gain = db_to_linear_f32(-gr_db);
        DeEsserTelemetry {
            sidechain_level_db: sc_db,
            broadband_level_db: bb_db,
            gain_reduction_db: gr_db,
            linear_gain,
            active_sibilance: gr_db > ACTIVE_GR_EPS_DB,
            peak_reduction_db: self.peak_reduction_db,
            processed_samples: self.processed_samples,
        }
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let x = sanitize_f32(input) as f64;
        let band = self.filter_left.process(self.coeffs, x);
        let gain = self.update_detector_and_gain(x.abs(), band.abs());
        self.processed_samples = self.processed_samples.saturating_add(1);
        self.apply_output(x, band, gain)
    }

    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let xl = sanitize_f32(left) as f64;
        let xr = sanitize_f32(right) as f64;
        let band_l = self.filter_left.process(self.coeffs, xl);
        let band_r = self.filter_right.process(self.coeffs, xr);
        let bb_amp = xl.abs().max(xr.abs());
        let sc_amp = band_l.abs().max(band_r.abs());
        let gain = self.update_detector_and_gain(bb_amp, sc_amp);
        self.processed_samples = self.processed_samples.saturating_add(1);
        (
            self.apply_output(xl, band_l, gain),
            self.apply_output(xr, band_r, gain),
        )
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DeEsserError> {
        if left.len() != right.len() {
            return Err(DeEsserError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn recompute_dsp_params(&mut self) {
        self.recompute_filter();
        self.attack_coeff = time_ms_to_coeff(self.config.attack_ms, self.config.sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(self.config.release_ms, self.config.sample_rate_hz);
    }

    fn recompute_filter(&mut self) {
        self.coeffs = BiquadCoeffs::design(
            self.config.sample_rate_hz,
            self.config.frequency_hz,
            self.config.q,
            self.config.sidechain_mode,
        );
    }

    fn update_detector_and_gain(&mut self, bb_amp: f64, sc_amp: f64) -> f64 {
        let (sc_sample, bb_sample) = match self.config.detector_mode {
            DetectorMode::Peak => (sc_amp, bb_amp),
            DetectorMode::Rms => (sc_amp * sc_amp, bb_amp * bb_amp),
        };

        let sc_coeff = if sc_sample > self.sc_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let bb_coeff = if bb_sample > self.bb_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };

        self.sc_env = flush_denormal_f64(sc_coeff * self.sc_env + (1.0 - sc_coeff) * sc_sample);
        self.bb_env = flush_denormal_f64(bb_coeff * self.bb_env + (1.0 - bb_coeff) * bb_sample);

        let sc_db = env_to_db(self.sc_env, self.config.detector_mode) as f64;
        let bb_db = env_to_db(self.bb_env, self.config.detector_mode) as f64;

        let over_db = match self.config.threshold_mode {
            ThresholdMode::Absolute => sc_db - self.config.threshold_db as f64,
            ThresholdMode::Relative => (sc_db - bb_db) - self.config.relative_threshold_db as f64,
        };

        let knee = self.config.knee_db as f64;
        let half_knee = 0.5 * knee;
        let effective_over = if knee <= 0.0 || over_db >= half_knee {
            over_db.max(0.0)
        } else if over_db <= -half_knee {
            0.0
        } else {
            let delta = over_db + half_knee;
            (delta * delta) / (2.0 * knee)
        };

        let slope = 1.0 - 1.0 / (self.config.ratio as f64);
        let target_gr_db = (effective_over * slope).clamp(0.0, self.config.range_db as f64);

        let gr_coeff = if target_gr_db > self.gr_db_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gr_db_env =
            flush_denormal_f64(gr_coeff * self.gr_db_env + (1.0 - gr_coeff) * target_gr_db);

        let gr_f32 = self.gr_db_env as f32;
        if gr_f32 > self.peak_reduction_db {
            self.peak_reduction_db = gr_f32;
        }

        db_to_linear_f64(-self.gr_db_env)
    }

    fn apply_output(&self, input: f64, band: f64, gain: f64) -> f32 {
        if self.config.bypass {
            return flush_denormal_f32(input as f32);
        }
        if self.config.listen {
            return flush_denormal_f32(band as f32);
        }
        let out = match self.config.process_mode {
            ProcessMode::SplitBand => input - band * (1.0 - gain),
            ProcessMode::Wideband => input * gain,
        };
        flush_denormal_f32(out as f32)
    }
}

fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_EPS_F32 {
        0.0
    } else {
        x
    }
}

fn flush_denormal_f32(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_EPS_F32 {
        0.0
    } else {
        x
    }
}

fn flush_denormal_f64(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_EPS_F64 {
        0.0
    } else {
        x
    }
}

fn time_ms_to_coeff(time_ms: f32, sample_rate_hz: f32) -> f64 {
    let samples = (time_ms as f64) * 0.001 * (sample_rate_hz as f64);
    if samples <= 0.0 {
        0.0
    } else {
        exp_f64(-1.0 / samples).clamp(0.0, 0.999_999)
    }
}

fn env_to_db(env: f64, mode: DetectorMode) -> f32 {
    let amp = match mode {
        DetectorMode::Peak => env,
        DetectorMode::Rms => sqrt_f64(env.max(0.0)),
    };
    if amp <= MIN_LINEAR_LEVEL {
        FLOOR_DB
    } else {
        (20.0 * ln_f64(amp) * INV_LN_10) as f32
    }
}

fn db_to_linear_f64(db: f64) -> f64 {
    if db <= FLOOR_DB as f64 {
        0.0
    } else {
        exp_f64(db * (LN_10 / 20.0))
    }
}

fn db_to_linear_f32(db: f32) -> f32 {
    db_to_linear_f64(db as f64) as f32
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7ff) as i64) - 1023;
    let half_exp = exp >> 1;
    let guess_bits = ((half_exp + 1023) as u64) << 52;
    let mut y = f64::from_bits(guess_bits);
    if (exp & 1) != 0 {
        y *= core::f64::consts::SQRT_2;
    }
    for _ in 0..5 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if x >= 700.0 {
        return f64::MAX;
    }
    if x <= -700.0 {
        return 0.0;
    }
    let scaled = x / LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r4 * r2;
    let r7 = r6 * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r3 * (1.0 / 6.0)
        + r4 * (1.0 / 24.0)
        + r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0)
        + r7 * (1.0 / 5040.0);
    let clamped_k = k.clamp(-1022, 1023);
    let pow2 = f64::from_bits(((clamped_k + 1023) as u64) << 52);
    poly * pow2
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return FLOOR_DB as f64;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7ff) as i64) - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52);
    let m = f64::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    term *= y2;
    sum += term / 3.0;
    term *= y2;
    sum += term / 5.0;
    term *= y2;
    sum += term / 7.0;
    term *= y2;
    sum += term / 9.0;
    term *= y2;
    sum += term / 11.0;
    (exp as f64) * LN_2 + 2.0 * sum
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI;
    let turns = angle / two_pi;
    let k = if turns >= 0.0 {
        (turns + 0.5) as i64
    } else {
        (turns - 0.5) as i64
    };
    let mut x = angle - (k as f64) * two_pi;
    let mut cos_sign = 1.0;
    if x > 0.5 * PI {
        x = PI - x;
        cos_sign = -1.0;
    } else if x < -0.5 * PI {
        x = -PI - x;
        cos_sign = -1.0;
    }
    let x2 = x * x;
    let x3 = x2 * x;
    let x4 = x2 * x2;
    let x5 = x4 * x;
    let x6 = x4 * x2;
    let x7 = x6 * x;
    let x8 = x4 * x4;
    let x9 = x8 * x;
    let s =
        x - x3 * (1.0 / 6.0) + x5 * (1.0 / 120.0) - x7 * (1.0 / 5040.0) + x9 * (1.0 / 362_880.0);
    let c = (1.0 - x2 * 0.5 + x4 * (1.0 / 24.0) - x6 * (1.0 / 720.0) + x8 * (1.0 / 40_320.0))
        * cos_sign;
    (s, c)
}

#[cfg(test)]
mod tests;
