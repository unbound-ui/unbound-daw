#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_LOOKAHEAD_SAMPLES: usize = 256;
const DELAY_BUF_LEN: usize = MAX_LOOKAHEAD_SAMPLES + 1;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 500.0;
const MIN_DETECT_Q: f64 = 0.35;
const MAX_DETECT_Q: f64 = 12.0;
const MIN_THRESHOLD_DB: f64 = -60.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 24.0;
const MIN_MAX_REDUCTION_DB: f64 = 0.0;
const MAX_MAX_REDUCTION_DB: f64 = 36.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 100.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 500.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const EPS_LINEAR: f64 = 1.0e-12;
const FLOOR_DB: f64 = -140.0;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const FRAC_1_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const LOG2_E: f64 = core::f64::consts::LOG2_E;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeEsserError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidDetectFreq,
    InvalidDetectQ,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidMaxReductionDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidLookaheadSamples,
    BufferLengthMismatch,
}

impl DeEsserError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 Hz 至 384000 Hz 范围内",
            Self::InvalidCrossoverFreq => "分频交叉频率必须为有限正数且位于有效频段内",
            Self::InvalidDetectFreq => {
                "齿音检测中心频率必须为有限正数且高于分频频率并低于奈奎斯特频率"
            }
            Self::InvalidDetectQ => "齿音检测带通品质因数必须在 0.35 至 12.0 范围内",
            Self::InvalidThresholdDb => "触发阈值必须在 -60.0 dB 至 0.0 dB 范围内",
            Self::InvalidRatio => "压缩比必须在 1.0 至 20.0 范围内",
            Self::InvalidKneeDb => "软拐点宽度必须在 0.0 dB 至 24.0 dB 范围内",
            Self::InvalidMaxReductionDb => "最大衰减量必须在 0.0 dB 至 36.0 dB 范围内",
            Self::InvalidAttackMs => "启动时间必须在 0.05 ms 至 100.0 ms 范围内",
            Self::InvalidReleaseMs => "释放时间必须在 1.0 ms 至 500.0 ms 范围内",
            Self::InvalidLookaheadSamples => "前瞻缓冲样本数不能超过最大上限 256",
            Self::BufferLengthMismatch => "左右声道缓冲长度不一致",
        }
    }
}

impl fmt::Display for DeEsserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for DeEsserError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DeEsserMonitorMode {
    #[default]
    Normal,
    SidechainListen,
    RemovedSibilance,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeEsserConfig {
    pub crossover_freq_hz: f64,
    pub detect_freq_hz: f64,
    pub detect_q: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub max_reduction_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub stereo_link: bool,
    pub monitor_mode: DeEsserMonitorMode,
    pub lookahead_samples: usize,
}

impl Default for DeEsserConfig {
    fn default() -> Self {
        Self {
            crossover_freq_hz: 3_500.0,
            detect_freq_hz: 6_500.0,
            detect_q: 1.6,
            threshold_db: -24.0,
            ratio: 6.0,
            knee_db: 4.0,
            max_reduction_db: 15.0,
            attack_ms: 1.2,
            release_ms: 45.0,
            stereo_link: true,
            monitor_mode: DeEsserMonitorMode::Normal,
            lookahead_samples: 0,
        }
    }
}

impl DeEsserConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), DeEsserError> {
        validate_sample_rate(sample_rate_hz)?;
        let max_freq = sample_rate_hz * 0.45;
        if !self.crossover_freq_hz.is_finite()
            || self.crossover_freq_hz < MIN_CROSSOVER_HZ
            || self.crossover_freq_hz >= max_freq
        {
            return Err(DeEsserError::InvalidCrossoverFreq);
        }
        if !self.detect_freq_hz.is_finite()
            || self.detect_freq_hz <= self.crossover_freq_hz
            || self.detect_freq_hz > max_freq
        {
            return Err(DeEsserError::InvalidDetectFreq);
        }
        if !self.detect_q.is_finite()
            || self.detect_q < MIN_DETECT_Q
            || self.detect_q > MAX_DETECT_Q
        {
            return Err(DeEsserError::InvalidDetectQ);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DeEsserError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DeEsserError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(DeEsserError::InvalidKneeDb);
        }
        if !self.max_reduction_db.is_finite()
            || self.max_reduction_db < MIN_MAX_REDUCTION_DB
            || self.max_reduction_db > MAX_MAX_REDUCTION_DB
        {
            return Err(DeEsserError::InvalidMaxReductionDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DeEsserError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DeEsserError::InvalidReleaseMs);
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(DeEsserError::InvalidLookaheadSamples);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeEsserTelemetry {
    pub peak_reduction_db: f64,
    pub current_reduction_db: f64,
    pub peak_detector_db: f64,
    pub peak_output: f64,
    pub active_samples: u64,
    pub sanitized_events: u64,
    pub total_samples: u64,
}

impl Default for DeEsserTelemetry {
    fn default() -> Self {
        Self {
            peak_reduction_db: 0.0,
            current_reduction_db: 0.0,
            peak_detector_db: FLOOR_DB,
            peak_output: 0.0,
            active_samples: 0,
            sanitized_events: 0,
            total_samples: 0,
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
    fn lowpass(freq_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let omega = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_approx(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (one_minus_cos * 0.5) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (one_minus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn highpass(freq_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let omega = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_approx(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (one_plus_cos * 0.5) * inv_a0,
            b1: -one_plus_cos * inv_a0,
            b2: (one_plus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn bandpass_peak(freq_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let omega = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_approx(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: alpha * inv_a0,
            b1: 0.0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64, c: BiquadCoeffs) -> f64 {
        let y = flush_denormal(c.b0 * x + self.z1);
        self.z1 = flush_denormal(c.b1 * x - c.a1 * y + self.z2);
        self.z2 = flush_denormal(c.b2 * x - c.a2 * y);
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct CrossoverLr4 {
    lp1: BiquadState,
    lp2: BiquadState,
    hp1: BiquadState,
    hp2: BiquadState,
    lp_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
}

impl CrossoverLr4 {
    fn new(freq_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            lp1: BiquadState::default(),
            lp2: BiquadState::default(),
            hp1: BiquadState::default(),
            hp2: BiquadState::default(),
            lp_coeffs: BiquadCoeffs::lowpass(freq_hz, sample_rate_hz, FRAC_1_SQRT_2),
            hp_coeffs: BiquadCoeffs::highpass(freq_hz, sample_rate_hz, FRAC_1_SQRT_2),
        }
    }

    fn update_coeffs(&mut self, freq_hz: f64, sample_rate_hz: f64) {
        self.lp_coeffs = BiquadCoeffs::lowpass(freq_hz, sample_rate_hz, FRAC_1_SQRT_2);
        self.hp_coeffs = BiquadCoeffs::highpass(freq_hz, sample_rate_hz, FRAC_1_SQRT_2);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    fn split(&mut self, x: f64) -> (f64, f64) {
        let low = self
            .lp2
            .process(self.lp1.process(x, self.lp_coeffs), self.lp_coeffs);
        let high = self
            .hp2
            .process(self.hp1.process(x, self.hp_coeffs), self.hp_coeffs);
        (low, high)
    }
}

#[derive(Clone, Copy, Debug)]
struct LookaheadLine {
    buffer: [f64; DELAY_BUF_LEN],
    write_idx: usize,
}

impl Default for LookaheadLine {
    fn default() -> Self {
        Self {
            buffer: [0.0; DELAY_BUF_LEN],
            write_idx: 0,
        }
    }
}

impl LookaheadLine {
    fn reset(&mut self) {
        self.buffer = [0.0; DELAY_BUF_LEN];
        self.write_idx = 0;
    }

    fn push_and_read(&mut self, x: f64, delay_samples: usize) -> f64 {
        self.buffer[self.write_idx] = x;
        let read_idx = if self.write_idx >= delay_samples {
            self.write_idx - delay_samples
        } else {
            self.write_idx + DELAY_BUF_LEN - delay_samples
        };
        let out = self.buffer[read_idx];
        self.write_idx += 1;
        if self.write_idx >= DELAY_BUF_LEN {
            self.write_idx = 0;
        }
        out
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SplitBandDeEsserMono {
    sample_rate_hz: f64,
    config: DeEsserConfig,
    crossover: CrossoverLr4,
    detector_bp: BiquadState,
    detector_coeffs: BiquadCoeffs,
    lookahead: LookaheadLine,
    env_state: f64,
    attack_coeff: f64,
    release_coeff: f64,
    telemetry: DeEsserTelemetry,
}

impl SplitBandDeEsserMono {
    pub fn new(sample_rate_hz: f64, config: DeEsserConfig) -> Result<Self, DeEsserError> {
        config.validate(sample_rate_hz)?;
        let mut instance = Self {
            sample_rate_hz,
            config,
            crossover: CrossoverLr4::new(config.crossover_freq_hz, sample_rate_hz),
            detector_bp: BiquadState::default(),
            detector_coeffs: BiquadCoeffs::bandpass_peak(
                config.detect_freq_hz,
                sample_rate_hz,
                config.detect_q,
            ),
            lookahead: LookaheadLine::default(),
            env_state: 0.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            telemetry: DeEsserTelemetry::default(),
        };
        instance.recompute_ballistics();
        Ok(instance)
    }

    pub fn set_config(&mut self, config: DeEsserConfig) -> Result<(), DeEsserError> {
        config.validate(self.sample_rate_hz)?;
        self.config = config;
        self.crossover
            .update_coeffs(config.crossover_freq_hz, self.sample_rate_hz);
        self.detector_coeffs = BiquadCoeffs::bandpass_peak(
            config.detect_freq_hz,
            self.sample_rate_hz,
            config.detect_q,
        );
        self.recompute_ballistics();
        Ok(())
    }

    pub fn config(&self) -> DeEsserConfig {
        self.config
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn telemetry(&self) -> DeEsserTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        self.detector_bp.reset();
        self.lookahead.reset();
        self.env_state = 0.0;
        self.telemetry = DeEsserTelemetry::default();
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let clean_in = sanitize_sample(input, &mut self.telemetry.sanitized_events);
        let sc_sample = self.detector_bp.process(clean_in, self.detector_coeffs);
        let env = self.update_envelope(sc_sample.abs());
        let detector_db = linear_to_db(env);
        let reduction_db = compute_gain_reduction_db(detector_db, &self.config);
        let gain_lin = db_to_linear(-reduction_db);

        let delayed_in = self
            .lookahead
            .push_and_read(clean_in, self.config.lookahead_samples);
        let (low, high) = self.crossover.split(delayed_in);
        let attenuated_high = high * gain_lin;
        let out = match self.config.monitor_mode {
            DeEsserMonitorMode::Normal => low + attenuated_high,
            DeEsserMonitorMode::SidechainListen => sc_sample,
            DeEsserMonitorMode::RemovedSibilance => high - attenuated_high,
        };
        let clean_out = flush_denormal(out);
        self.record_telemetry(detector_db, reduction_db, clean_out);
        clean_out
    }

    pub fn process_block_f64(&mut self, samples: &mut [f64]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_f32(&mut self, samples: &mut [f32]) {
        for sample in samples.iter_mut() {
            *sample = self.process_sample(*sample as f64) as f32;
        }
    }

    fn recompute_ballistics(&mut self) {
        self.attack_coeff = time_ms_to_coeff(self.config.attack_ms, self.sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(self.config.release_ms, self.sample_rate_hz);
    }

    fn update_envelope(&mut self, level: f64) -> f64 {
        let coeff = if level > self.env_state {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_state = flush_denormal(coeff * self.env_state + (1.0 - coeff) * level);
        self.env_state
    }

    fn record_telemetry(&mut self, detector_db: f64, reduction_db: f64, output: f64) {
        self.telemetry.total_samples = self.telemetry.total_samples.saturating_add(1);
        self.telemetry.current_reduction_db = reduction_db;
        if reduction_db > self.telemetry.peak_reduction_db {
            self.telemetry.peak_reduction_db = reduction_db;
        }
        if detector_db > self.telemetry.peak_detector_db {
            self.telemetry.peak_detector_db = detector_db;
        }
        let abs_out = output.abs();
        if abs_out > self.telemetry.peak_output {
            self.telemetry.peak_output = abs_out;
        }
        if reduction_db > 0.05 {
            self.telemetry.active_samples = self.telemetry.active_samples.saturating_add(1);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SplitBandDeEsserStereo {
    sample_rate_hz: f64,
    config: DeEsserConfig,
    crossover_l: CrossoverLr4,
    crossover_r: CrossoverLr4,
    detector_bp_l: BiquadState,
    detector_bp_r: BiquadState,
    detector_coeffs: BiquadCoeffs,
    lookahead_l: LookaheadLine,
    lookahead_r: LookaheadLine,
    env_l: f64,
    env_r: f64,
    attack_coeff: f64,
    release_coeff: f64,
    telemetry: DeEsserTelemetry,
}

impl SplitBandDeEsserStereo {
    pub fn new(sample_rate_hz: f64, config: DeEsserConfig) -> Result<Self, DeEsserError> {
        config.validate(sample_rate_hz)?;
        let mut instance = Self {
            sample_rate_hz,
            config,
            crossover_l: CrossoverLr4::new(config.crossover_freq_hz, sample_rate_hz),
            crossover_r: CrossoverLr4::new(config.crossover_freq_hz, sample_rate_hz),
            detector_bp_l: BiquadState::default(),
            detector_bp_r: BiquadState::default(),
            detector_coeffs: BiquadCoeffs::bandpass_peak(
                config.detect_freq_hz,
                sample_rate_hz,
                config.detect_q,
            ),
            lookahead_l: LookaheadLine::default(),
            lookahead_r: LookaheadLine::default(),
            env_l: 0.0,
            env_r: 0.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            telemetry: DeEsserTelemetry::default(),
        };
        instance.recompute_ballistics();
        Ok(instance)
    }

    pub fn set_config(&mut self, config: DeEsserConfig) -> Result<(), DeEsserError> {
        config.validate(self.sample_rate_hz)?;
        self.config = config;
        self.crossover_l
            .update_coeffs(config.crossover_freq_hz, self.sample_rate_hz);
        self.crossover_r
            .update_coeffs(config.crossover_freq_hz, self.sample_rate_hz);
        self.detector_coeffs = BiquadCoeffs::bandpass_peak(
            config.detect_freq_hz,
            self.sample_rate_hz,
            config.detect_q,
        );
        self.recompute_ballistics();
        Ok(())
    }

    pub fn telemetry(&self) -> DeEsserTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.crossover_l.reset();
        self.crossover_r.reset();
        self.detector_bp_l.reset();
        self.detector_bp_r.reset();
        self.lookahead_l.reset();
        self.lookahead_r.reset();
        self.env_l = 0.0;
        self.env_r = 0.0;
        self.telemetry = DeEsserTelemetry::default();
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let clean_l = sanitize_sample(left, &mut self.telemetry.sanitized_events);
        let clean_r = sanitize_sample(right, &mut self.telemetry.sanitized_events);

        let sc_l = self.detector_bp_l.process(clean_l, self.detector_coeffs);
        let sc_r = self.detector_bp_r.process(clean_r, self.detector_coeffs);

        let (red_l_db, red_r_db, det_db) = if self.config.stereo_link {
            let linked_in = sc_l.abs().max(sc_r.abs());
            let env = smooth_env(
                &mut self.env_l,
                linked_in,
                self.attack_coeff,
                self.release_coeff,
            );
            self.env_r = self.env_l;
            let db = linear_to_db(env);
            let red = compute_gain_reduction_db(db, &self.config);
            (red, red, db)
        } else {
            let env_l = smooth_env(
                &mut self.env_l,
                sc_l.abs(),
                self.attack_coeff,
                self.release_coeff,
            );
            let env_r = smooth_env(
                &mut self.env_r,
                sc_r.abs(),
                self.attack_coeff,
                self.release_coeff,
            );
            let db_l = linear_to_db(env_l);
            let db_r = linear_to_db(env_r);
            (
                compute_gain_reduction_db(db_l, &self.config),
                compute_gain_reduction_db(db_r, &self.config),
                db_l.max(db_r),
            )
        };

        let gain_l = db_to_linear(-red_l_db);
        let gain_r = db_to_linear(-red_r_db);

        let del_l = self
            .lookahead_l
            .push_and_read(clean_l, self.config.lookahead_samples);
        let del_r = self
            .lookahead_r
            .push_and_read(clean_r, self.config.lookahead_samples);

        let (low_l, high_l) = self.crossover_l.split(del_l);
        let (low_r, high_r) = self.crossover_r.split(del_r);

        let att_l = high_l * gain_l;
        let att_r = high_r * gain_r;

        let (out_l, out_r) = match self.config.monitor_mode {
            DeEsserMonitorMode::Normal => (low_l + att_l, low_r + att_r),
            DeEsserMonitorMode::SidechainListen => (sc_l, sc_r),
            DeEsserMonitorMode::RemovedSibilance => (high_l - att_l, high_r - att_r),
        };

        let final_l = flush_denormal(out_l);
        let final_r = flush_denormal(out_r);
        let max_red = red_l_db.max(red_r_db);
        let max_out = final_l.abs().max(final_r.abs());

        self.telemetry.total_samples = self.telemetry.total_samples.saturating_add(1);
        self.telemetry.current_reduction_db = max_red;
        if max_red > self.telemetry.peak_reduction_db {
            self.telemetry.peak_reduction_db = max_red;
        }
        if det_db > self.telemetry.peak_detector_db {
            self.telemetry.peak_detector_db = det_db;
        }
        if max_out > self.telemetry.peak_output {
            self.telemetry.peak_output = max_out;
        }
        if max_red > 0.05 {
            self.telemetry.active_samples = self.telemetry.active_samples.saturating_add(1);
        }

        (final_l, final_r)
    }

    pub fn process_block_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), DeEsserError> {
        if left.len() != right.len() {
            return Err(DeEsserError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_frame(*l, *r);
            *l = ol;
            *r = or;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DeEsserError> {
        if left.len() != right.len() {
            return Err(DeEsserError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_frame(*l as f64, *r as f64);
            *l = ol as f32;
            *r = or as f32;
        }
        Ok(())
    }

    fn recompute_ballistics(&mut self) {
        self.attack_coeff = time_ms_to_coeff(self.config.attack_ms, self.sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(self.config.release_ms, self.sample_rate_hz);
    }
}

pub fn compute_gain_reduction_db(detector_db: f64, config: &DeEsserConfig) -> f64 {
    if !detector_db.is_finite() || config.ratio <= 1.0 || config.max_reduction_db <= 0.0 {
        return 0.0;
    }
    let over_db = detector_db - config.threshold_db;
    let slope = 1.0 - 1.0 / config.ratio;
    let raw_reduction = if config.knee_db <= 0.0 {
        if over_db > 0.0 { over_db * slope } else { 0.0 }
    } else {
        let half_knee = config.knee_db * 0.5;
        if over_db <= -half_knee {
            0.0
        } else if over_db >= half_knee {
            over_db * slope
        } else {
            let t = over_db + half_knee;
            (t * t / (2.0 * config.knee_db)) * slope
        }
    };
    raw_reduction.clamp(0.0, config.max_reduction_db)
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), DeEsserError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(DeEsserError::InvalidSampleRate);
    }
    Ok(())
}

fn smooth_env(state: &mut f64, level: f64, attack_coeff: f64, release_coeff: f64) -> f64 {
    let coeff = if level > *state {
        attack_coeff
    } else {
        release_coeff
    };
    *state = flush_denormal(coeff * *state + (1.0 - coeff) * level);
    *state
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (time_ms * 0.001) * sample_rate_hz;
    if samples <= 0.0 {
        0.0
    } else {
        exp_approx(-1.0 / samples).clamp(0.0, 0.999_999)
    }
}

fn sanitize_sample(x: f64, counter: &mut u64) -> f64 {
    if !x.is_finite() {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    flush_denormal(x)
}

fn flush_denormal(x: f64) -> f64 {
    if x.abs() < DENORMAL_THRESHOLD { 0.0 } else { x }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= FLOOR_DB {
        0.0
    } else {
        exp_approx(db * (LN_10 / 20.0))
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= EPS_LINEAR {
        FLOOR_DB
    } else {
        (20.0 / LN_10) * ln_approx(linear)
    }
}

fn exp_approx(x: f64) -> f64 {
    let clamped = x.clamp(-700.0, 700.0);
    let kf = (clamped * LOG2_E + if clamped >= 0.0 { 0.5 } else { -0.5 }) as i64;
    let k = kf as i32;
    let r = clamped - (kf as f64) * LN_2;
    let r2 = r * r;
    let p = 1.0
        + r
        + r2 * (0.5
            + r * (1.0 / 6.0
                + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r * (1.0 / 5_040.0))))));
    let bits = ((k + 1023) as u64) << 52;
    p * f64::from_bits(bits)
}

fn ln_approx(x: f64) -> f64 {
    if x <= 0.0 {
        return FLOOR_DB;
    }
    let bits = x.to_bits();
    let exp_unbiased = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp_unbiased as f64;
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1.0;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let poly = 2.0
        * y
        * (1.0
            + y2 * (1.0 / 3.0
                + y2 * (1.0 / 5.0
                    + y2 * (1.0 / 7.0
                        + y2 * (1.0 / 9.0 + y2 * (1.0 / 11.0 + y2 * (1.0 / 13.0)))))));
    poly + e * LN_2
}

fn sin_cos_approx(theta: f64) -> (f64, f64) {
    let mut x = theta % TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    let mut sign_sin = 1.0;
    let mut sign_cos = 1.0;
    if x > core::f64::consts::FRAC_PI_2 {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -core::f64::consts::FRAC_PI_2 {
        x = -PI - x;
        sign_cos = -1.0;
    }
    if x < 0.0 {
        x = -x;
        sign_sin = -1.0;
    }
    let x2 = x * x;
    let s = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
    let c = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0 + x2 * (-1.0 / 720.0 + x2 * (1.0 / 40_320.0 - x2 / 3_628_800.0))));
    (s * sign_sin, c * sign_cos)
}

#[cfg(test)]
mod tests;
