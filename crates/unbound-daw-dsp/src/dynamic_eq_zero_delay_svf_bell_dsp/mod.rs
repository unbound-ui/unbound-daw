#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = 3.141_592_653_589_793_238_46;
const HALF_PI: f64 = 1.570_796_326_794_896_619_23;
const QUARTER_PI: f64 = 0.785_398_163_397_448_309_62;
const LN_2: f64 = 0.693_147_180_559_945_309_42;
const INV_LN_2: f64 = 1.442_695_040_888_963_407_36;
const LN_10: f64 = 2.302_585_092_994_045_684_02;
const INV_LN_10: f64 = 0.434_294_481_903_251_827_65;
const SQRT_2: f64 = 1.414_213_562_373_095_048_80;
const HALF_SQRT_2: f64 = 0.707_106_781_186_547_524_40;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CENTER_FREQ_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.48;
const MIN_Q_FACTOR: f64 = 0.1;
const MAX_Q_FACTOR: f64 = 24.0;
const MIN_STATIC_GAIN_DB: f64 = -24.0;
const MAX_STATIC_GAIN_DB: f64 = 24.0;
const MIN_THRESHOLD_DB: f64 = -80.0;
const MAX_THRESHOLD_DB: f64 = 12.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_KNEE_WIDTH_DB: f64 = 0.0;
const MAX_KNEE_WIDTH_DB: f64 = 24.0;
const MIN_DYNAMIC_RANGE_DB: f64 = 0.0;
const MAX_DYNAMIC_RANGE_DB: f64 = 24.0;
const MIN_ATTACK_MS: f64 = 0.1;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 5.0;
const MAX_RELEASE_MS: f64 = 4_000.0;
const MIN_SMOOTHING_MS: f64 = 0.1;
const MAX_SMOOTHING_MS: f64 = 200.0;
const DENORMAL_FLOOR_F64: f64 = 1.0e-18;
const DENORMAL_FLOOR_F32: f32 = 1.0e-20;
const LINEAR_FLOOR: f64 = 1.0e-12;
const MIN_DB_FLOOR: f64 = -240.0;
const MAX_TOTAL_GAIN_DB: f64 = 36.0;
const MIN_TOTAL_GAIN_DB: f64 = -36.0;
const ACTIVE_GAIN_THRESHOLD_DB: f64 = 0.05;

pub fn min_sample_rate_hz() -> f64 {
    MIN_SAMPLE_RATE_HZ
}

pub fn max_sample_rate_hz() -> f64 {
    MAX_SAMPLE_RATE_HZ
}

pub fn min_center_freq_hz() -> f64 {
    MIN_CENTER_FREQ_HZ
}

pub fn max_nyquist_ratio() -> f64 {
    MAX_NYQUIST_RATIO
}

pub fn min_q_factor() -> f64 {
    MIN_Q_FACTOR
}

pub fn max_q_factor() -> f64 {
    MAX_Q_FACTOR
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DynamicEqError {
    InvalidSampleRate,
    InvalidCenterFrequency,
    InvalidSidechainFrequency,
    InvalidQFactor,
    InvalidSidechainQFactor,
    InvalidStaticGain,
    InvalidThreshold,
    InvalidRatio,
    InvalidKneeWidth,
    InvalidMaxDynamicRange,
    InvalidAttackTime,
    InvalidReleaseTime,
    InvalidSmoothingTime,
    InvalidStereoLinkAmount,
    BufferLengthMismatch,
}

impl DynamicEqError {
    pub fn diagnostic_message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCenterFrequency => {
                "中心频率必须为有限数值且位于 10 Hz 至奈奎斯特安全上限之间"
            }
            Self::InvalidSidechainFrequency => {
                "侧链频率必须为有限数值且位于 10 Hz 至奈奎斯特安全上限之间"
            }
            Self::InvalidQFactor => "品质因数 Q 必须为有限数值且位于 0.1 至 24.0 之间",
            Self::InvalidSidechainQFactor => "侧链品质因数 Q 必须为有限数值且位于 0.1 至 24.0 之间",
            Self::InvalidStaticGain => "静态增益必须为有限数值且位于 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidThreshold => "触发阈值必须为有限数值且位于 -80.0 dB 至 12.0 dB 之间",
            Self::InvalidRatio => "动态比率必须为有限数值且位于 1.0 至 20.0 之间",
            Self::InvalidKneeWidth => "软拐点宽度必须为有限数值且位于 0.0 dB 至 24.0 dB 之间",
            Self::InvalidMaxDynamicRange => {
                "最大动态调制范围必须为有限数值且位于 0.0 dB 至 24.0 dB 之间"
            }
            Self::InvalidAttackTime => "起音时间必须为有限数值且位于 0.1 ms 至 500.0 ms 之间",
            Self::InvalidReleaseTime => "释放时间必须为有限数值且位于 5.0 ms 至 4000.0 ms 之间",
            Self::InvalidSmoothingTime => {
                "参数平滑时间必须为有限数值且位于 0.1 ms 至 200.0 ms 之间"
            }
            Self::InvalidStereoLinkAmount => "立体声联锁比例必须为有限数值且位于 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "输入与输出立体声缓冲区长度不一致",
        }
    }
}

impl fmt::Display for DynamicEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.diagnostic_message())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DynamicDirection {
    DownwardCut,
    UpwardBoost,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    LinkedMax,
    LinkedAverage,
    DualMono,
    Blended,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct DynamicEqBellConfig {
    pub sample_rate_hz: f64,
    pub center_freq_hz: f64,
    pub q_factor: f64,
    pub static_gain_db: f64,
    pub sidechain_freq_hz: f64,
    pub sidechain_q_factor: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_width_db: f64,
    pub max_dynamic_range_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub smoothing_ms: f64,
    pub detector_mode: DetectorMode,
    pub direction: DynamicDirection,
    pub stereo_link_mode: StereoLinkMode,
    pub stereo_link_amount: f64,
    pub bypassed: bool,
}

impl Default for DynamicEqBellConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            center_freq_hz: 1_000.0,
            q_factor: 1.414_213_562_373_095_1,
            static_gain_db: 0.0,
            sidechain_freq_hz: 1_000.0,
            sidechain_q_factor: 1.414_213_562_373_095_1,
            threshold_db: -18.0,
            ratio: 3.0,
            knee_width_db: 6.0,
            max_dynamic_range_db: 12.0,
            attack_ms: 8.0,
            release_ms: 120.0,
            smoothing_ms: 10.0,
            detector_mode: DetectorMode::Rms,
            direction: DynamicDirection::DownwardCut,
            stereo_link_mode: StereoLinkMode::LinkedMax,
            stereo_link_amount: 1.0,
            bypassed: false,
        }
    }
}

impl DynamicEqBellConfig {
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
            return Err(DynamicEqError::InvalidCenterFrequency);
        }
        if !self.sidechain_freq_hz.is_finite()
            || self.sidechain_freq_hz < MIN_CENTER_FREQ_HZ
            || self.sidechain_freq_hz > max_freq
        {
            return Err(DynamicEqError::InvalidSidechainFrequency);
        }
        if !self.q_factor.is_finite()
            || self.q_factor < MIN_Q_FACTOR
            || self.q_factor > MAX_Q_FACTOR
        {
            return Err(DynamicEqError::InvalidQFactor);
        }
        if !self.sidechain_q_factor.is_finite()
            || self.sidechain_q_factor < MIN_Q_FACTOR
            || self.sidechain_q_factor > MAX_Q_FACTOR
        {
            return Err(DynamicEqError::InvalidSidechainQFactor);
        }
        if !self.static_gain_db.is_finite()
            || self.static_gain_db < MIN_STATIC_GAIN_DB
            || self.static_gain_db > MAX_STATIC_GAIN_DB
        {
            return Err(DynamicEqError::InvalidStaticGain);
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
        if !self.knee_width_db.is_finite()
            || self.knee_width_db < MIN_KNEE_WIDTH_DB
            || self.knee_width_db > MAX_KNEE_WIDTH_DB
        {
            return Err(DynamicEqError::InvalidKneeWidth);
        }
        if !self.max_dynamic_range_db.is_finite()
            || self.max_dynamic_range_db < MIN_DYNAMIC_RANGE_DB
            || self.max_dynamic_range_db > MAX_DYNAMIC_RANGE_DB
        {
            return Err(DynamicEqError::InvalidMaxDynamicRange);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DynamicEqError::InvalidAttackTime);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DynamicEqError::InvalidReleaseTime);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(DynamicEqError::InvalidSmoothingTime);
        }
        if !self.stereo_link_amount.is_finite()
            || self.stereo_link_amount < 0.0
            || self.stereo_link_amount > 1.0
        {
            return Err(DynamicEqError::InvalidStereoLinkAmount);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct DynamicEqDiagnostics {
    pub detector_level_left_db: f64,
    pub detector_level_right_db: f64,
    pub dynamic_gain_left_db: f64,
    pub dynamic_gain_right_db: f64,
    pub total_gain_left_db: f64,
    pub total_gain_right_db: f64,
    pub sanitized_sample_count: u64,
    pub bypassed: bool,
    pub dynamic_active: bool,
}

impl DynamicEqDiagnostics {
    pub fn status_label(&self) -> &'static str {
        if self.bypassed {
            "旁路直通"
        } else if self.dynamic_active {
            "动态调制激活"
        } else {
            "静态均衡待机"
        }
    }
}

#[derive(Copy, Clone, Debug)]
struct ZdfSvfState {
    ic1eq: f64,
    ic2eq: f64,
}

impl ZdfSvfState {
    const fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn process_bell(&mut self, input: f64, g: f64, q: f64, gain_db: f64) -> f64 {
        let clamped_gain = clamp_f64(gain_db, MIN_TOTAL_GAIN_DB, MAX_TOTAL_GAIN_DB);
        let a_amp = pow10_f64(clamped_gain * 0.025);
        let k = 1.0 / (q * a_amp);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let m1 = k * (a_amp * a_amp - 1.0);

        let v3 = input - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;

        self.ic1eq = sanitize_f64(2.0 * v1 - self.ic1eq);
        self.ic2eq = sanitize_f64(2.0 * v2 - self.ic2eq);

        sanitize_f64(input + m1 * v1)
    }

    fn process_bandpass_unit_peak(&mut self, input: f64, g: f64, q: f64) -> f64 {
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let v3 = input - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;

        self.ic1eq = sanitize_f64(2.0 * v1 - self.ic1eq);
        self.ic2eq = sanitize_f64(2.0 * v2 - self.ic2eq);

        sanitize_f64(k * v1)
    }
}

#[derive(Copy, Clone, Debug)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, time_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: time_ms_to_coeff(time_ms, sample_rate_hz),
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn set_time(&mut self, time_ms: f64, sample_rate_hz: f64) {
        self.coeff = time_ms_to_coeff(time_ms, sample_rate_hz);
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        self.current = sanitize_f64(self.current + self.coeff * (self.target - self.current));
        self.current
    }
}

#[derive(Copy, Clone, Debug)]
struct EnvelopeFollower {
    energy: f64,
    smoothed_gain_db: f64,
}

impl EnvelopeFollower {
    const fn new() -> Self {
        Self {
            energy: 0.0,
            smoothed_gain_db: 0.0,
        }
    }

    fn reset(&mut self) {
        self.energy = 0.0;
        self.smoothed_gain_db = 0.0;
    }

    fn update_detector(
        &mut self,
        sample: f64,
        mode: DetectorMode,
        attack_coeff: f64,
        release_coeff: f64,
    ) -> f64 {
        let abs_val = abs_f64(sample);
        match mode {
            DetectorMode::Peak => {
                let coeff = if abs_val > self.energy {
                    attack_coeff
                } else {
                    release_coeff
                };
                self.energy = sanitize_f64(self.energy + coeff * (abs_val - self.energy));
                linear_to_db(self.energy)
            }
            DetectorMode::Rms => {
                let squared = abs_val * abs_val;
                let coeff = if squared > self.energy {
                    attack_coeff
                } else {
                    release_coeff
                };
                self.energy = sanitize_f64(self.energy + coeff * (squared - self.energy));
                linear_to_db(sqrt_f64(self.energy))
            }
        }
    }

    fn update_gain_db(
        &mut self,
        target_gain_db: f64,
        attack_coeff: f64,
        release_coeff: f64,
    ) -> f64 {
        let increasing_action = abs_f64(target_gain_db) > abs_f64(self.smoothed_gain_db);
        let coeff = if increasing_action {
            attack_coeff
        } else {
            release_coeff
        };
        self.smoothed_gain_db =
            sanitize_f64(self.smoothed_gain_db + coeff * (target_gain_db - self.smoothed_gain_db));
        self.smoothed_gain_db
    }
}

#[derive(Copy, Clone, Debug)]
pub struct DynamicEqZeroDelaySvfBell {
    config: DynamicEqBellConfig,
    main_svf_left: ZdfSvfState,
    main_svf_right: ZdfSvfState,
    sidechain_svf_left: ZdfSvfState,
    sidechain_svf_right: ZdfSvfState,
    env_left: EnvelopeFollower,
    env_right: EnvelopeFollower,
    center_freq_smoother: OnePoleSmoother,
    q_smoother: OnePoleSmoother,
    static_gain_smoother: OnePoleSmoother,
    sc_freq_smoother: OnePoleSmoother,
    sc_q_smoother: OnePoleSmoother,
    attack_coeff: f64,
    release_coeff: f64,
    last_detector_left_db: f64,
    last_detector_right_db: f64,
    last_dynamic_gain_left_db: f64,
    last_dynamic_gain_right_db: f64,
    last_total_gain_left_db: f64,
    last_total_gain_right_db: f64,
    sanitized_sample_count: u64,
}

impl DynamicEqZeroDelaySvfBell {
    pub fn new(config: DynamicEqBellConfig) -> Result<Self, DynamicEqError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let sm = config.smoothing_ms;
        Ok(Self {
            config,
            main_svf_left: ZdfSvfState::new(),
            main_svf_right: ZdfSvfState::new(),
            sidechain_svf_left: ZdfSvfState::new(),
            sidechain_svf_right: ZdfSvfState::new(),
            env_left: EnvelopeFollower::new(),
            env_right: EnvelopeFollower::new(),
            center_freq_smoother: OnePoleSmoother::new(config.center_freq_hz, sm, sr),
            q_smoother: OnePoleSmoother::new(config.q_factor, sm, sr),
            static_gain_smoother: OnePoleSmoother::new(config.static_gain_db, sm, sr),
            sc_freq_smoother: OnePoleSmoother::new(config.sidechain_freq_hz, sm, sr),
            sc_q_smoother: OnePoleSmoother::new(config.sidechain_q_factor, sm, sr),
            attack_coeff: time_ms_to_coeff(config.attack_ms, sr),
            release_coeff: time_ms_to_coeff(config.release_ms, sr),
            last_detector_left_db: MIN_DB_FLOOR,
            last_detector_right_db: MIN_DB_FLOOR,
            last_dynamic_gain_left_db: 0.0,
            last_dynamic_gain_right_db: 0.0,
            last_total_gain_left_db: config.static_gain_db,
            last_total_gain_right_db: config.static_gain_db,
            sanitized_sample_count: 0,
        })
    }

    pub fn config(&self) -> DynamicEqBellConfig {
        self.config
    }

    pub fn update_config(&mut self, config: DynamicEqBellConfig) -> Result<(), DynamicEqError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        self.config = config;
        let sr = config.sample_rate_hz;
        let sm = config.smoothing_ms;

        self.center_freq_smoother.set_time(sm, sr);
        self.q_smoother.set_time(sm, sr);
        self.static_gain_smoother.set_time(sm, sr);
        self.sc_freq_smoother.set_time(sm, sr);
        self.sc_q_smoother.set_time(sm, sr);

        self.center_freq_smoother.set_target(config.center_freq_hz);
        self.q_smoother.set_target(config.q_factor);
        self.static_gain_smoother.set_target(config.static_gain_db);
        self.sc_freq_smoother.set_target(config.sidechain_freq_hz);
        self.sc_q_smoother.set_target(config.sidechain_q_factor);

        self.attack_coeff = time_ms_to_coeff(config.attack_ms, sr);
        self.release_coeff = time_ms_to_coeff(config.release_ms, sr);

        if sr_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.main_svf_left.reset();
        self.main_svf_right.reset();
        self.sidechain_svf_left.reset();
        self.sidechain_svf_right.reset();
        self.env_left.reset();
        self.env_right.reset();
        self.center_freq_smoother.snap(self.config.center_freq_hz);
        self.q_smoother.snap(self.config.q_factor);
        self.static_gain_smoother.snap(self.config.static_gain_db);
        self.sc_freq_smoother.snap(self.config.sidechain_freq_hz);
        self.sc_q_smoother.snap(self.config.sidechain_q_factor);
        self.last_detector_left_db = MIN_DB_FLOOR;
        self.last_detector_right_db = MIN_DB_FLOOR;
        self.last_dynamic_gain_left_db = 0.0;
        self.last_dynamic_gain_right_db = 0.0;
        self.last_total_gain_left_db = self.config.static_gain_db;
        self.last_total_gain_right_db = self.config.static_gain_db;
    }

    pub fn diagnostics(&self) -> DynamicEqDiagnostics {
        let active = !self.config.bypassed
            && (abs_f64(self.last_dynamic_gain_left_db) >= ACTIVE_GAIN_THRESHOLD_DB
                || abs_f64(self.last_dynamic_gain_right_db) >= ACTIVE_GAIN_THRESHOLD_DB);
        DynamicEqDiagnostics {
            detector_level_left_db: self.last_detector_left_db,
            detector_level_right_db: self.last_detector_right_db,
            dynamic_gain_left_db: self.last_dynamic_gain_left_db,
            dynamic_gain_right_db: self.last_dynamic_gain_right_db,
            total_gain_left_db: self.last_total_gain_left_db,
            total_gain_right_db: self.last_total_gain_right_db,
            sanitized_sample_count: self.sanitized_sample_count,
            bypassed: self.config.bypassed,
            dynamic_active: active,
        }
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.process_stereo_sample_with_sidechain(left, right, left, right)
    }

    pub fn process_stereo_sample_with_sidechain(
        &mut self,
        left: f32,
        right: f32,
        sc_left: f32,
        sc_right: f32,
    ) -> (f32, f32) {
        let (in_l, bad_l) = sanitize_input_f32(left);
        let (in_r, bad_r) = sanitize_input_f32(right);
        let (sc_in_l, bad_sc_l) = sanitize_input_f32(sc_left);
        let (sc_in_r, bad_sc_r) = sanitize_input_f32(sc_right);

        let bad_count =
            u64::from(bad_l) + u64::from(bad_r) + u64::from(bad_sc_l) + u64::from(bad_sc_r);
        self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(bad_count);

        let freq = self.center_freq_smoother.next();
        let q = self.q_smoother.next();
        let static_gain = self.static_gain_smoother.next();
        let sc_freq = self.sc_freq_smoother.next();
        let sc_q = self.sc_q_smoother.next();

        let sr = self.config.sample_rate_hz;
        let g_sc = tan_f64(PI * sc_freq / sr);
        let bp_l = self
            .sidechain_svf_left
            .process_bandpass_unit_peak(sc_in_l, g_sc, sc_q);
        let bp_r = self
            .sidechain_svf_right
            .process_bandpass_unit_peak(sc_in_r, g_sc, sc_q);

        let det_l_db = self.env_left.update_detector(
            bp_l,
            self.config.detector_mode,
            self.attack_coeff,
            self.release_coeff,
        );
        let det_r_db = self.env_right.update_detector(
            bp_r,
            self.config.detector_mode,
            self.attack_coeff,
            self.release_coeff,
        );

        let (eff_l_db, eff_r_db) = self.apply_stereo_link(det_l_db, det_r_db);
        let target_dyn_l = self.compute_soft_knee_dynamic_gain_db(eff_l_db);
        let target_dyn_r = self.compute_soft_knee_dynamic_gain_db(eff_r_db);

        let dyn_l =
            self.env_left
                .update_gain_db(target_dyn_l, self.attack_coeff, self.release_coeff);
        let dyn_r =
            self.env_right
                .update_gain_db(target_dyn_r, self.attack_coeff, self.release_coeff);

        let total_l = clamp_f64(static_gain + dyn_l, MIN_TOTAL_GAIN_DB, MAX_TOTAL_GAIN_DB);
        let total_r = clamp_f64(static_gain + dyn_r, MIN_TOTAL_GAIN_DB, MAX_TOTAL_GAIN_DB);

        self.last_detector_left_db = eff_l_db;
        self.last_detector_right_db = eff_r_db;
        self.last_dynamic_gain_left_db = dyn_l;
        self.last_dynamic_gain_right_db = dyn_r;
        self.last_total_gain_left_db = total_l;
        self.last_total_gain_right_db = total_r;

        let g_main = tan_f64(PI * freq / sr);
        let wet_l = self.main_svf_left.process_bell(in_l, g_main, q, total_l);
        let wet_r = self.main_svf_right.process_bell(in_r, g_main, q, total_r);

        if self.config.bypassed {
            (sanitize_f32(in_l as f32), sanitize_f32(in_r as f32))
        } else {
            (sanitize_f32(wet_l as f32), sanitize_f32(wet_r as f32))
        }
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), DynamicEqError> {
        let n = in_left.len();
        if in_right.len() != n || out_left.len() != n || out_right.len() != n {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        for i in 0..n {
            let (l, r) = self.process_stereo_sample(in_left[i], in_right[i]);
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(())
    }

    pub fn process_stereo_block_with_sidechain(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        sc_left: &[f32],
        sc_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), DynamicEqError> {
        let n = in_left.len();
        if in_right.len() != n
            || sc_left.len() != n
            || sc_right.len() != n
            || out_left.len() != n
            || out_right.len() != n
        {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        for i in 0..n {
            let (l, r) = self.process_stereo_sample_with_sidechain(
                in_left[i],
                in_right[i],
                sc_left[i],
                sc_right[i],
            );
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(())
    }

    fn apply_stereo_link(&self, left_db: f64, right_db: f64) -> (f64, f64) {
        match self.config.stereo_link_mode {
            StereoLinkMode::LinkedMax => {
                let m = if left_db >= right_db {
                    left_db
                } else {
                    right_db
                };
                (m, m)
            }
            StereoLinkMode::LinkedAverage => {
                let avg = 0.5 * (left_db + right_db);
                (avg, avg)
            }
            StereoLinkMode::DualMono => (left_db, right_db),
            StereoLinkMode::Blended => {
                let link = clamp_f64(self.config.stereo_link_amount, 0.0, 1.0);
                let shared = if left_db >= right_db {
                    left_db
                } else {
                    right_db
                };
                let l = left_db + link * (shared - left_db);
                let r = right_db + link * (shared - right_db);
                (l, r)
            }
        }
    }

    fn compute_soft_knee_dynamic_gain_db(&self, level_db: f64) -> f64 {
        let threshold = self.config.threshold_db;
        let knee = self.config.knee_width_db;
        let ratio = self.config.ratio;
        let max_range = self.config.max_dynamic_range_db;
        if max_range <= 0.0 || ratio <= 1.0 {
            return 0.0;
        }
        let excess = level_db - threshold;
        let effective_excess = if knee <= 1.0e-6 {
            if excess > 0.0 { excess } else { 0.0 }
        } else {
            let half_knee = 0.5 * knee;
            if excess <= -half_knee {
                0.0
            } else if excess >= half_knee {
                excess
            } else {
                let shifted = excess + half_knee;
                (shifted * shifted) / (2.0 * knee)
            }
        };

        let slope = 1.0 - (1.0 / ratio);
        let raw_delta = clamp_f64(effective_excess * slope, 0.0, max_range);
        match self.config.direction {
            DynamicDirection::DownwardCut => -raw_delta,
            DynamicDirection::UpwardBoost => raw_delta,
        }
    }
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let tau_sec = time_ms * 0.001;
    let denom = tau_sec * sample_rate_hz;
    if denom <= 1.0e-9 {
        1.0
    } else {
        clamp_f64(1.0 - exp_f64(-1.0 / denom), 0.0, 1.0)
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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

fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        x
    }
}

fn sanitize_f32(x: f32) -> f32 {
    let abs_x = if x < 0.0 { -x } else { x };
    if !x.is_finite() || abs_x < DENORMAL_FLOOR_F32 {
        0.0
    } else {
        x
    }
}

fn sanitize_input_f32(x: f32) -> (f64, bool) {
    let abs_x = if x < 0.0 { -x } else { x };
    if !x.is_finite() {
        (0.0, true)
    } else if abs_x > 0.0 && abs_x < DENORMAL_FLOOR_F32 {
        (0.0, true)
    } else {
        (f64::from(x), false)
    }
}

pub(crate) fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + (0x3ff0_0000_0000_0000u64 >> 1);
    let mut y = f64::from_bits(approx_bits);
    let mut i = 0u32;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

pub(crate) fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::MAX } else { 0.0 };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k_float = clamped * INV_LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i64
    } else {
        (k_float - 0.5) as i64
    };
    let r = clamped - (k as f64) * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1u32;
    while n <= 12 {
        term *= r / f64::from(n);
        sum += term;
        n += 1;
    }

    let biased = (k + 1023) as u64;
    let pow2 = f64::from_bits(biased << 52);
    sum * pow2
}

pub(crate) fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -1000.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let mut exp = raw_exp - 1023;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffffu64) | 0x3ff0_0000_0000_0000u64;
    let mut m = f64::from_bits(mantissa_bits);

    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    } else if m < HALF_SQRT_2 {
        m *= 2.0;
        exp -= 1;
    }

    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut pow_u = u;
    let mut acc = 0.0;
    let mut k = 1u32;
    while k <= 15 {
        acc += pow_u / f64::from(k);
        pow_u *= u2;
        k += 2;
    }
    2.0 * acc + (exp as f64) * LN_2
}

pub(crate) fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN_10
}

pub(crate) fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

pub(crate) fn linear_to_db(lin: f64) -> f64 {
    let floored = if lin < LINEAR_FLOOR {
        LINEAR_FLOOR
    } else {
        lin
    };
    20.0 * log10_f64(floored)
}

pub(crate) fn tan_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, 1.0e-7, HALF_PI - 1.0e-5);
    if clamped <= QUARTER_PI {
        tan_reduced_f64(clamped)
    } else {
        let complement = HALF_PI - clamped;
        1.0 / tan_reduced_f64(complement)
    }
}

fn tan_reduced_f64(x: f64) -> f64 {
    let x2 = x * x;
    let sin_x = x
        * (1.0
            - x2 * (1.0 / 6.0
                - x2 * (1.0 / 120.0
                    - x2 * (1.0 / 5_040.0 - x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
    let cos_x = 1.0
        - x2 * (0.5
            - x2 * (1.0 / 24.0
                - x2 * (1.0 / 720.0
                    - x2 * (1.0 / 40_320.0 - x2 * (1.0 / 3_628_800.0 - x2 / 479_001_600.0)))));
    sin_x / cos_x
}

#[cfg(test)]
mod tests;
