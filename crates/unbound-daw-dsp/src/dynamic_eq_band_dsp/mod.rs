use core::f64::consts::PI;
use core::fmt;

#[cfg(test)]
mod tests;

pub const DYNAMIC_EQ_BAND_COUNT: usize = 4;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const MIN_FREQ_HZ: f32 = 20.0;
pub const MAX_FREQ_NYQUIST_RATIO: f32 = 0.45;
pub const MIN_Q: f32 = 0.1;
pub const MAX_Q: f32 = 18.0;
pub const MAX_DYNAMIC_Q_LIMIT: f32 = 24.0;
pub const MIN_GAIN_DB: f32 = -24.0;
pub const MAX_GAIN_DB: f32 = 24.0;
pub const MIN_DYNAMIC_RANGE_DB: f32 = 0.0;
pub const MAX_DYNAMIC_RANGE_DB: f32 = 24.0;
pub const MIN_THRESHOLD_DB: f32 = -80.0;
pub const MAX_THRESHOLD_DB: f32 = 6.0;
pub const MIN_RATIO: f32 = 1.0;
pub const MAX_RATIO: f32 = 20.0;
pub const MIN_KNEE_DB: f32 = 0.0;
pub const MAX_KNEE_DB: f32 = 24.0;
pub const MIN_TIME_MS: f32 = 0.1;
pub const MAX_ATTACK_MS: f32 = 500.0;
pub const MAX_RELEASE_MS: f32 = 2_000.0;
pub const MIN_Q_COMPRESS: f32 = 0.0;
pub const MAX_Q_COMPRESS: f32 = 4.0;
pub const MIN_BYPASS_FADE_MS: f32 = 0.0;
pub const MAX_BYPASS_FADE_MS: f32 = 200.0;

const DENORMAL_GUARD_F32: f32 = 1.0e-30;
const DENORMAL_GUARD_F64: f64 = 1.0e-24;
const LEVEL_FLOOR_LINEAR: f64 = 1.0e-12;
const EQ_DEADBAND_DB: f64 = 1.0e-4;
const MIN_BYPASS_STEP_MS: f64 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicEqError {
    InvalidSampleRate,
    InvalidBandIndex,
    InvalidFrequency,
    InvalidQ,
    InvalidSidechainQ,
    InvalidStaticGain,
    InvalidDynamicRange,
    InvalidThreshold,
    InvalidRatio,
    InvalidKnee,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidQCompress,
    InvalidBypassFadeMs,
    BufferLengthMismatch,
}

impl DynamicEqError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且介于 8000 Hz 与 384000 Hz 之间",
            Self::InvalidBandIndex => "频段索引越界，仅支持 0 到 3 共四个频段",
            Self::InvalidFrequency => {
                "频段中心频率无效，必须为有限数值且介于 20 Hz 与奈奎斯特频率的 0.45 倍之间"
            }
            Self::InvalidQ => "频段 Q 值无效，必须为有限数值且介于 0.1 与 18.0 之间",
            Self::InvalidSidechainQ => {
                "侧链检测滤波器 Q 值无效，必须为有限数值且介于 0.1 与 18.0 之间"
            }
            Self::InvalidStaticGain => "静态增益无效，必须为有限数值且介于 -24 dB 与 24 dB 之间",
            Self::InvalidDynamicRange => {
                "动态增益范围无效，必须为有限数值且介于 0 dB 与 24 dB 之间"
            }
            Self::InvalidThreshold => "动态触发阈值无效，必须为有限数值且介于 -80 dB 与 6 dB 之间",
            Self::InvalidRatio => "动态压缩或提升比率无效，必须为有限数值且介于 1.0 与 20.0 之间",
            Self::InvalidKnee => "软拐点宽度无效，必须为有限数值且介于 0 dB 与 24 dB 之间",
            Self::InvalidAttackMs => "起音时间无效，必须为有限数值且介于 0.1 ms 与 500 ms 之间",
            Self::InvalidReleaseMs => "释放时间无效，必须为有限数值且介于 0.1 ms 与 2000 ms 之间",
            Self::InvalidQCompress => "动态 Q 值压缩系数无效，必须为有限数值且介于 0.0 与 4.0 之间",
            Self::InvalidBypassFadeMs => {
                "旁通淡化时间无效，必须为有限数值且介于 0 ms 与 200 ms 之间"
            }
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for DynamicEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for DynamicEqError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandFilterShape {
    LowShelf,
    Peak,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicDirection {
    Attenuate,
    Boost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqBandParams {
    pub enabled: bool,
    pub bypassed: bool,
    pub shape: BandFilterShape,
    pub direction: DynamicDirection,
    pub detector_mode: DetectorMode,
    pub freq_hz: f32,
    pub q: f32,
    pub static_gain_db: f32,
    pub dynamic_range_db: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub knee_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub q_dynamic_compress: f32,
    pub sidechain_q: f32,
}

impl DynamicEqBandParams {
    pub fn new_default(shape: BandFilterShape, freq_hz: f32) -> Self {
        let default_q = match shape {
            BandFilterShape::LowShelf | BandFilterShape::HighShelf => 0.707,
            BandFilterShape::Peak => 1.414,
        };
        Self {
            enabled: true,
            bypassed: false,
            shape,
            direction: DynamicDirection::Attenuate,
            detector_mode: DetectorMode::Peak,
            freq_hz,
            q: default_q,
            static_gain_db: 0.0,
            dynamic_range_db: 6.0,
            threshold_db: -20.0,
            ratio: 3.0,
            knee_db: 3.0,
            attack_ms: 8.0,
            release_ms: 120.0,
            q_dynamic_compress: 0.5,
            sidechain_q: default_q,
        }
    }

    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), DynamicEqError> {
        validate_sample_rate(sample_rate_hz)?;
        let max_freq = sample_rate_hz * MAX_FREQ_NYQUIST_RATIO;
        if !self.freq_hz.is_finite() || self.freq_hz < MIN_FREQ_HZ || self.freq_hz > max_freq {
            return Err(DynamicEqError::InvalidFrequency);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(DynamicEqError::InvalidQ);
        }
        if !self.sidechain_q.is_finite() || self.sidechain_q < MIN_Q || self.sidechain_q > MAX_Q {
            return Err(DynamicEqError::InvalidSidechainQ);
        }
        if !self.static_gain_db.is_finite()
            || self.static_gain_db < MIN_GAIN_DB
            || self.static_gain_db > MAX_GAIN_DB
        {
            return Err(DynamicEqError::InvalidStaticGain);
        }
        if !self.dynamic_range_db.is_finite()
            || self.dynamic_range_db < MIN_DYNAMIC_RANGE_DB
            || self.dynamic_range_db > MAX_DYNAMIC_RANGE_DB
        {
            return Err(DynamicEqError::InvalidDynamicRange);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DynamicEqError::InvalidThreshold);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DynamicEqError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(DynamicEqError::InvalidKnee);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_TIME_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DynamicEqError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_TIME_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DynamicEqError::InvalidReleaseMs);
        }
        if !self.q_dynamic_compress.is_finite()
            || self.q_dynamic_compress < MIN_Q_COMPRESS
            || self.q_dynamic_compress > MAX_Q_COMPRESS
        {
            return Err(DynamicEqError::InvalidQCompress);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqConfig {
    pub sample_rate_hz: f32,
    pub global_bypass: bool,
    pub bypass_fade_ms: f32,
    pub bands: [DynamicEqBandParams; DYNAMIC_EQ_BAND_COUNT],
}

impl DynamicEqConfig {
    pub fn default_four_band(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            global_bypass: false,
            bypass_fade_ms: 10.0,
            bands: [
                DynamicEqBandParams::new_default(BandFilterShape::LowShelf, 80.0),
                DynamicEqBandParams::new_default(BandFilterShape::Peak, 400.0),
                DynamicEqBandParams::new_default(BandFilterShape::Peak, 2_500.0),
                DynamicEqBandParams::new_default(BandFilterShape::HighShelf, 9_000.0),
            ],
        }
    }

    pub fn validate(&self) -> Result<(), DynamicEqError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_bypass_fade_ms(self.bypass_fade_ms)?;
        for band in &self.bands {
            band.validate(self.sample_rate_hz)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandTelemetry {
    pub detector_db: f32,
    pub dynamic_gain_db: f32,
    pub applied_gain_db: f32,
    pub effective_q: f32,
    pub is_active: bool,
}

impl Default for BandTelemetry {
    fn default() -> Self {
        Self {
            detector_db: -120.0,
            dynamic_gain_db: 0.0,
            applied_gain_db: 0.0,
            effective_q: 1.0,
            is_active: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqTelemetry {
    pub bands: [BandTelemetry; DYNAMIC_EQ_BAND_COUNT],
    pub bypass_mix: f32,
    pub sanitized_input_count: u64,
    pub sanitized_state_count: u64,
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

    fn sanitize(&mut self, sanitized_state_count: &mut u64) {
        self.ic1eq = sanitize_f64(self.ic1eq, sanitized_state_count);
        self.ic2eq = sanitize_f64(self.ic2eq, sanitized_state_count);
    }
}

#[derive(Debug, Clone, Copy)]
struct SvfCoeffs {
    a1: f64,
    a2: f64,
    a3: f64,
    k: f64,
    m0: f64,
    m1: f64,
    m2: f64,
}

impl SvfCoeffs {
    fn identity() -> Self {
        Self {
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            k: 1.0,
            m0: 1.0,
            m1: 0.0,
            m2: 0.0,
        }
    }

    fn compute_eq(
        shape: BandFilterShape,
        sample_rate_hz: f64,
        freq_hz: f64,
        q: f64,
        gain_db: f64,
    ) -> Self {
        if gain_db.abs() < EQ_DEADBAND_DB {
            return Self::identity();
        }
        let max_fc = sample_rate_hz * (MAX_FREQ_NYQUIST_RATIO as f64);
        let fc = freq_hz.clamp(MIN_FREQ_HZ as f64, max_fc);
        let safe_q = q.clamp(MIN_Q as f64, MAX_DYNAMIC_Q_LIMIT as f64);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let g_base = (PI * fc / sample_rate_hz).tan();
        match shape {
            BandFilterShape::Peak => {
                let k = 1.0 / (safe_q * a);
                let a1 = 1.0 / (1.0 + g_base * (g_base + k));
                let a2 = g_base * a1;
                let a3 = g_base * a2;
                Self {
                    a1,
                    a2,
                    a3,
                    k,
                    m0: 1.0,
                    m1: k * (a * a - 1.0),
                    m2: 0.0,
                }
            }
            BandFilterShape::LowShelf => {
                let g = g_base / a.sqrt();
                let k = 1.0 / safe_q;
                let a1 = 1.0 / (1.0 + g * (g + k));
                let a2 = g * a1;
                let a3 = g * a2;
                Self {
                    a1,
                    a2,
                    a3,
                    k,
                    m0: 1.0,
                    m1: k * (a - 1.0),
                    m2: a * a - 1.0,
                }
            }
            BandFilterShape::HighShelf => {
                let g = g_base * a.sqrt();
                let k = 1.0 / safe_q;
                let a1 = 1.0 / (1.0 + g * (g + k));
                let a2 = g * a1;
                let a3 = g * a2;
                Self {
                    a1,
                    a2,
                    a3,
                    k,
                    m0: a * a,
                    m1: k * (1.0 - a) * a,
                    m2: 1.0 - a * a,
                }
            }
        }
    }

    fn compute_detector(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let max_fc = sample_rate_hz * (MAX_FREQ_NYQUIST_RATIO as f64);
        let fc = freq_hz.clamp(MIN_FREQ_HZ as f64, max_fc);
        let safe_q = q.clamp(MIN_Q as f64, MAX_Q as f64);
        let g = (PI * fc / sample_rate_hz).tan();
        let k = 1.0 / safe_q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Self {
            a1,
            a2,
            a3,
            k,
            m0: 1.0,
            m1: 0.0,
            m2: 0.0,
        }
    }

    fn process_eq(self, state: &mut SvfState, input: f64, sanitized_state_count: &mut u64) -> f64 {
        let v3 = input - state.ic2eq;
        let v1 = self.a1 * state.ic1eq + self.a2 * v3;
        let v2 = state.ic2eq + self.a2 * state.ic1eq + self.a3 * v3;
        state.ic1eq = 2.0 * v1 - state.ic1eq;
        state.ic2eq = 2.0 * v2 - state.ic2eq;
        state.sanitize(sanitized_state_count);
        let out = self.m0 * input + self.m1 * v1 + self.m2 * v2;
        sanitize_f64(out, sanitized_state_count)
    }

    fn process_detector(
        self,
        shape: BandFilterShape,
        state: &mut SvfState,
        input: f64,
        sanitized_state_count: &mut u64,
    ) -> f64 {
        let v3 = input - state.ic2eq;
        let v1 = self.a1 * state.ic1eq + self.a2 * v3;
        let v2 = state.ic2eq + self.a2 * state.ic1eq + self.a3 * v3;
        state.ic1eq = 2.0 * v1 - state.ic1eq;
        state.ic2eq = 2.0 * v2 - state.ic2eq;
        state.sanitize(sanitized_state_count);
        let raw = match shape {
            BandFilterShape::LowShelf => v2,
            BandFilterShape::Peak => self.k * v1,
            BandFilterShape::HighShelf => input - self.k * v1 - v2,
        };
        sanitize_f64(raw, sanitized_state_count)
    }
}

#[derive(Debug, Clone, Copy)]
struct BandProcessor {
    params: DynamicEqBandParams,
    det_coeffs: SvfCoeffs,
    det_state_l: SvfState,
    det_state_r: SvfState,
    eq_state_l: SvfState,
    eq_state_r: SvfState,
    attack_coeff: f64,
    release_coeff: f64,
    envelope_state: f64,
    wet_mix: f64,
    telemetry: BandTelemetry,
}

impl BandProcessor {
    fn new(params: DynamicEqBandParams, sample_rate_hz: f64) -> Self {
        let initial_wet = if params.enabled && !params.bypassed {
            1.0
        } else {
            0.0
        };
        let mut band = Self {
            params,
            det_coeffs: SvfCoeffs::identity(),
            det_state_l: SvfState::default(),
            det_state_r: SvfState::default(),
            eq_state_l: SvfState::default(),
            eq_state_r: SvfState::default(),
            attack_coeff: 0.0,
            release_coeff: 0.0,
            envelope_state: 0.0,
            wet_mix: initial_wet,
            telemetry: BandTelemetry {
                detector_db: -120.0,
                dynamic_gain_db: 0.0,
                applied_gain_db: params.static_gain_db,
                effective_q: params.q,
                is_active: params.enabled && !params.bypassed,
            },
        };
        band.update_coefficients(sample_rate_hz);
        band
    }

    fn set_params(&mut self, params: DynamicEqBandParams, sample_rate_hz: f64) {
        self.params = params;
        self.update_coefficients(sample_rate_hz);
    }

    fn update_coefficients(&mut self, sample_rate_hz: f64) {
        self.det_coeffs = SvfCoeffs::compute_detector(
            sample_rate_hz,
            self.params.freq_hz as f64,
            self.params.sidechain_q as f64,
        );
        self.attack_coeff = time_ms_to_coeff(self.params.attack_ms as f64, sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(self.params.release_ms as f64, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.det_state_l.reset();
        self.det_state_r.reset();
        self.eq_state_l.reset();
        self.eq_state_r.reset();
        self.envelope_state = 0.0;
        self.wet_mix = if self.params.enabled && !self.params.bypassed {
            1.0
        } else {
            0.0
        };
        self.telemetry = BandTelemetry {
            detector_db: -120.0,
            dynamic_gain_db: 0.0,
            applied_gain_db: self.params.static_gain_db,
            effective_q: self.params.q,
            is_active: self.params.enabled && !self.params.bypassed,
        };
    }

    fn process_frame(
        &mut self,
        left: f64,
        right: f64,
        sample_rate_hz: f64,
        fade_step: f64,
        stereo_linked: bool,
        sanitized_state_count: &mut u64,
    ) -> (f64, f64) {
        let target_wet = if self.params.enabled && !self.params.bypassed {
            1.0
        } else {
            0.0
        };
        self.wet_mix = step_linear(self.wet_mix, target_wet, fade_step);

        let det_l = self.det_coeffs.process_detector(
            self.params.shape,
            &mut self.det_state_l,
            left,
            sanitized_state_count,
        );
        let detector_input = if stereo_linked {
            let det_r = self.det_coeffs.process_detector(
                self.params.shape,
                &mut self.det_state_r,
                right,
                sanitized_state_count,
            );
            match self.params.detector_mode {
                DetectorMode::Peak => det_l.abs().max(det_r.abs()),
                DetectorMode::Rms => 0.5 * (det_l * det_l + det_r * det_r),
            }
        } else {
            match self.params.detector_mode {
                DetectorMode::Peak => det_l.abs(),
                DetectorMode::Rms => det_l * det_l,
            }
        };

        let coeff = if detector_input > self.envelope_state {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope_state = coeff * self.envelope_state + (1.0 - coeff) * detector_input;
        self.envelope_state = sanitize_f64(self.envelope_state, sanitized_state_count);

        let level_linear = match self.params.detector_mode {
            DetectorMode::Peak => self.envelope_state.max(0.0),
            DetectorMode::Rms => self.envelope_state.max(0.0).sqrt(),
        };
        let detector_db = 20.0 * level_linear.max(LEVEL_FLOOR_LINEAR).log10();

        let dyn_range = self.params.dynamic_range_db as f64;
        let dyn_mag_db = compute_dynamic_magnitude_db(
            detector_db,
            self.params.threshold_db as f64,
            self.params.ratio as f64,
            self.params.knee_db as f64,
            dyn_range,
        );
        let dynamic_gain_db = match self.params.direction {
            DynamicDirection::Attenuate => -dyn_mag_db,
            DynamicDirection::Boost => dyn_mag_db,
        };
        let applied_gain_db = (self.params.static_gain_db as f64 + dynamic_gain_db).clamp(
            MIN_GAIN_DB as f64 - MAX_DYNAMIC_RANGE_DB as f64,
            MAX_GAIN_DB as f64 + MAX_DYNAMIC_RANGE_DB as f64,
        );

        let activity = if dyn_range > 0.0 {
            (dyn_mag_db / dyn_range).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let effective_q = ((self.params.q as f64)
            * (1.0 + (self.params.q_dynamic_compress as f64) * activity))
            .clamp(MIN_Q as f64, MAX_DYNAMIC_Q_LIMIT as f64);

        self.telemetry = BandTelemetry {
            detector_db: detector_db as f32,
            dynamic_gain_db: dynamic_gain_db as f32,
            applied_gain_db: applied_gain_db as f32,
            effective_q: effective_q as f32,
            is_active: self.wet_mix > 0.0 && (applied_gain_db.abs() >= EQ_DEADBAND_DB),
        };

        if self.wet_mix <= 0.0 {
            self.eq_state_l.sanitize(sanitized_state_count);
            if stereo_linked {
                self.eq_state_r.sanitize(sanitized_state_count);
            }
            return (left, right);
        }

        let eq_coeffs = SvfCoeffs::compute_eq(
            self.params.shape,
            sample_rate_hz,
            self.params.freq_hz as f64,
            effective_q,
            applied_gain_db,
        );
        let wet_l = eq_coeffs.process_eq(&mut self.eq_state_l, left, sanitized_state_count);
        let out_l = left + (wet_l - left) * self.wet_mix;

        let out_r = if stereo_linked {
            let wet_r = eq_coeffs.process_eq(&mut self.eq_state_r, right, sanitized_state_count);
            right + (wet_r - right) * self.wet_mix
        } else {
            out_l
        };
        (out_l, out_r)
    }
}

pub struct DynamicEqBandDsp {
    config: DynamicEqConfig,
    bands: [BandProcessor; DYNAMIC_EQ_BAND_COUNT],
    global_wet_mix: f64,
    bypass_fade_step: f64,
    sanitized_input_count: u64,
    sanitized_state_count: u64,
}

impl DynamicEqBandDsp {
    pub fn new(config: DynamicEqConfig) -> Result<Self, DynamicEqError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let bands = [
            BandProcessor::new(config.bands[0], sr),
            BandProcessor::new(config.bands[1], sr),
            BandProcessor::new(config.bands[2], sr),
            BandProcessor::new(config.bands[3], sr),
        ];
        let global_wet_mix = if config.global_bypass { 0.0 } else { 1.0 };
        let bypass_fade_step = compute_bypass_step(config.bypass_fade_ms as f64, sr);
        Ok(Self {
            config,
            bands,
            global_wet_mix,
            bypass_fade_step,
            sanitized_input_count: 0,
            sanitized_state_count: 0,
        })
    }

    pub fn set_config(&mut self, config: DynamicEqConfig) -> Result<(), DynamicEqError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let sample_rate_changed =
            (self.config.sample_rate_hz - config.sample_rate_hz).abs() > f32::EPSILON;
        self.config = config;
        self.bypass_fade_step = compute_bypass_step(config.bypass_fade_ms as f64, sr);
        for (idx, band) in self.bands.iter_mut().enumerate() {
            band.set_params(config.bands[idx], sr);
            if sample_rate_changed {
                band.reset();
            }
        }
        Ok(())
    }

    pub fn set_band_params(
        &mut self,
        band_index: usize,
        params: DynamicEqBandParams,
    ) -> Result<(), DynamicEqError> {
        if band_index >= DYNAMIC_EQ_BAND_COUNT {
            return Err(DynamicEqError::InvalidBandIndex);
        }
        params.validate(self.config.sample_rate_hz)?;
        self.config.bands[band_index] = params;
        self.bands[band_index].set_params(params, self.config.sample_rate_hz as f64);
        Ok(())
    }

    pub fn set_global_bypass(&mut self, bypassed: bool) {
        self.config.global_bypass = bypassed;
    }

    pub fn set_bypass_fade_ms(&mut self, fade_ms: f32) -> Result<(), DynamicEqError> {
        validate_bypass_fade_ms(fade_ms)?;
        self.config.bypass_fade_ms = fade_ms;
        self.bypass_fade_step =
            compute_bypass_step(fade_ms as f64, self.config.sample_rate_hz as f64);
        Ok(())
    }

    pub fn config(&self) -> DynamicEqConfig {
        self.config
    }

    pub fn reset(&mut self) {
        for band in &mut self.bands {
            band.reset();
        }
        self.global_wet_mix = if self.config.global_bypass { 0.0 } else { 1.0 };
        self.sanitized_input_count = 0;
        self.sanitized_state_count = 0;
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_f32(input, &mut self.sanitized_input_count) as f64;
        let sr = self.config.sample_rate_hz as f64;
        let mut wet = dry;
        for band in &mut self.bands {
            let (out_l, _) = band.process_frame(
                wet,
                wet,
                sr,
                self.bypass_fade_step,
                false,
                &mut self.sanitized_state_count,
            );
            wet = out_l;
        }
        let target = if self.config.global_bypass { 0.0 } else { 1.0 };
        self.global_wet_mix = step_linear(self.global_wet_mix, target, self.bypass_fade_step);
        let blended = dry + (wet - dry) * self.global_wet_mix;
        sanitize_f32(blended as f32, &mut self.sanitized_state_count)
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_f32(left, &mut self.sanitized_input_count) as f64;
        let dry_r = sanitize_f32(right, &mut self.sanitized_input_count) as f64;
        let sr = self.config.sample_rate_hz as f64;
        let mut wet_l = dry_l;
        let mut wet_r = dry_r;
        for band in &mut self.bands {
            let (out_l, out_r) = band.process_frame(
                wet_l,
                wet_r,
                sr,
                self.bypass_fade_step,
                true,
                &mut self.sanitized_state_count,
            );
            wet_l = out_l;
            wet_r = out_r;
        }
        let target = if self.config.global_bypass { 0.0 } else { 1.0 };
        self.global_wet_mix = step_linear(self.global_wet_mix, target, self.bypass_fade_step);
        let out_l = dry_l + (wet_l - dry_l) * self.global_wet_mix;
        let out_r = dry_r + (wet_r - dry_r) * self.global_wet_mix;
        (
            sanitize_f32(out_l as f32, &mut self.sanitized_state_count),
            sanitize_f32(out_r as f32, &mut self.sanitized_state_count),
        )
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DynamicEqError> {
        if left.len() != right.len() {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> DynamicEqTelemetry {
        DynamicEqTelemetry {
            bands: [
                self.bands[0].telemetry,
                self.bands[1].telemetry,
                self.bands[2].telemetry,
                self.bands[3].telemetry,
            ],
            bypass_mix: self.global_wet_mix as f32,
            sanitized_input_count: self.sanitized_input_count,
            sanitized_state_count: self.sanitized_state_count,
        }
    }

    pub fn band_telemetry(&self, band_index: usize) -> Result<BandTelemetry, DynamicEqError> {
        if band_index >= DYNAMIC_EQ_BAND_COUNT {
            return Err(DynamicEqError::InvalidBandIndex);
        }
        Ok(self.bands[band_index].telemetry)
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), DynamicEqError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(DynamicEqError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_bypass_fade_ms(fade_ms: f32) -> Result<(), DynamicEqError> {
    if !fade_ms.is_finite() || fade_ms < MIN_BYPASS_FADE_MS || fade_ms > MAX_BYPASS_FADE_MS {
        return Err(DynamicEqError::InvalidBypassFadeMs);
    }
    Ok(())
}

fn sanitize_f32(value: f32, counter: &mut u64) -> f32 {
    if !value.is_finite() {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    if value.abs() < DENORMAL_GUARD_F32 && value != 0.0 {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    value
}

fn sanitize_f64(value: f64, counter: &mut u64) -> f64 {
    if !value.is_finite() {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    if value.abs() < DENORMAL_GUARD_F64 && value != 0.0 {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    value
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (time_ms * 0.001 * sample_rate_hz).max(1.0);
    (-1.0 / samples).exp()
}

fn compute_bypass_step(fade_ms: f64, sample_rate_hz: f64) -> f64 {
    if fade_ms <= MIN_BYPASS_STEP_MS {
        return 1.0;
    }
    let samples = (fade_ms * 0.001 * sample_rate_hz).max(1.0);
    1.0 / samples
}

fn step_linear(current: f64, target: f64, step: f64) -> f64 {
    if current < target {
        (current + step).min(target)
    } else if current > target {
        (current - step).max(target)
    } else {
        target
    }
}

fn compute_dynamic_magnitude_db(
    detector_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    dynamic_range_db: f64,
) -> f64 {
    if dynamic_range_db <= 0.0 || ratio <= 1.0 {
        return 0.0;
    }
    let diff = detector_db - threshold_db;
    let over_db = if knee_db <= 0.0 {
        diff.max(0.0)
    } else if 2.0 * diff <= -knee_db {
        0.0
    } else if 2.0 * diff >= knee_db {
        diff
    } else {
        let t = diff + 0.5 * knee_db;
        (t * t) / (2.0 * knee_db)
    };
    let slope = 1.0 - 1.0 / ratio;
    (over_db * slope).clamp(0.0, dynamic_range_db)
}
