#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CENTER_FREQ_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.49;
const MIN_Q: f64 = 0.1;
const MAX_Q: f64 = 24.0;
const MIN_THRESHOLD_DB: f64 = -80.0;
const MAX_THRESHOLD_DB: f64 = 12.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MAX_KNEE_DB: f64 = 24.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_ATTACK_MS: f64 = 0.1;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 5_000.0;
const MAX_SMOOTHING_MS: f64 = 200.0;
const DENORMAL_FLOOR: f64 = 1.0e-25;
const MIN_LINEAR_LEVEL: f64 = 1.0e-9;
const FLOOR_DB: f64 = -180.0;
const ACTIVE_GAIN_EPS_DB: f64 = 1.0e-3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicEqError {
    InvalidSampleRate,
    InvalidCenterFreq,
    InvalidQ,
    InvalidSidechainQ,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidMaxGainDb,
    InvalidStaticGainDb,
    InvalidMakeupGainDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidSmoothingMs,
    BufferLengthMismatch,
}

impl DynamicEqError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于 8000 至 384000 Hz 之间",
            Self::InvalidCenterFreq => "中心频率必须为有限数值且位于 10 Hz 至奈奎斯特频率以下",
            Self::InvalidQ => "均衡器品质因数必须为有限数值且位于 0.1 至 24.0 之间",
            Self::InvalidSidechainQ => "侧链带通品质因数必须为有限数值且位于 0.1 至 24.0 之间",
            Self::InvalidThresholdDb => "检波阈值必须为有限数值且位于 -80.0 至 12.0 dB 之间",
            Self::InvalidRatio => "动态比率必须为有限数值且位于 1.0 至 20.0 之间",
            Self::InvalidKneeDb => "软拐点宽度必须为有限数值且位于 0.0 至 24.0 dB 之间",
            Self::InvalidMaxGainDb => "最大动态增益范围必须为有限数值且位于 0.0 至 24.0 dB 之间",
            Self::InvalidStaticGainDb => "静态增益必须为有限数值且位于 -24.0 至 24.0 dB 之间",
            Self::InvalidMakeupGainDb => "补偿增益必须为有限数值且位于 -24.0 至 24.0 dB 之间",
            Self::InvalidAttackMs => "起音时间必须为有限数值且位于 0.1 至 500.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间必须为有限数值且位于 1.0 至 5000.0 ms 之间",
            Self::InvalidSmoothingMs => {
                "双二阶系数平滑时间必须为有限数值且位于 0.0 至 200.0 ms 之间"
            }
            Self::BufferLengthMismatch => "输入、侧链与输出缓冲长度不一致",
        }
    }
}

impl fmt::Display for DynamicEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicEqMode {
    Compress,
    Expand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterBandKind {
    Peak,
    LowShelf,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorKind {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainSource {
    Internal,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqBandConfig {
    pub sample_rate_hz: f64,
    pub center_freq_hz: f64,
    pub q: f64,
    pub sidechain_q: f64,
    pub static_gain_db: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub max_dynamic_gain_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub coeff_smoothing_ms: f64,
    pub makeup_gain_db: f64,
    pub band_kind: FilterBandKind,
    pub mode: DynamicEqMode,
    pub detector_kind: DetectorKind,
    pub sidechain_source: SidechainSource,
    pub sidechain_listen: bool,
    pub bypass: bool,
}

impl DynamicEqBandConfig {
    pub fn default_at_sample_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            center_freq_hz: 1_000.0,
            q: 1.0,
            sidechain_q: 1.4,
            static_gain_db: 0.0,
            threshold_db: -18.0,
            ratio: 4.0,
            knee_db: 6.0,
            max_dynamic_gain_db: 12.0,
            attack_ms: 5.0,
            release_ms: 80.0,
            coeff_smoothing_ms: 5.0,
            makeup_gain_db: 0.0,
            band_kind: FilterBandKind::Peak,
            mode: DynamicEqMode::Compress,
            detector_kind: DetectorKind::Peak,
            sidechain_source: SidechainSource::Internal,
            sidechain_listen: false,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), DynamicEqError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DynamicEqError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        if !self.center_freq_hz.is_finite()
            || self.center_freq_hz < MIN_CENTER_FREQ_HZ
            || self.center_freq_hz > max_freq
        {
            return Err(DynamicEqError::InvalidCenterFreq);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(DynamicEqError::InvalidQ);
        }
        if !self.sidechain_q.is_finite() || self.sidechain_q < MIN_Q || self.sidechain_q > MAX_Q {
            return Err(DynamicEqError::InvalidSidechainQ);
        }
        if !self.static_gain_db.is_finite()
            || self.static_gain_db < -MAX_GAIN_DB
            || self.static_gain_db > MAX_GAIN_DB
        {
            return Err(DynamicEqError::InvalidStaticGainDb);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DynamicEqError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DynamicEqError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < 0.0 || self.knee_db > MAX_KNEE_DB {
            return Err(DynamicEqError::InvalidKneeDb);
        }
        if !self.max_dynamic_gain_db.is_finite()
            || self.max_dynamic_gain_db < 0.0
            || self.max_dynamic_gain_db > MAX_GAIN_DB
        {
            return Err(DynamicEqError::InvalidMaxGainDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DynamicEqError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DynamicEqError::InvalidReleaseMs);
        }
        if !self.coeff_smoothing_ms.is_finite()
            || self.coeff_smoothing_ms < 0.0
            || self.coeff_smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(DynamicEqError::InvalidSmoothingMs);
        }
        if !self.makeup_gain_db.is_finite()
            || self.makeup_gain_db < -MAX_GAIN_DB
            || self.makeup_gain_db > MAX_GAIN_DB
        {
            return Err(DynamicEqError::InvalidMakeupGainDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn is_finite(self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }

    pub fn bandpass_peak(freq_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU * clamp_f64(freq_hz / sample_rate_hz, 1.0e-5, MAX_NYQUIST_RATIO);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q.max(MIN_Q));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let coeffs = Self {
            b0: alpha * inv_a0,
            b1: 0.0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        };
        if coeffs.is_finite() {
            coeffs
        } else {
            Self::identity()
        }
    }

    pub fn peaking_eq(freq_hz: f64, q: f64, gain_db: f64, sample_rate_hz: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::identity();
        }
        let amp = pow10_f64(gain_db * 0.025);
        let omega = TAU * clamp_f64(freq_hz / sample_rate_hz, 1.0e-5, MAX_NYQUIST_RATIO);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q.max(MIN_Q));
        let a0 = 1.0 + alpha / amp;
        let inv_a0 = 1.0 / a0;
        let coeffs = Self {
            b0: (1.0 + alpha * amp) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 - alpha * amp) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha / amp) * inv_a0,
        };
        if coeffs.is_finite() {
            coeffs
        } else {
            Self::identity()
        }
    }

    pub fn low_shelf(freq_hz: f64, q: f64, gain_db: f64, sample_rate_hz: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::identity();
        }
        let amp = pow10_f64(gain_db * 0.025);
        let sqrt_amp = sqrt_f64(amp);
        let omega = TAU * clamp_f64(freq_hz / sample_rate_hz, 1.0e-5, MAX_NYQUIST_RATIO);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q.max(MIN_Q));
        let two_sqrt_a_alpha = 2.0 * sqrt_amp * alpha;
        let a_plus = amp + 1.0;
        let a_minus = amp - 1.0;
        let a0 = a_plus + a_minus * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        let coeffs = Self {
            b0: (amp * (a_plus - a_minus * cos_w + two_sqrt_a_alpha)) * inv_a0,
            b1: (2.0 * amp * (a_minus - a_plus * cos_w)) * inv_a0,
            b2: (amp * (a_plus - a_minus * cos_w - two_sqrt_a_alpha)) * inv_a0,
            a1: (-2.0 * (a_minus + a_plus * cos_w)) * inv_a0,
            a2: (a_plus + a_minus * cos_w - two_sqrt_a_alpha) * inv_a0,
        };
        if coeffs.is_finite() {
            coeffs
        } else {
            Self::identity()
        }
    }

    pub fn high_shelf(freq_hz: f64, q: f64, gain_db: f64, sample_rate_hz: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::identity();
        }
        let amp = pow10_f64(gain_db * 0.025);
        let sqrt_amp = sqrt_f64(amp);
        let omega = TAU * clamp_f64(freq_hz / sample_rate_hz, 1.0e-5, MAX_NYQUIST_RATIO);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q.max(MIN_Q));
        let two_sqrt_a_alpha = 2.0 * sqrt_amp * alpha;
        let a_plus = amp + 1.0;
        let a_minus = amp - 1.0;
        let a0 = a_plus - a_minus * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        let coeffs = Self {
            b0: (amp * (a_plus + a_minus * cos_w + two_sqrt_a_alpha)) * inv_a0,
            b1: (-2.0 * amp * (a_minus + a_plus * cos_w)) * inv_a0,
            b2: (amp * (a_plus + a_minus * cos_w - two_sqrt_a_alpha)) * inv_a0,
            a1: (2.0 * (a_minus - a_plus * cos_w)) * inv_a0,
            a2: (a_plus - a_minus * cos_w - two_sqrt_a_alpha) * inv_a0,
        };
        if coeffs.is_finite() {
            coeffs
        } else {
            Self::identity()
        }
    }

    pub fn for_band(
        kind: FilterBandKind,
        freq_hz: f64,
        q: f64,
        gain_db: f64,
        sample_rate_hz: f64,
    ) -> Self {
        match kind {
            FilterBandKind::Peak => Self::peaking_eq(freq_hz, q, gain_db, sample_rate_hz),
            FilterBandKind::LowShelf => Self::low_shelf(freq_hz, q, gain_db, sample_rate_hz),
            FilterBandKind::HighShelf => Self::high_shelf(freq_hz, q, gain_db, sample_rate_hz),
        }
    }

    pub fn smooth_toward(&mut self, target: Self, alpha: f64) {
        let a = clamp_f64(alpha, 0.0, 1.0);
        self.b0 += (target.b0 - self.b0) * a;
        self.b1 += (target.b1 - self.b1) * a;
        self.b2 += (target.b2 - self.b2) * a;
        self.a1 += (target.a1 - self.a1) * a;
        self.a2 += (target.a2 - self.a2) * a;
        if !self.is_finite() {
            *self = target;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, coeffs: BiquadCoeffs) -> f64 {
        let x = sanitize_sample(input);
        let y = coeffs.b0 * x + self.z1;
        self.z1 = coeffs.b1 * x - coeffs.a1 * y + self.z2;
        self.z2 = coeffs.b2 * x - coeffs.a2 * y;
        if abs_f64(self.z1) < DENORMAL_FLOOR || !self.z1.is_finite() {
            self.z1 = 0.0;
        }
        if abs_f64(self.z2) < DENORMAL_FLOOR || !self.z2.is_finite() {
            self.z2 = 0.0;
        }
        sanitize_sample(y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqTelemetry {
    pub sidechain_level_db: f64,
    pub dynamic_gain_db: f64,
    pub total_gain_db: f64,
    pub current_coeffs: BiquadCoeffs,
    pub target_coeffs: BiquadCoeffs,
    pub is_active: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct DynamicEqBandProcessor {
    config: DynamicEqBandConfig,
    sidechain_coeffs: BiquadCoeffs,
    sidechain_state_l: BiquadState,
    sidechain_state_r: BiquadState,
    main_state_l: BiquadState,
    main_state_r: BiquadState,
    current_coeffs: BiquadCoeffs,
    target_coeffs: BiquadCoeffs,
    attack_coeff: f64,
    release_coeff: f64,
    smoothing_alpha: f64,
    makeup_linear: f64,
    envelope: f64,
    sidechain_level_db: f64,
    dynamic_gain_db: f64,
}

impl DynamicEqBandProcessor {
    pub fn new(config: DynamicEqBandConfig) -> Result<Self, DynamicEqError> {
        config.validate()?;
        let sidechain_coeffs = BiquadCoeffs::bandpass_peak(
            config.center_freq_hz,
            config.sidechain_q,
            config.sample_rate_hz,
        );
        let initial_coeffs = BiquadCoeffs::for_band(
            config.band_kind,
            config.center_freq_hz,
            config.q,
            config.static_gain_db,
            config.sample_rate_hz,
        );
        Ok(Self {
            config,
            sidechain_coeffs,
            sidechain_state_l: BiquadState::new(),
            sidechain_state_r: BiquadState::new(),
            main_state_l: BiquadState::new(),
            main_state_r: BiquadState::new(),
            current_coeffs: initial_coeffs,
            target_coeffs: initial_coeffs,
            attack_coeff: one_pole_coeff(config.attack_ms, config.sample_rate_hz),
            release_coeff: one_pole_coeff(config.release_ms, config.sample_rate_hz),
            smoothing_alpha: smoothing_alpha_from_ms(
                config.coeff_smoothing_ms,
                config.sample_rate_hz,
            ),
            makeup_linear: db_to_linear(config.makeup_gain_db),
            envelope: 0.0,
            sidechain_level_db: FLOOR_DB,
            dynamic_gain_db: 0.0,
        })
    }

    pub fn config(&self) -> &DynamicEqBandConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: DynamicEqBandConfig) -> Result<(), DynamicEqError> {
        config.validate()?;
        let sample_rate_changed =
            abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        self.config = config;
        self.sidechain_coeffs = BiquadCoeffs::bandpass_peak(
            config.center_freq_hz,
            config.sidechain_q,
            config.sample_rate_hz,
        );
        self.attack_coeff = one_pole_coeff(config.attack_ms, config.sample_rate_hz);
        self.release_coeff = one_pole_coeff(config.release_ms, config.sample_rate_hz);
        self.smoothing_alpha =
            smoothing_alpha_from_ms(config.coeff_smoothing_ms, config.sample_rate_hz);
        self.makeup_linear = db_to_linear(config.makeup_gain_db);
        self.target_coeffs = BiquadCoeffs::for_band(
            config.band_kind,
            config.center_freq_hz,
            config.q,
            self.total_gain_db(),
            config.sample_rate_hz,
        );
        if sample_rate_changed {
            self.current_coeffs = self.target_coeffs;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sidechain_state_l.reset();
        self.sidechain_state_r.reset();
        self.main_state_l.reset();
        self.main_state_r.reset();
        self.envelope = 0.0;
        self.sidechain_level_db = FLOOR_DB;
        self.dynamic_gain_db = 0.0;
        let base_coeffs = BiquadCoeffs::for_band(
            self.config.band_kind,
            self.config.center_freq_hz,
            self.config.q,
            self.config.static_gain_db,
            self.config.sample_rate_hz,
        );
        self.current_coeffs = base_coeffs;
        self.target_coeffs = base_coeffs;
    }

    pub fn process_sample(&mut self, input: f64, external_sidechain: Option<f64>) -> f64 {
        let dry = sanitize_sample(input);
        let sc_raw = match self.config.sidechain_source {
            SidechainSource::Internal => dry,
            SidechainSource::External => external_sidechain.map(sanitize_sample).unwrap_or(0.0),
        };
        let sc_filtered = self
            .sidechain_state_l
            .process(sc_raw, self.sidechain_coeffs);
        self.update_dynamics(sc_filtered);

        if self.config.bypass {
            return dry;
        }
        if self.config.sidechain_listen {
            return sc_filtered;
        }

        let filtered = self.main_state_l.process(dry, self.current_coeffs);
        sanitize_sample(filtered * self.makeup_linear)
    }

    pub fn process_sample_f32(&mut self, input: f32, external_sidechain: Option<f32>) -> f32 {
        let ext = external_sidechain.map(f64::from);
        let out = self.process_sample(f64::from(input), ext);
        out as f32
    }

    pub fn process_stereo_frame(
        &mut self,
        left: f64,
        right: f64,
        ext_left: Option<f64>,
        ext_right: Option<f64>,
    ) -> (f64, f64) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let (sc_raw_l, sc_raw_r) = match self.config.sidechain_source {
            SidechainSource::Internal => (dry_l, dry_r),
            SidechainSource::External => (
                ext_left.map(sanitize_sample).unwrap_or(0.0),
                ext_right.map(sanitize_sample).unwrap_or(0.0),
            ),
        };
        let sc_l = self
            .sidechain_state_l
            .process(sc_raw_l, self.sidechain_coeffs);
        let sc_r = self
            .sidechain_state_r
            .process(sc_raw_r, self.sidechain_coeffs);
        let linked = match self.config.detector_kind {
            DetectorKind::Peak => max_f64(abs_f64(sc_l), abs_f64(sc_r)),
            DetectorKind::Rms => sqrt_f64(0.5 * (sc_l * sc_l + sc_r * sc_r)),
        };
        self.update_dynamics_from_energy(linked);

        if self.config.bypass {
            return (dry_l, dry_r);
        }
        if self.config.sidechain_listen {
            return (sc_l, sc_r);
        }

        let out_l = self.main_state_l.process(dry_l, self.current_coeffs) * self.makeup_linear;
        let out_r = self.main_state_r.process(dry_r, self.current_coeffs) * self.makeup_linear;
        (sanitize_sample(out_l), sanitize_sample(out_r))
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        external_sidechain: Option<&[f64]>,
        output: &mut [f64],
    ) -> Result<(), DynamicEqError> {
        if input.len() != output.len() {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        if let Some(sc) = external_sidechain
            && sc.len() != input.len()
        {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        for i in 0..input.len() {
            let ext = external_sidechain.map(|sc| sc[i]);
            output[i] = self.process_sample(input[i], ext);
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        input: &[f32],
        external_sidechain: Option<&[f32]>,
        output: &mut [f32],
    ) -> Result<(), DynamicEqError> {
        if input.len() != output.len() {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        if let Some(sc) = external_sidechain
            && sc.len() != input.len()
        {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        for i in 0..input.len() {
            let ext = external_sidechain.map(|sc| sc[i]);
            output[i] = self.process_sample_f32(input[i], ext);
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        ext_left: Option<&[f64]>,
        ext_right: Option<&[f64]>,
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), DynamicEqError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        if let Some(sc) = ext_left
            && sc.len() != len
        {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        if let Some(sc) = ext_right
            && sc.len() != len
        {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        for i in 0..len {
            let el = ext_left.map(|sc| sc[i]);
            let er = ext_right.map(|sc| sc[i]);
            let (yl, yr) = self.process_stereo_frame(left_in[i], right_in[i], el, er);
            left_out[i] = yl;
            right_out[i] = yr;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> DynamicEqTelemetry {
        DynamicEqTelemetry {
            sidechain_level_db: self.sidechain_level_db,
            dynamic_gain_db: self.dynamic_gain_db,
            total_gain_db: self.total_gain_db(),
            current_coeffs: self.current_coeffs,
            target_coeffs: self.target_coeffs,
            is_active: !self.config.bypass && abs_f64(self.dynamic_gain_db) >= ACTIVE_GAIN_EPS_DB,
        }
    }

    fn total_gain_db(&self) -> f64 {
        clamp_f64(
            self.config.static_gain_db + self.dynamic_gain_db,
            -MAX_GAIN_DB,
            MAX_GAIN_DB,
        )
    }

    fn update_dynamics(&mut self, sc_sample: f64) {
        let energy = abs_f64(sc_sample);
        self.update_dynamics_from_energy(energy);
    }

    fn update_dynamics_from_energy(&mut self, magnitude: f64) {
        let target_env = match self.config.detector_kind {
            DetectorKind::Peak => magnitude,
            DetectorKind::Rms => magnitude * magnitude,
        };
        let coeff = if target_env > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = coeff * self.envelope + (1.0 - coeff) * target_env;
        if self.envelope < DENORMAL_FLOOR || !self.envelope.is_finite() {
            self.envelope = 0.0;
        }

        let level_linear = match self.config.detector_kind {
            DetectorKind::Peak => self.envelope,
            DetectorKind::Rms => sqrt_f64(self.envelope),
        };
        self.sidechain_level_db = linear_to_db(level_linear);
        self.dynamic_gain_db = compute_dynamic_gain_db(
            self.sidechain_level_db,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
            self.config.max_dynamic_gain_db,
            self.config.mode,
        );

        let total_gain = self.total_gain_db();
        self.target_coeffs = BiquadCoeffs::for_band(
            self.config.band_kind,
            self.config.center_freq_hz,
            self.config.q,
            total_gain,
            self.config.sample_rate_hz,
        );
        self.current_coeffs
            .smooth_toward(self.target_coeffs, self.smoothing_alpha);
    }
}

pub fn compute_dynamic_gain_db(
    level_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    max_dynamic_gain_db: f64,
    mode: DynamicEqMode,
) -> f64 {
    if !level_db.is_finite()
        || !threshold_db.is_finite()
        || !ratio.is_finite()
        || !knee_db.is_finite()
        || !max_dynamic_gain_db.is_finite()
        || ratio <= 1.0
        || max_dynamic_gain_db <= 0.0
    {
        return 0.0;
    }

    let slope = 1.0 - 1.0 / ratio;
    let over = level_db - threshold_db;
    let raw_amount = if knee_db <= 0.0 {
        if over > 0.0 { over * slope } else { 0.0 }
    } else {
        let half_knee = 0.5 * knee_db;
        if over <= -half_knee {
            0.0
        } else if over >= half_knee {
            over * slope
        } else {
            let diff = over + half_knee;
            (diff * diff) * slope / (2.0 * knee_db)
        }
    };

    let clamped = clamp_f64(raw_amount, 0.0, max_dynamic_gain_db);
    match mode {
        DynamicEqMode::Compress => -clamped,
        DynamicEqMode::Expand => clamped,
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= FLOOR_DB {
        return 0.0;
    }
    pow10_f64(db * 0.05)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LINEAR_LEVEL {
        return FLOOR_DB;
    }
    20.0 * log10_f64(linear)
}

fn one_pole_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (time_ms * 0.001) * sample_rate_hz;
    if samples <= 0.0 || !samples.is_finite() {
        return 0.0;
    }
    clamp_f64(exp_f64(-1.0 / samples), 0.0, 1.0)
}

fn smoothing_alpha_from_ms(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 0.0 || !time_ms.is_finite() {
        return 1.0;
    }
    let samples = (time_ms * 0.001) * sample_rate_hz;
    if samples <= 0.0 || !samples.is_finite() {
        return 1.0;
    }
    clamp_f64(1.0 - exp_f64(-1.0 / samples), 0.0, 1.0)
}

fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if abs_f64(x) < DENORMAL_FLOOR {
        return 0.0;
    }
    x
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn clamp_f64(x: f64, min_val: f64, max_val: f64) -> f64 {
    if x < min_val {
        min_val
    } else if x > max_val {
        max_val
    } else {
        x
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000 >> 1));
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let turns = x / TAU;
    let k = floor_f64(turns + 0.5);
    let mut r = x - k * TAU;
    let mut flip = false;
    if r > PI * 0.5 {
        r = PI - r;
        flip = true;
    } else if r < -PI * 0.5 {
        r = -PI - r;
        flip = true;
    }
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0
                        + r2 * (1.0 / 362_880.0
                            + r2 * (-1.0 / 39_916_800.0
                                + r2 * (1.0 / 6_227_020_800.0 - r2 / 1_307_674_368_000.0)))))));
    let c_mag = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0
                        + r2 * (-1.0 / 3_628_800.0
                            + r2 * (1.0 / 479_001_600.0
                                + r2 * (-1.0 / 87_178_291_200.0 + r2 / 20_922_789_888_000.0)))))));
    let c = if flip { -c_mag } else { c_mag };
    (s, c)
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if x < f { f - 1.0 } else { f }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x < -708.0 {
        return 0.0;
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    let k_f = floor_f64(x / LN_2 + 0.5);
    let k = k_f as i64;
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    scale_pow2(sum, k)
}

fn scale_pow2(mut val: f64, mut exp: i64) -> f64 {
    if exp > 1023 {
        return f64::INFINITY;
    }
    if exp < -1022 {
        return 0.0;
    }
    while exp > 0 {
        let step = if exp > 62 { 62 } else { exp };
        val *= f64::from_bits(((step + 1023) as u64) << 52);
        exp -= step;
    }
    while exp < 0 {
        let step = if exp < -62 { -62 } else { exp };
        val *= f64::from_bits(((step + 1023) as u64) << 52);
        exp -= step;
    }
    val
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7ff) as i64) - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp;
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut p = u;
    let mut sum = u;
    let mut k = 3;
    while k <= 21 {
        p *= u2;
        sum += p / (k as f64);
        k += 2;
    }
    2.0 * sum + (e as f64) * LN_2
}

#[cfg(test)]
mod tests;
