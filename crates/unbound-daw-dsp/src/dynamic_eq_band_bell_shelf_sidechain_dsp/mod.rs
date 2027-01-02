#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_10: f64 = 1.0 / LN_10;
const SQRT_HALF: f64 = core::f64::consts::FRAC_1_SQRT_2;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FREQ_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.485;
const MAX_TOTAL_GAIN_DB: f64 = 36.0;
const SILENCE_FLOOR_LINEAR: f64 = 1.0e-12;
const SILENCE_FLOOR_DB: f64 = -240.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const ACTIVE_GAIN_EPSILON_DB: f64 = 0.05;
const COEFF_DIRTY_EPSILON: f64 = 1.0e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicEqError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidSidechainFrequency,
    InvalidQFactor,
    InvalidSidechainQFactor,
    InvalidStaticGainDb,
    InvalidThresholdDb,
    InvalidDynamicRangeDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidRmsWindowMs,
    InvalidDetectorMix,
    InvalidSmoothingMs,
    BufferLengthMismatch,
    SidechainLengthMismatch,
}

impl DynamicEqError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须处于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidFrequency => "中心频率无效：必须处于 10 Hz 至奈奎斯特上限之间",
            Self::InvalidSidechainFrequency => {
                "侧链检测频率无效：必须处于 10 Hz 至奈奎斯特上限之间"
            }
            Self::InvalidQFactor => "品质因数 Q 无效：必须处于 0.1 至 24.0 之间",
            Self::InvalidSidechainQFactor => "侧链检测 Q 值无效：必须处于 0.2 至 24.0 之间",
            Self::InvalidStaticGainDb => "静态增益无效：必须处于 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidThresholdDb => "触发阈值无效：必须处于 -80.0 dB 至 12.0 dB 之间",
            Self::InvalidDynamicRangeDb => "动态调制范围无效：必须处于 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidRatio => "斜率压缩比无效：必须处于 1.0 至 20.0 之间",
            Self::InvalidKneeDb => "软拐点宽度无效：必须处于 0.0 dB 至 24.0 dB 之间",
            Self::InvalidAttackMs => "启动时间无效：必须处于 0.1 ms 至 500.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间无效：必须处于 1.0 ms 至 5000.0 ms 之间",
            Self::InvalidRmsWindowMs => "均方根检测窗口无效：必须处于 0.5 ms 至 250.0 ms 之间",
            Self::InvalidDetectorMix => "混合检波权重无效：必须处于 0.0 至 1.0 之间",
            Self::InvalidSmoothingMs => "参数平滑时间无效：必须处于 0.1 ms 至 200.0 ms 之间",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致，无法执行逐块处理",
            Self::SidechainLengthMismatch => "外部侧链缓冲区长度与主信号缓冲区不一致",
        }
    }
}

impl fmt::Display for DynamicEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandFilterShape {
    Bell,
    LowShelf,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicDirection {
    DownwardCompress,
    UpwardExpand,
    DownwardExpand,
    UpwardCompress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainFilterMode {
    BandPass,
    LowPass,
    HighPass,
    Bypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainSource {
    Internal,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqBandConfig {
    pub sample_rate_hz: f64,
    pub shape: BandFilterShape,
    pub freq_hz: f64,
    pub q: f64,
    pub static_gain_db: f64,
    pub direction: DynamicDirection,
    pub threshold_db: f64,
    pub dynamic_range_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub rms_window_ms: f64,
    pub peak_rms_mix: f64,
    pub sidechain_source: SidechainSource,
    pub sidechain_filter: SidechainFilterMode,
    pub sidechain_freq_hz: f64,
    pub sidechain_q: f64,
    pub param_smoothing_ms: f64,
    pub bypass: bool,
    pub sidechain_listen: bool,
}

impl Default for DynamicEqBandConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            shape: BandFilterShape::Bell,
            freq_hz: 1_000.0,
            q: 1.414_213_562_373_095_1,
            static_gain_db: 0.0,
            direction: DynamicDirection::DownwardCompress,
            threshold_db: -18.0,
            dynamic_range_db: 6.0,
            ratio: 3.0,
            knee_db: 6.0,
            attack_ms: 10.0,
            release_ms: 80.0,
            rms_window_ms: 15.0,
            peak_rms_mix: 0.35,
            sidechain_source: SidechainSource::Internal,
            sidechain_filter: SidechainFilterMode::BandPass,
            sidechain_freq_hz: 1_000.0,
            sidechain_q: 1.414_213_562_373_095_1,
            param_smoothing_ms: 10.0,
            bypass: false,
            sidechain_listen: false,
        }
    }
}

impl DynamicEqBandConfig {
    pub fn validate(&self) -> Result<(), DynamicEqError> {
        let max_freq = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        let checks = [
            (
                self.sample_rate_hz,
                MIN_SAMPLE_RATE_HZ,
                MAX_SAMPLE_RATE_HZ,
                DynamicEqError::InvalidSampleRate,
            ),
            (
                self.freq_hz,
                MIN_FREQ_HZ,
                max_freq,
                DynamicEqError::InvalidFrequency,
            ),
            (
                self.sidechain_freq_hz,
                MIN_FREQ_HZ,
                max_freq,
                DynamicEqError::InvalidSidechainFrequency,
            ),
            (self.q, 0.1, 24.0, DynamicEqError::InvalidQFactor),
            (
                self.sidechain_q,
                0.2,
                24.0,
                DynamicEqError::InvalidSidechainQFactor,
            ),
            (
                self.static_gain_db,
                -24.0,
                24.0,
                DynamicEqError::InvalidStaticGainDb,
            ),
            (
                self.threshold_db,
                -80.0,
                12.0,
                DynamicEqError::InvalidThresholdDb,
            ),
            (
                self.dynamic_range_db,
                -24.0,
                24.0,
                DynamicEqError::InvalidDynamicRangeDb,
            ),
            (self.ratio, 1.0, 20.0, DynamicEqError::InvalidRatio),
            (self.knee_db, 0.0, 24.0, DynamicEqError::InvalidKneeDb),
            (self.attack_ms, 0.1, 500.0, DynamicEqError::InvalidAttackMs),
            (
                self.release_ms,
                1.0,
                5_000.0,
                DynamicEqError::InvalidReleaseMs,
            ),
            (
                self.rms_window_ms,
                0.5,
                250.0,
                DynamicEqError::InvalidRmsWindowMs,
            ),
            (
                self.peak_rms_mix,
                0.0,
                1.0,
                DynamicEqError::InvalidDetectorMix,
            ),
            (
                self.param_smoothing_ms,
                0.1,
                200.0,
                DynamicEqError::InvalidSmoothingMs,
            ),
        ];
        for (val, lo, hi, err) in checks {
            if !val.is_finite() || val < lo || val > hi {
                return Err(err);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DynamicEqBandTelemetry {
    pub detector_level_db: f64,
    pub dynamic_gain_db: f64,
    pub total_gain_db: f64,
    pub peak_dynamic_excursion_db: f64,
    pub sidechain_peak_linear: f64,
    pub active_samples: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SvfCoefficients {
    a1: f64,
    a2: f64,
    a3: f64,
    k: f64,
    m0: f64,
    m1: f64,
    m2: f64,
}

impl SvfCoefficients {
    fn unity() -> Self {
        Self {
            a1: 1.0,
            a2: 0.0,
            a3: 0.0,
            k: 1.0,
            m0: 1.0,
            m1: 0.0,
            m2: 0.0,
        }
    }

    fn from_g_k(g: f64, k: f64, m0: f64, m1: f64, m2: f64) -> Self {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        Self {
            a1,
            a2,
            a3: g * a2,
            k,
            m0,
            m1,
            m2,
        }
    }

    fn compute_eq(shape: BandFilterShape, freq_hz: f64, q: f64, gain_db: f64, fs: f64) -> Self {
        let fc = clamp_f64(freq_hz, MIN_FREQ_HZ, fs * MAX_NYQUIST_RATIO);
        let cq = clamp_f64(q, 0.1, 24.0);
        let cg = clamp_f64(gain_db, -MAX_TOTAL_GAIN_DB, MAX_TOTAL_GAIN_DB);
        let a_amp = pow10_approx(cg * 0.025);
        let a_sq = a_amp * a_amp;
        let g0 = tan_approx(PI * fc / fs);
        match shape {
            BandFilterShape::Bell => {
                let k = 1.0 / (cq * a_amp);
                Self::from_g_k(g0, k, 1.0, k * (a_sq - 1.0), 0.0)
            }
            BandFilterShape::LowShelf => {
                let k = 1.0 / cq;
                Self::from_g_k(
                    g0 / sqrt_approx(a_amp),
                    k,
                    1.0,
                    k * (a_amp - 1.0),
                    a_sq - 1.0,
                )
            }
            BandFilterShape::HighShelf => {
                let k = 1.0 / cq;
                Self::from_g_k(
                    g0 * sqrt_approx(a_amp),
                    k,
                    a_sq,
                    k * (1.0 - a_amp) * a_amp,
                    1.0 - a_sq,
                )
            }
        }
    }

    fn compute_sidechain(mode: SidechainFilterMode, freq_hz: f64, q: f64, fs: f64) -> Self {
        if mode == SidechainFilterMode::Bypass {
            return Self::unity();
        }
        let fc = clamp_f64(freq_hz, MIN_FREQ_HZ, fs * MAX_NYQUIST_RATIO);
        let g = tan_approx(PI * fc / fs);
        let k = 1.0 / clamp_f64(q, 0.2, 24.0);
        match mode {
            SidechainFilterMode::BandPass => Self::from_g_k(g, k, 0.0, k, 0.0),
            SidechainFilterMode::LowPass => Self::from_g_k(g, k, 0.0, 0.0, 1.0),
            SidechainFilterMode::HighPass => Self::from_g_k(g, k, 1.0, -k, -1.0),
            SidechainFilterMode::Bypass => Self::unity(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct SvfState {
    ic1eq: f64,
    ic2eq: f64,
}

impl SvfState {
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn process(&mut self, input: f64, c: &SvfCoefficients) -> f64 {
        let v3 = input - self.ic2eq;
        let v1 = c.a1 * self.ic1eq + c.a2 * v3;
        let v2 = self.ic2eq + c.a2 * self.ic1eq + c.a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        flush_denormal(c.m0 * input + c.m1 * v1 + c.m2 * v2)
    }
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoothers {
    cur: [f64; 6],
    tgt: [f64; 6],
    alpha: f64,
}

impl ParamSmoothers {
    fn from_config(c: &DynamicEqBandConfig) -> Self {
        let vals = Self::pack(c);
        Self {
            cur: vals,
            tgt: vals,
            alpha: one_pole_alpha(c.param_smoothing_ms, c.sample_rate_hz),
        }
    }

    fn pack(c: &DynamicEqBandConfig) -> [f64; 6] {
        [
            c.freq_hz,
            c.q,
            c.static_gain_db,
            c.sidechain_freq_hz,
            c.sidechain_q,
            if c.bypass { 0.0 } else { 1.0 },
        ]
    }

    fn snap(&mut self, c: &DynamicEqBandConfig) {
        let vals = Self::pack(c);
        self.cur = vals;
        self.tgt = vals;
    }

    fn set_target(&mut self, c: &DynamicEqBandConfig) {
        self.tgt = Self::pack(c);
        self.alpha = one_pole_alpha(c.param_smoothing_ms, c.sample_rate_hz);
    }

    fn step(&mut self, idx: usize) -> f64 {
        let diff = self.tgt[idx] - self.cur[idx];
        if abs_f64(diff) <= 1.0e-12 {
            self.cur[idx] = self.tgt[idx];
        } else {
            self.cur[idx] = flush_denormal(self.cur[idx] + self.alpha * diff);
        }
        self.cur[idx]
    }
}

#[derive(Debug, Clone, Copy)]
struct HybridEnvelopeDetector {
    rms_energy: f64,
    peak_env: f64,
    rms_alpha: f64,
    peak_attack_alpha: f64,
    peak_release_alpha: f64,
    peak_rms_mix: f64,
}

impl HybridEnvelopeDetector {
    fn new(c: &DynamicEqBandConfig) -> Self {
        let mut d = Self {
            rms_energy: 0.0,
            peak_env: 0.0,
            rms_alpha: 0.0,
            peak_attack_alpha: 0.0,
            peak_release_alpha: 0.0,
            peak_rms_mix: c.peak_rms_mix,
        };
        d.update_params(c);
        d
    }

    fn update_params(&mut self, c: &DynamicEqBandConfig) {
        self.rms_alpha = one_pole_alpha(c.rms_window_ms, c.sample_rate_hz);
        self.peak_attack_alpha = one_pole_alpha(min_f64(c.attack_ms, 1.0), c.sample_rate_hz);
        self.peak_release_alpha = one_pole_alpha(c.release_ms, c.sample_rate_hz);
        self.peak_rms_mix = c.peak_rms_mix;
    }

    fn reset(&mut self) {
        self.rms_energy = 0.0;
        self.peak_env = 0.0;
    }

    fn process(&mut self, sample: f64) -> f64 {
        let x = sanitize_sample(sample);
        self.rms_energy = max_f64(
            0.0,
            flush_denormal(self.rms_energy + self.rms_alpha * (x * x - self.rms_energy)),
        );
        let rms_lin = sqrt_approx(self.rms_energy);
        let abs_x = abs_f64(x);
        let pa = if abs_x > self.peak_env {
            self.peak_attack_alpha
        } else {
            self.peak_release_alpha
        };
        self.peak_env = flush_denormal(self.peak_env + pa * (abs_x - self.peak_env));
        linear_to_db((1.0 - self.peak_rms_mix) * rms_lin + self.peak_rms_mix * self.peak_env)
    }
}

#[derive(Debug, Clone)]
struct DynamicEqCore {
    config: DynamicEqBandConfig,
    main_coeffs: SvfCoefficients,
    sc_coeffs: SvfCoefficients,
    detector: HybridEnvelopeDetector,
    smoothers: ParamSmoothers,
    current_dynamic_gain_db: f64,
    attack_alpha: f64,
    release_alpha: f64,
    last_main: [f64; 3],
    last_sc: [f64; 2],
    last_telemetry: DynamicEqBandTelemetry,
}

impl DynamicEqCore {
    fn new(config: DynamicEqBandConfig) -> Result<Self, DynamicEqError> {
        config.validate()?;
        let fs = config.sample_rate_hz;
        let main_coeffs = SvfCoefficients::compute_eq(
            config.shape,
            config.freq_hz,
            config.q,
            config.static_gain_db,
            fs,
        );
        let sc_coeffs = SvfCoefficients::compute_sidechain(
            config.sidechain_filter,
            config.sidechain_freq_hz,
            config.sidechain_q,
            fs,
        );
        Ok(Self {
            main_coeffs,
            sc_coeffs,
            detector: HybridEnvelopeDetector::new(&config),
            smoothers: ParamSmoothers::from_config(&config),
            current_dynamic_gain_db: 0.0,
            attack_alpha: one_pole_alpha(config.attack_ms, fs),
            release_alpha: one_pole_alpha(config.release_ms, fs),
            last_main: [config.freq_hz, config.q, config.static_gain_db],
            last_sc: [config.sidechain_freq_hz, config.sidechain_q],
            last_telemetry: DynamicEqBandTelemetry {
                detector_level_db: SILENCE_FLOOR_DB,
                total_gain_db: config.static_gain_db,
                ..DynamicEqBandTelemetry::default()
            },
            config,
        })
    }

    fn reset(&mut self) {
        let c = self.config;
        self.detector.reset();
        self.current_dynamic_gain_db = 0.0;
        self.smoothers.snap(&c);
        self.main_coeffs = SvfCoefficients::compute_eq(
            c.shape,
            c.freq_hz,
            c.q,
            c.static_gain_db,
            c.sample_rate_hz,
        );
        self.sc_coeffs = SvfCoefficients::compute_sidechain(
            c.sidechain_filter,
            c.sidechain_freq_hz,
            c.sidechain_q,
            c.sample_rate_hz,
        );
        self.last_main = [c.freq_hz, c.q, c.static_gain_db];
        self.last_sc = [c.sidechain_freq_hz, c.sidechain_q];
        self.last_telemetry = DynamicEqBandTelemetry {
            detector_level_db: SILENCE_FLOOR_DB,
            total_gain_db: c.static_gain_db,
            ..DynamicEqBandTelemetry::default()
        };
    }

    fn update_config(&mut self, next: DynamicEqBandConfig) -> Result<(), DynamicEqError> {
        next.validate()?;
        let shape_changed = next.shape != self.config.shape;
        let sc_changed = next.sidechain_filter != self.config.sidechain_filter;
        let sr_changed = abs_f64(next.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        self.config = next;
        self.smoothers.set_target(&next);
        self.attack_alpha = one_pole_alpha(next.attack_ms, next.sample_rate_hz);
        self.release_alpha = one_pole_alpha(next.release_ms, next.sample_rate_hz);
        self.detector.update_params(&next);
        if shape_changed || sr_changed {
            let total = clamp_f64(
                self.smoothers.cur[2] + self.current_dynamic_gain_db,
                -MAX_TOTAL_GAIN_DB,
                MAX_TOTAL_GAIN_DB,
            );
            self.main_coeffs = SvfCoefficients::compute_eq(
                next.shape,
                self.smoothers.cur[0],
                self.smoothers.cur[1],
                total,
                next.sample_rate_hz,
            );
            self.last_main = [self.smoothers.cur[0], self.smoothers.cur[1], total];
        }
        if sc_changed || sr_changed {
            self.sc_coeffs = SvfCoefficients::compute_sidechain(
                next.sidechain_filter,
                self.smoothers.cur[3],
                self.smoothers.cur[4],
                next.sample_rate_hz,
            );
            self.last_sc = [self.smoothers.cur[3], self.smoothers.cur[4]];
        }
        Ok(())
    }

    fn advance_sidechain_coeffs(&mut self) {
        let sc_f = self.smoothers.step(3);
        let sc_q = self.smoothers.step(4);
        if abs_f64(sc_f - self.last_sc[0]) > COEFF_DIRTY_EPSILON
            || abs_f64(sc_q - self.last_sc[1]) > COEFF_DIRTY_EPSILON
        {
            self.sc_coeffs = SvfCoefficients::compute_sidechain(
                self.config.sidechain_filter,
                sc_f,
                sc_q,
                self.config.sample_rate_hz,
            );
            self.last_sc = [sc_f, sc_q];
        }
    }

    fn step_dynamics_and_main_coeffs(&mut self, detector_in: f64, sc_peak: f64) -> f64 {
        let detector_db = self.detector.process(detector_in);
        let target_delta = compute_target_dynamic_gain_db(
            detector_db,
            self.config.direction,
            self.config.threshold_db,
            self.config.dynamic_range_db,
            self.config.ratio,
            self.config.knee_db,
        );
        let alpha = if abs_f64(target_delta) > abs_f64(self.current_dynamic_gain_db) {
            self.attack_alpha
        } else {
            self.release_alpha
        };
        self.current_dynamic_gain_db = flush_denormal(
            self.current_dynamic_gain_db + alpha * (target_delta - self.current_dynamic_gain_db),
        );

        let freq = self.smoothers.step(0);
        let q = self.smoothers.step(1);
        let total = clamp_f64(
            self.smoothers.step(2) + self.current_dynamic_gain_db,
            -MAX_TOTAL_GAIN_DB,
            MAX_TOTAL_GAIN_DB,
        );
        if abs_f64(freq - self.last_main[0]) > COEFF_DIRTY_EPSILON
            || abs_f64(q - self.last_main[1]) > COEFF_DIRTY_EPSILON
            || abs_f64(total - self.last_main[2]) > COEFF_DIRTY_EPSILON
        {
            self.main_coeffs = SvfCoefficients::compute_eq(
                self.config.shape,
                freq,
                q,
                total,
                self.config.sample_rate_hz,
            );
            self.last_main = [freq, q, total];
        }

        let abs_dyn = abs_f64(self.current_dynamic_gain_db);
        self.last_telemetry = DynamicEqBandTelemetry {
            detector_level_db: detector_db,
            dynamic_gain_db: self.current_dynamic_gain_db,
            total_gain_db: total,
            peak_dynamic_excursion_db: abs_dyn,
            sidechain_peak_linear: sc_peak,
            active_samples: usize::from(abs_dyn > ACTIVE_GAIN_EPSILON_DB),
        };
        self.smoothers.step(5)
    }
}

#[derive(Debug, Clone)]
pub struct DynamicEqBand {
    core: DynamicEqCore,
    main_svf: SvfState,
    sc_svf: SvfState,
}

impl DynamicEqBand {
    pub fn new(config: DynamicEqBandConfig) -> Result<Self, DynamicEqError> {
        Ok(Self {
            core: DynamicEqCore::new(config)?,
            main_svf: SvfState::default(),
            sc_svf: SvfState::default(),
        })
    }

    pub fn config(&self) -> &DynamicEqBandConfig {
        &self.core.config
    }

    pub fn telemetry(&self) -> DynamicEqBandTelemetry {
        self.core.last_telemetry
    }

    pub fn reset(&mut self) {
        self.main_svf.reset();
        self.sc_svf.reset();
        self.core.reset();
    }

    pub fn update_config(&mut self, next: DynamicEqBandConfig) -> Result<(), DynamicEqError> {
        self.core.update_config(next)
    }

    pub fn process_sample(&mut self, input: f64, external_sidechain: Option<f64>) -> f64 {
        let dry = sanitize_sample(input);
        let sc_raw = match (self.core.config.sidechain_source, external_sidechain) {
            (SidechainSource::External, Some(ext)) => sanitize_sample(ext),
            (SidechainSource::External, None) => 0.0,
            (SidechainSource::Internal, _) => dry,
        };
        self.core.advance_sidechain_coeffs();
        let sc_filt = if self.core.config.sidechain_filter == SidechainFilterMode::Bypass {
            sc_raw
        } else {
            self.sc_svf.process(sc_raw, &self.core.sc_coeffs)
        };
        let wet_mix = self
            .core
            .step_dynamics_and_main_coeffs(sc_filt, abs_f64(sc_filt));
        let wet = self.main_svf.process(dry, &self.core.main_coeffs);
        let out = if self.core.config.sidechain_listen {
            sc_filt
        } else {
            dry + wet_mix * (wet - dry)
        };
        flush_denormal(out)
    }

    pub fn process_sample_f32(&mut self, input: f32, external_sidechain: Option<f32>) -> f32 {
        self.process_sample(input as f64, external_sidechain.map(|v| v as f64)) as f32
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
        external_sidechain: Option<&[f64]>,
    ) -> Result<DynamicEqBandTelemetry, DynamicEqError> {
        check_block_lens(
            input.len(),
            output.len(),
            external_sidechain.map(|s| s.len()),
        )?;
        let mut acc = TelemetryAccumulator::default();
        for i in 0..input.len() {
            output[i] = self.process_sample(input[i], external_sidechain.map(|s| s[i]));
            acc.record(&self.core.last_telemetry);
        }
        let summary = acc.finish(&self.core.last_telemetry);
        self.core.last_telemetry = summary;
        Ok(summary)
    }

    pub fn process_block_in_place(
        &mut self,
        buffer: &mut [f64],
        external_sidechain: Option<&[f64]>,
    ) -> Result<DynamicEqBandTelemetry, DynamicEqError> {
        check_block_lens(
            buffer.len(),
            buffer.len(),
            external_sidechain.map(|s| s.len()),
        )?;
        let mut acc = TelemetryAccumulator::default();
        for i in 0..buffer.len() {
            buffer[i] = self.process_sample(buffer[i], external_sidechain.map(|s| s[i]));
            acc.record(&self.core.last_telemetry);
        }
        let summary = acc.finish(&self.core.last_telemetry);
        self.core.last_telemetry = summary;
        Ok(summary)
    }

    pub fn process_block_f32(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        external_sidechain: Option<&[f32]>,
    ) -> Result<DynamicEqBandTelemetry, DynamicEqError> {
        check_block_lens(
            input.len(),
            output.len(),
            external_sidechain.map(|s| s.len()),
        )?;
        let mut acc = TelemetryAccumulator::default();
        for i in 0..input.len() {
            output[i] = self.process_sample_f32(input[i], external_sidechain.map(|s| s[i]));
            acc.record(&self.core.last_telemetry);
        }
        let summary = acc.finish(&self.core.last_telemetry);
        self.core.last_telemetry = summary;
        Ok(summary)
    }

    pub fn magnitude_response_db(&self, probe_freq_hz: f64) -> f64 {
        svf_magnitude_response_db(
            &self.core.main_coeffs,
            probe_freq_hz,
            self.core.config.sample_rate_hz,
        )
    }

    pub fn sidechain_magnitude_response_db(&self, probe_freq_hz: f64) -> f64 {
        if self.core.config.sidechain_filter == SidechainFilterMode::Bypass {
            return 0.0;
        }
        svf_magnitude_response_db(
            &self.core.sc_coeffs,
            probe_freq_hz,
            self.core.config.sample_rate_hz,
        )
    }
}

#[derive(Debug, Clone)]
pub struct StereoDynamicEqBand {
    core: DynamicEqCore,
    left_svf: SvfState,
    right_svf: SvfState,
    left_sc_svf: SvfState,
    right_sc_svf: SvfState,
}

impl StereoDynamicEqBand {
    pub fn new(config: DynamicEqBandConfig) -> Result<Self, DynamicEqError> {
        Ok(Self {
            core: DynamicEqCore::new(config)?,
            left_svf: SvfState::default(),
            right_svf: SvfState::default(),
            left_sc_svf: SvfState::default(),
            right_sc_svf: SvfState::default(),
        })
    }

    pub fn telemetry(&self) -> DynamicEqBandTelemetry {
        self.core.last_telemetry
    }

    pub fn reset(&mut self) {
        self.left_svf.reset();
        self.right_svf.reset();
        self.left_sc_svf.reset();
        self.right_sc_svf.reset();
        self.core.reset();
    }

    pub fn update_config(&mut self, next: DynamicEqBandConfig) -> Result<(), DynamicEqError> {
        self.core.update_config(next)
    }

    pub fn process_frame(
        &mut self,
        left_in: f64,
        right_in: f64,
        ext_sc_left: Option<f64>,
        ext_sc_right: Option<f64>,
    ) -> (f64, f64) {
        let dry_l = sanitize_sample(left_in);
        let dry_r = sanitize_sample(right_in);
        let (sc_l_raw, sc_r_raw) = match self.core.config.sidechain_source {
            SidechainSource::Internal => (dry_l, dry_r),
            SidechainSource::External => (
                ext_sc_left.map(sanitize_sample).unwrap_or(0.0),
                ext_sc_right.map(sanitize_sample).unwrap_or(0.0),
            ),
        };
        self.core.advance_sidechain_coeffs();
        let (sc_l, sc_r) = if self.core.config.sidechain_filter == SidechainFilterMode::Bypass {
            (sc_l_raw, sc_r_raw)
        } else {
            (
                self.left_sc_svf.process(sc_l_raw, &self.core.sc_coeffs),
                self.right_sc_svf.process(sc_r_raw, &self.core.sc_coeffs),
            )
        };
        let linked = sqrt_approx(0.5 * (sc_l * sc_l + sc_r * sc_r));
        let wet_mix = self
            .core
            .step_dynamics_and_main_coeffs(linked, max_f64(abs_f64(sc_l), abs_f64(sc_r)));
        let wet_l = self.left_svf.process(dry_l, &self.core.main_coeffs);
        let wet_r = self.right_svf.process(dry_r, &self.core.main_coeffs);
        if self.core.config.sidechain_listen {
            (flush_denormal(sc_l), flush_denormal(sc_r))
        } else {
            (
                flush_denormal(dry_l + wet_mix * (wet_l - dry_l)),
                flush_denormal(dry_r + wet_mix * (wet_r - dry_r)),
            )
        }
    }

    pub fn process_stereo_block_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        ext_sc_left: Option<&[f64]>,
        ext_sc_right: Option<&[f64]>,
    ) -> Result<DynamicEqBandTelemetry, DynamicEqError> {
        check_block_lens(left.len(), right.len(), ext_sc_left.map(|s| s.len()))?;
        check_block_lens(left.len(), right.len(), ext_sc_right.map(|s| s.len()))?;
        let mut acc = TelemetryAccumulator::default();
        for i in 0..left.len() {
            let (l, r) = self.process_frame(
                left[i],
                right[i],
                ext_sc_left.map(|b| b[i]),
                ext_sc_right.map(|b| b[i]),
            );
            left[i] = l;
            right[i] = r;
            acc.record(&self.core.last_telemetry);
        }
        let summary = acc.finish(&self.core.last_telemetry);
        self.core.last_telemetry = summary;
        Ok(summary)
    }
}

#[derive(Default)]
struct TelemetryAccumulator {
    peak_excursion: f64,
    sc_peak: f64,
    active_count: usize,
}

impl TelemetryAccumulator {
    fn record(&mut self, t: &DynamicEqBandTelemetry) {
        self.peak_excursion = max_f64(self.peak_excursion, t.peak_dynamic_excursion_db);
        self.sc_peak = max_f64(self.sc_peak, t.sidechain_peak_linear);
        self.active_count += t.active_samples;
    }

    fn finish(&self, latest: &DynamicEqBandTelemetry) -> DynamicEqBandTelemetry {
        DynamicEqBandTelemetry {
            detector_level_db: latest.detector_level_db,
            dynamic_gain_db: latest.dynamic_gain_db,
            total_gain_db: latest.total_gain_db,
            peak_dynamic_excursion_db: self.peak_excursion,
            sidechain_peak_linear: self.sc_peak,
            active_samples: self.active_count,
        }
    }
}

fn check_block_lens(a: usize, b: usize, sc: Option<usize>) -> Result<(), DynamicEqError> {
    if a != b {
        return Err(DynamicEqError::BufferLengthMismatch);
    }
    if let Some(sc_len) = sc {
        if sc_len != a {
            return Err(DynamicEqError::SidechainLengthMismatch);
        }
    }
    Ok(())
}

pub fn compute_target_dynamic_gain_db(
    detector_db: f64,
    direction: DynamicDirection,
    threshold_db: f64,
    dynamic_range_db: f64,
    ratio: f64,
    knee_db: f64,
) -> f64 {
    let max_exc = abs_f64(dynamic_range_db);
    if max_exc <= 1.0e-12 || ratio <= 1.0 + 1.0e-12 {
        return 0.0;
    }
    let slope = 1.0 - 1.0 / ratio;
    let delta = match direction {
        DynamicDirection::DownwardCompress | DynamicDirection::UpwardExpand => {
            detector_db - threshold_db
        }
        DynamicDirection::DownwardExpand | DynamicDirection::UpwardCompress => {
            threshold_db - detector_db
        }
    };
    let effective = if knee_db <= 1.0e-9 {
        max_f64(delta, 0.0)
    } else if delta <= -0.5 * knee_db {
        0.0
    } else if delta >= 0.5 * knee_db {
        delta
    } else {
        let s = delta + 0.5 * knee_db;
        (s * s) / (2.0 * knee_db)
    };
    let mag = min_f64(effective * slope, max_exc);
    match direction {
        DynamicDirection::DownwardCompress | DynamicDirection::DownwardExpand => -mag,
        DynamicDirection::UpwardExpand | DynamicDirection::UpwardCompress => mag,
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= SILENCE_FLOOR_DB {
        0.0
    } else {
        pow10_approx(db * 0.05)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= SILENCE_FLOOR_LINEAR {
        SILENCE_FLOOR_DB
    } else {
        20.0 * log10_approx(linear)
    }
}

fn svf_magnitude_response_db(c: &SvfCoefficients, probe_freq_hz: f64, fs: f64) -> f64 {
    let w = TAU * clamp_f64(probe_freq_hz, 1.0, fs * 0.499) / fs;
    let (sin_w, cos_w) = sin_cos_approx(w);
    if abs_f64(1.0 + cos_w) < 1.0e-12 {
        return linear_to_db(abs_f64(c.m0));
    }
    let r = (sin_w / (1.0 + cos_w)) / (c.a2 / c.a1);
    let num_re = c.m0 * (1.0 - r * r) + c.m2;
    let num_im = (c.m0 * c.k + c.m1) * r;
    let den_re = 1.0 - r * r;
    let den_im = c.k * r;
    let den_sq = den_re * den_re + den_im * den_im;
    if den_sq <= 1.0e-24 {
        0.0
    } else {
        linear_to_db(sqrt_approx((num_re * num_re + num_im * num_im) / den_sq))
    }
}

fn one_pole_alpha(time_ms: f64, fs: f64) -> f64 {
    1.0 - exp_approx(-1.0 / max_f64(time_ms * 0.001 * fs, 1.0))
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

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() {
        flush_denormal(x)
    } else {
        0.0
    }
}

fn sqrt_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let half_exp = ((((bits >> 52) & 0x7ff) as i64 - 1023) >> 1) + 1023;
    let mut y = f64::from_bits(((half_exp as u64) << 52) | (bits & 0x000f_ffff_ffff_ffff));
    for _ in 0..5 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() || x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let kf = x / LN_2;
    let k = if kf >= 0.0 {
        (kf + 0.5) as i64
    } else {
        (kf - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0
                            + r * (1.0 / 720.0
                                + r * (1.0 / 5_040.0
                                    + r * (1.0 / 40_320.0 + r * (1.0 / 362_880.0)))))))));
    poly * f64::from_bits(((k + 1023) as u64) << 52)
}

fn ln_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52));
    if m < SQRT_HALF {
        m *= 2.0;
        exp -= 1;
    } else if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let s = t
        * (1.0
            + t2 * (1.0 / 3.0
                + t2 * (1.0 / 5.0
                    + t2 * (1.0 / 7.0
                        + t2 * (1.0 / 9.0 + t2 * (1.0 / 11.0 + t2 * (1.0 / 13.0)))))));
    2.0 * s + (exp as f64) * LN_2
}

fn pow10_approx(x: f64) -> f64 {
    exp_approx(x * LN_10)
}

fn log10_approx(x: f64) -> f64 {
    ln_approx(x) * INV_LN_10
}

fn sin_cos_approx(x: f64) -> (f64, f64) {
    let mut a = x - ((x / TAU) as i64 as f64) * TAU;
    if a > PI {
        a -= TAU;
    } else if a < -PI {
        a += TAU;
    }
    let mut cos_sign = 1.0;
    if a > HALF_PI {
        a = PI - a;
        cos_sign = -1.0;
    } else if a < -HALF_PI {
        a = -PI - a;
        cos_sign = -1.0;
    }
    let a2 = a * a;
    let s = a
        * (1.0
            - a2 * (1.0 / 6.0
                - a2 * (1.0 / 120.0
                    - a2 * (1.0 / 5_040.0 - a2 * (1.0 / 362_880.0 - a2 * (1.0 / 39_916_800.0))))));
    let c = cos_sign
        * (1.0
            - a2 * (0.5
                - a2 * (1.0 / 24.0
                    - a2 * (1.0 / 720.0 - a2 * (1.0 / 40_320.0 - a2 * (1.0 / 3_628_800.0))))));
    (s, c)
}

fn tan_approx(x: f64) -> f64 {
    let (s, c) = sin_cos_approx(clamp_f64(x, -HALF_PI + 1.0e-5, HALF_PI - 1.0e-5));
    s / c
}
