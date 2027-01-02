#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FREQ_HZ: f64 = 10.0;
const MAX_FREQ_NYQUIST_RATIO: f64 = 0.485;
const MIN_Q: f64 = 0.1;
const MAX_Q: f64 = 32.0;
const MAX_TOTAL_GAIN_DB: f64 = 48.0;
const DETECTOR_FLOOR_DB: f64 = -144.0;
const DETECTOR_FLOOR_LINEAR: f64 = 6.309_573_444_801_93e-8;
const DENORMAL_EPSILON: f64 = 1.0e-24;
const BYPASS_SMOOTH_MS: f64 = 5.0;
const PI: f64 = core::f64::consts::PI;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const QUARTER_PI: f64 = core::f64::consts::FRAC_PI_4;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const INV_LN_10: f64 = 0.434_294_481_903_251_8;
const SQRT_HALF: f64 = 0.707_106_781_186_547_6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicEqError {
    InvalidSampleRate,
    InvalidCenterFrequency,
    InvalidFilterQ,
    InvalidSidechainFrequency,
    InvalidSidechainQ,
    InvalidSidechainBandBounds,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidDynamicRangeDb,
    InvalidStaticGainDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidHoldMs,
    InvalidRmsWindowMs,
    InvalidDetectorBlend,
    InvalidStereoLinkAmount,
    InvalidSmoothingMs,
    InvalidKeyTrimDb,
    InvalidProbeFrequency,
    ChannelBufferLengthMismatch,
}

impl DynamicEqError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于允许范围内",
            Self::InvalidCenterFrequency => "中心频率必须为有限数值且位于有效奈奎斯特范围内",
            Self::InvalidFilterQ => "滤波器品质因数必须为有限数值且位于允许范围内",
            Self::InvalidSidechainFrequency => "侧链检测频率必须为有限数值且位于有效奈奎斯特范围内",
            Self::InvalidSidechainQ => "侧链检测品质因数必须为有限数值且位于允许范围内",
            Self::InvalidSidechainBandBounds => "侧链高通截止频率必须严格低于低通截止频率",
            Self::InvalidThresholdDb => "触发阈值必须为有限数值且位于允许分贝范围内",
            Self::InvalidRatio => "压缩或扩展比率必须为有限数值且位于允许范围内",
            Self::InvalidKneeDb => "软拐点宽度必须为有限数值且位于允许分贝范围内",
            Self::InvalidDynamicRangeDb => "最大动态增益范围必须为有限数值且位于允许分贝范围内",
            Self::InvalidStaticGainDb => "静态增益偏移必须为有限数值且位于允许分贝范围内",
            Self::InvalidAttackMs => "启动时间必须为有限数值且位于允许毫秒范围内",
            Self::InvalidReleaseMs => "释放时间必须为有限数值且位于允许毫秒范围内",
            Self::InvalidHoldMs => "保持时间必须为有限数值且位于允许毫秒范围内",
            Self::InvalidRmsWindowMs => "均方根检测窗口必须为有限数值且位于允许毫秒范围内",
            Self::InvalidDetectorBlend => "峰值与均方根混合比例必须为有限数值且位于零到一之间",
            Self::InvalidStereoLinkAmount => "立体声联动比例必须为有限数值且位于零到一之间",
            Self::InvalidSmoothingMs => "系数平滑时间必须为有限数值且位于允许毫秒范围内",
            Self::InvalidKeyTrimDb => "侧链输入微调增益必须为有限数值且位于允许分贝范围内",
            Self::InvalidProbeFrequency => "频响探测频率必须为有限数值且位于有效奈奎斯特范围内",
            Self::ChannelBufferLengthMismatch => "左右声道或外部侧链缓冲区长度不一致",
        }
    }
}

impl fmt::Display for DynamicEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for DynamicEqError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicEqBandShape {
    Bell,
    LowShelf,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicMode {
    DownwardCompress,
    DownwardExpand,
    UpwardCompress,
    UpwardExpand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainSource {
    Internal,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidechainFilterMode {
    BandPass,
    TrackedBandPass,
    BandLimited,
    Bypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    DualMono,
    MaxLink,
    AverageLink,
    MidSide,
    MidOnly,
    SideOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectorConfig {
    pub attack_ms: f64,
    pub release_ms: f64,
    pub hold_ms: f64,
    pub rms_window_ms: f64,
    pub rms_peak_blend: f64,
    pub key_trim_db: f64,
}

impl Default for DetectorConfig {
    fn default() -> Self {
        Self {
            attack_ms: 8.0,
            release_ms: 120.0,
            hold_ms: 0.0,
            rms_window_ms: 15.0,
            rms_peak_blend: 0.5,
            key_trim_db: 0.0,
        }
    }
}

impl DetectorConfig {
    pub fn validate(&self) -> Result<(), DynamicEqError> {
        use DynamicEqError as E;
        chk(self.attack_ms, 0.05, 1_000.0, E::InvalidAttackMs)?;
        chk(self.release_ms, 1.0, 5_000.0, E::InvalidReleaseMs)?;
        chk(self.hold_ms, 0.0, 1_000.0, E::InvalidHoldMs)?;
        chk(self.rms_window_ms, 0.5, 500.0, E::InvalidRmsWindowMs)?;
        chk(self.rms_peak_blend, 0.0, 1.0, E::InvalidDetectorBlend)?;
        chk(self.key_trim_db, -36.0, 36.0, E::InvalidKeyTrimDb)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidechainFilterConfig {
    pub source: SidechainSource,
    pub mode: SidechainFilterMode,
    pub frequency_hz: f64,
    pub q: f64,
    pub highpass_hz: f64,
    pub lowpass_hz: f64,
}

impl Default for SidechainFilterConfig {
    fn default() -> Self {
        Self {
            source: SidechainSource::Internal,
            mode: SidechainFilterMode::TrackedBandPass,
            frequency_hz: 1_000.0,
            q: 1.414_213_562_373_095_1,
            highpass_hz: 120.0,
            lowpass_hz: 8_000.0,
        }
    }
}

impl SidechainFilterConfig {
    pub fn validate(&self, sr: f64) -> Result<(), DynamicEqError> {
        use DynamicEqError as E;
        let mf = sr * MAX_FREQ_NYQUIST_RATIO;
        chk(
            self.frequency_hz,
            MIN_FREQ_HZ,
            mf,
            E::InvalidSidechainFrequency,
        )?;
        chk(self.q, MIN_Q, MAX_Q, E::InvalidSidechainQ)?;
        chk(
            self.highpass_hz,
            MIN_FREQ_HZ,
            mf,
            E::InvalidSidechainFrequency,
        )?;
        chk(
            self.lowpass_hz,
            MIN_FREQ_HZ,
            mf,
            E::InvalidSidechainFrequency,
        )?;
        if self.mode == SidechainFilterMode::BandLimited && self.highpass_hz >= self.lowpass_hz {
            return Err(E::InvalidSidechainBandBounds);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicCurveConfig {
    pub mode: DynamicMode,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub max_range_db: f64,
    pub static_gain_db: f64,
    pub invert_polarity: bool,
}

impl Default for DynamicCurveConfig {
    fn default() -> Self {
        Self {
            mode: DynamicMode::DownwardCompress,
            threshold_db: -18.0,
            ratio: 3.0,
            knee_db: 6.0,
            max_range_db: 12.0,
            static_gain_db: 0.0,
            invert_polarity: false,
        }
    }
}

impl DynamicCurveConfig {
    pub fn validate(&self) -> Result<(), DynamicEqError> {
        use DynamicEqError as E;
        chk(self.threshold_db, -96.0, 24.0, E::InvalidThresholdDb)?;
        chk(self.ratio, 1.0, 32.0, E::InvalidRatio)?;
        chk(self.knee_db, 0.0, 36.0, E::InvalidKneeDb)?;
        chk(self.max_range_db, 0.0, 36.0, E::InvalidDynamicRangeDb)?;
        chk(self.static_gain_db, -24.0, 24.0, E::InvalidStaticGainDb)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandConfig {
    pub sample_rate_hz: f64,
    pub shape: DynamicEqBandShape,
    pub center_freq_hz: f64,
    pub q: f64,
    pub curve: DynamicCurveConfig,
    pub detector: DetectorConfig,
    pub sidechain: SidechainFilterConfig,
    pub stereo_link_mode: StereoLinkMode,
    pub stereo_link_amount: f64,
    pub coeff_smoothing_ms: f64,
    pub bypass: bool,
    pub sidechain_audition: bool,
}

impl Default for BandConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            shape: DynamicEqBandShape::Bell,
            center_freq_hz: 1_000.0,
            q: 1.414_213_562_373_095_1,
            curve: DynamicCurveConfig::default(),
            detector: DetectorConfig::default(),
            sidechain: SidechainFilterConfig::default(),
            stereo_link_mode: StereoLinkMode::MaxLink,
            stereo_link_amount: 1.0,
            coeff_smoothing_ms: 8.0,
            bypass: false,
            sidechain_audition: false,
        }
    }
}

impl BandConfig {
    pub fn validate(&self) -> Result<(), DynamicEqError> {
        use DynamicEqError as E;
        let sr = self.sample_rate_hz;
        chk(
            sr,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            E::InvalidSampleRate,
        )?;
        let mf = sr * MAX_FREQ_NYQUIST_RATIO;
        chk(
            self.center_freq_hz,
            MIN_FREQ_HZ,
            mf,
            E::InvalidCenterFrequency,
        )?;
        chk(self.q, MIN_Q, MAX_Q, E::InvalidFilterQ)?;
        self.curve.validate()?;
        self.detector.validate()?;
        self.sidechain.validate(sr)?;
        chk(
            self.stereo_link_amount,
            0.0,
            1.0,
            E::InvalidStereoLinkAmount,
        )?;
        chk(self.coeff_smoothing_ms, 0.1, 250.0, E::InvalidSmoothingMs)
    }

    pub fn effective_sidechain_freq_q(&self) -> (f64, f64) {
        if self.sidechain.mode == SidechainFilterMode::TrackedBandPass {
            (self.center_freq_hz, self.q)
        } else {
            (self.sidechain.frequency_hz, self.sidechain.q)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandTelemetrySnapshot {
    pub detector_left_db: f64,
    pub detector_right_db: f64,
    pub linked_left_db: f64,
    pub linked_right_db: f64,
    pub dynamic_gain_left_db: f64,
    pub dynamic_gain_right_db: f64,
    pub applied_gain_left_db: f64,
    pub applied_gain_right_db: f64,
    pub smoothed_freq_hz: f64,
    pub smoothed_q: f64,
}

impl Default for BandTelemetrySnapshot {
    fn default() -> Self {
        Self {
            detector_left_db: DETECTOR_FLOOR_DB,
            detector_right_db: DETECTOR_FLOOR_DB,
            linked_left_db: DETECTOR_FLOOR_DB,
            linked_right_db: DETECTOR_FLOOR_DB,
            dynamic_gain_left_db: 0.0,
            dynamic_gain_right_db: 0.0,
            applied_gain_left_db: 0.0,
            applied_gain_right_db: 0.0,
            smoothed_freq_hz: 1_000.0,
            smoothed_q: 1.414_213_562_373_095_1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    pub fn new(initial: f64, time_ms: f64, sr: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: time_constant_coeff(time_ms, sr),
        }
    }

    pub fn set_time_ms(&mut self, time_ms: f64, sr: f64) {
        self.coeff = time_constant_coeff(time_ms, sr);
    }

    pub fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    pub fn snap_to(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    pub fn next_sample(&mut self) -> f64 {
        let d = self.target - self.current;
        self.current = if abs_f64(d) <= DENORMAL_EPSILON {
            self.target
        } else {
            flush_denormal(self.current + self.coeff * d)
        };
        self.current
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TptSvfCoefficients {
    a1: f64,
    a2: f64,
    a3: f64,
    m0: f64,
    m1: f64,
    m2: f64,
    g_eff: f64,
    k_eff: f64,
}

impl TptSvfCoefficients {
    fn from_gk(g: f64, k: f64, m0: f64, m1: f64, m2: f64) -> Self {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        Self {
            a1,
            a2,
            a3: g * a2,
            m0,
            m1,
            m2,
            g_eff: g,
            k_eff: k,
        }
    }

    fn warped_g(freq_hz: f64, sr: f64) -> f64 {
        let f = f64::clamp(freq_hz, MIN_FREQ_HZ, sr * MAX_FREQ_NYQUIST_RATIO);
        tan_f64(PI * f / sr)
    }

    pub fn for_band(
        shape: DynamicEqBandShape,
        freq_hz: f64,
        q: f64,
        gain_db: f64,
        sr: f64,
    ) -> Self {
        let sq = f64::clamp(q, MIN_Q, MAX_Q);
        let sg = f64::clamp(gain_db, -MAX_TOTAL_GAIN_DB, MAX_TOTAL_GAIN_DB);
        let g = Self::warped_g(freq_hz, sr);
        let a = pow10_f64(sg * 0.025);
        match shape {
            DynamicEqBandShape::Bell => {
                let k = 1.0 / (sq * a);
                Self::from_gk(g, k, 1.0, k * (a * a - 1.0), 0.0)
            }
            DynamicEqBandShape::LowShelf => {
                let k = 1.0 / sq;
                Self::from_gk(g / sqrt_f64(a), k, 1.0, k * (a - 1.0), a * a - 1.0)
            }
            DynamicEqBandShape::HighShelf => {
                let k = 1.0 / sq;
                Self::from_gk(g * sqrt_f64(a), k, a * a, k * (1.0 - a) * a, 1.0 - a * a)
            }
        }
    }

    pub fn for_key(kind: u8, freq_hz: f64, q: f64, sr: f64) -> Self {
        let k = 1.0 / f64::clamp(q, MIN_Q, MAX_Q);
        let g = Self::warped_g(freq_hz, sr);
        match kind {
            0 => Self::from_gk(g, k, 0.0, k, 0.0),
            1 => Self::from_gk(g, k, 1.0, -k, -1.0),
            _ => Self::from_gk(g, k, 0.0, 0.0, 1.0),
        }
    }

    pub fn magnitude_db_at(&self, probe_hz: f64, sr: f64) -> f64 {
        let x = tan_f64(PI * probe_hz / sr) / f64::max(self.g_eff, DENORMAL_EPSILON);
        let d = 1.0 - x * x;
        let re_n = self.m0 * d + self.m2;
        let im_n = (self.m0 * self.k_eff + self.m1) * x;
        let im_d = self.k_eff * x;
        let num_sq = re_n * re_n + im_n * im_n;
        let den_sq = f64::max(d * d + im_d * im_d, DENORMAL_EPSILON);
        10.0 * log10_f64(f64::max(
            num_sq / den_sq,
            DETECTOR_FLOOR_LINEAR * DETECTOR_FLOOR_LINEAR,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TptSvfChannel {
    ic1eq: f64,
    ic2eq: f64,
}

impl TptSvfChannel {
    pub fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    pub fn process_sample(&mut self, input: f64, c: &TptSvfCoefficients) -> f64 {
        let x = sanitize_sample(input);
        let v3 = x - self.ic2eq;
        let v1 = c.a1 * self.ic1eq + c.a2 * v3;
        let v2 = self.ic2eq + c.a2 * self.ic1eq + c.a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        flush_denormal(c.m0 * x + c.m1 * v1 + c.m2 * v2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidechainKeyFilter {
    svfs: [TptSvfChannel; 3],
    coeffs: [TptSvfCoefficients; 3],
    mode: SidechainFilterMode,
    trim_linear: f64,
}

impl SidechainKeyFilter {
    pub fn new(cfg: &BandConfig) -> Self {
        let (f, q) = cfg.effective_sidechain_freq_q();
        let mut s = Self {
            svfs: [TptSvfChannel::new(); 3],
            coeffs: [TptSvfCoefficients::for_key(0, f, q, cfg.sample_rate_hz); 3],
            mode: cfg.sidechain.mode,
            trim_linear: 1.0,
        };
        s.sync_from_config(cfg, f, q);
        s
    }

    pub fn sync_from_config(&mut self, cfg: &BandConfig, bp_f: f64, bp_q: f64) {
        let sr = cfg.sample_rate_hz;
        self.mode = cfg.sidechain.mode;
        self.coeffs[0] = TptSvfCoefficients::for_key(0, bp_f, bp_q, sr);
        self.coeffs[1] = TptSvfCoefficients::for_key(1, cfg.sidechain.highpass_hz, SQRT_HALF, sr);
        self.coeffs[2] = TptSvfCoefficients::for_key(2, cfg.sidechain.lowpass_hz, SQRT_HALF, sr);
        self.trim_linear = db_to_linear(cfg.detector.key_trim_db);
    }

    pub fn reset(&mut self) {
        for s in &mut self.svfs {
            s.reset();
        }
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_sample(input) * self.trim_linear;
        match self.mode {
            SidechainFilterMode::BandPass | SidechainFilterMode::TrackedBandPass => {
                self.svfs[0].process_sample(x, &self.coeffs[0])
            }
            SidechainFilterMode::BandLimited => {
                let hp = self.svfs[1].process_sample(x, &self.coeffs[1]);
                self.svfs[2].process_sample(hp, &self.coeffs[2])
            }
            SidechainFilterMode::Bypass => x,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HybridEnvelopeDetector {
    peak_env: f64,
    rms_mean_sq: f64,
    rms_env: f64,
    attack_coeff: f64,
    release_coeff: f64,
    rms_window_coeff: f64,
    rms_peak_blend: f64,
    hold_samples: u32,
    hold_counter: u32,
}

impl HybridEnvelopeDetector {
    pub fn new(cfg: &DetectorConfig, sr: f64) -> Self {
        let mut d = Self {
            peak_env: 0.0,
            rms_mean_sq: 0.0,
            rms_env: 0.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            rms_window_coeff: 0.0,
            rms_peak_blend: cfg.rms_peak_blend,
            hold_samples: 0,
            hold_counter: 0,
        };
        d.update_config(cfg, sr);
        d
    }

    pub fn update_config(&mut self, cfg: &DetectorConfig, sr: f64) {
        self.attack_coeff = time_constant_coeff(cfg.attack_ms, sr);
        self.release_coeff = time_constant_coeff(cfg.release_ms, sr);
        self.rms_window_coeff = time_constant_coeff(cfg.rms_window_ms, sr);
        self.rms_peak_blend = f64::clamp(cfg.rms_peak_blend, 0.0, 1.0);
        let raw_hold = cfg.hold_ms * 0.001 * sr;
        self.hold_samples = if raw_hold <= 0.0 {
            0
        } else {
            f64::clamp(raw_hold + 0.5, 0.0, 400_000_000.0) as u32
        };
        if self.hold_counter > self.hold_samples {
            self.hold_counter = self.hold_samples;
        }
    }

    pub fn reset(&mut self) {
        self.peak_env = 0.0;
        self.rms_mean_sq = 0.0;
        self.rms_env = 0.0;
        self.hold_counter = 0;
    }

    pub fn peak_envelope(&self) -> f64 {
        self.peak_env
    }

    pub fn process_sample(&mut self, key_sample: f64) -> f64 {
        let clean = sanitize_sample(key_sample);
        let rect = abs_f64(clean);
        if rect >= self.peak_env {
            self.peak_env = follow(self.peak_env, rect, self.attack_coeff);
            self.hold_counter = self.hold_samples;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
        } else {
            self.peak_env = follow(self.peak_env, rect, self.release_coeff);
        }

        self.rms_mean_sq = follow(self.rms_mean_sq, clean * clean, self.rms_window_coeff);
        let inst_rms = sqrt_f64(f64::max(self.rms_mean_sq, 0.0));
        let c = if inst_rms >= self.rms_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.rms_env = follow(self.rms_env, inst_rms, c);

        let b = self.rms_peak_blend;
        linear_to_db((1.0 - b) * self.peak_env + b * self.rms_env)
    }
}

pub fn compute_dynamic_gain_delta_db(envelope_db: f64, curve: &DynamicCurveConfig) -> f64 {
    if curve.max_range_db <= 0.0 || curve.ratio <= 1.0 {
        return 0.0;
    }
    let env = f64::clamp(envelope_db, DETECTOR_FLOOR_DB, 60.0);
    let knee = f64::max(curve.knee_db, 0.0);
    let (dist, slope, sign) = match curve.mode {
        DynamicMode::DownwardCompress => (env - curve.threshold_db, 1.0 - 1.0 / curve.ratio, -1.0),
        DynamicMode::DownwardExpand => (curve.threshold_db - env, curve.ratio - 1.0, -1.0),
        DynamicMode::UpwardCompress => (curve.threshold_db - env, 1.0 - 1.0 / curve.ratio, 1.0),
        DynamicMode::UpwardExpand => (env - curve.threshold_db, curve.ratio - 1.0, 1.0),
    };
    let mag = f64::clamp(
        soft_knee_excess(dist, knee) * slope,
        0.0,
        curve.max_range_db,
    );
    let raw = sign * mag;
    if curve.invert_polarity { -raw } else { raw }
}

fn soft_knee_excess(dist: f64, knee: f64) -> f64 {
    if knee <= 1.0e-9 {
        return f64::max(dist, 0.0);
    }
    let half = 0.5 * knee;
    if dist <= -half {
        0.0
    } else if dist >= half {
        dist
    } else {
        let s = dist + half;
        (s * s) / (2.0 * knee)
    }
}

fn link_stereo_envelopes(l: f64, r: f64, mode: StereoLinkMode, amt: f64) -> (f64, f64) {
    let a = f64::clamp(amt, 0.0, 1.0);
    match mode {
        StereoLinkMode::DualMono | StereoLinkMode::MidOnly | StereoLinkMode::SideOnly => (l, r),
        StereoLinkMode::MaxLink => {
            let m = f64::max(l, r);
            (l + a * (m - l), r + a * (m - r))
        }
        StereoLinkMode::AverageLink | StereoLinkMode::MidSide => {
            let m = 0.5 * (l + r);
            (l + a * (m - l), r + a * (m - r))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqBandProcessor {
    config: BandConfig,
    sc_filters: [SidechainKeyFilter; 2],
    detectors: [HybridEnvelopeDetector; 2],
    eq_svfs: [TptSvfChannel; 2],
    smoothers: [OnePoleSmoother; 6],
    bypass_wet: OnePoleSmoother,
    telemetry: BandTelemetrySnapshot,
}

impl DynamicEqBandProcessor {
    pub fn new(config: BandConfig) -> Result<Self, DynamicEqError> {
        config.validate()?;
        let (sc_f, sc_q) = config.effective_sidechain_freq_q();
        let wet = if config.bypass { 0.0 } else { 1.0 };
        let g0 = config.curve.static_gain_db;
        let sr = config.sample_rate_hz;
        let sm = config.coeff_smoothing_ms;
        let sc = SidechainKeyFilter::new(&config);
        let det = HybridEnvelopeDetector::new(&config.detector, sr);
        let smoothers = [
            OnePoleSmoother::new(config.center_freq_hz, sm, sr),
            OnePoleSmoother::new(config.q, sm, sr),
            OnePoleSmoother::new(sc_f, sm, sr),
            OnePoleSmoother::new(sc_q, sm, sr),
            OnePoleSmoother::new(g0, sm, sr),
            OnePoleSmoother::new(g0, sm, sr),
        ];
        let telemetry = BandTelemetrySnapshot {
            applied_gain_left_db: g0,
            applied_gain_right_db: g0,
            smoothed_freq_hz: config.center_freq_hz,
            smoothed_q: config.q,
            ..BandTelemetrySnapshot::default()
        };
        Ok(Self {
            sc_filters: [sc, sc],
            detectors: [det, det],
            eq_svfs: [TptSvfChannel::new(); 2],
            smoothers,
            bypass_wet: OnePoleSmoother::new(wet, BYPASS_SMOOTH_MS, sr),
            config,
            telemetry,
        })
    }

    pub fn update_config(&mut self, config: BandConfig) -> Result<(), DynamicEqError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        let (sc_f, sc_q) = config.effective_sidechain_freq_q();
        let sr = config.sample_rate_hz;
        let sm = config.coeff_smoothing_ms;

        self.config = config;
        for det in &mut self.detectors {
            det.update_config(&config.detector, sr);
        }
        for s in &mut self.smoothers {
            s.set_time_ms(sm, sr);
        }
        self.bypass_wet.set_time_ms(BYPASS_SMOOTH_MS, sr);
        self.smoothers[0].set_target(config.center_freq_hz);
        self.smoothers[1].set_target(config.q);
        self.smoothers[2].set_target(sc_f);
        self.smoothers[3].set_target(sc_q);
        self.bypass_wet
            .set_target(if config.bypass { 0.0 } else { 1.0 });

        if sr_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn snap_smoothers(&mut self) {
        let (sc_f, sc_q) = self.config.effective_sidechain_freq_q();
        let g0 = self.config.curve.static_gain_db;
        let vals = [
            self.config.center_freq_hz,
            self.config.q,
            sc_f,
            sc_q,
            g0,
            g0,
        ];
        for i in 0..6 {
            self.smoothers[i].snap_to(vals[i]);
        }
        self.bypass_wet
            .snap_to(if self.config.bypass { 0.0 } else { 1.0 });
        for f in &mut self.sc_filters {
            f.sync_from_config(&self.config, sc_f, sc_q);
        }
        self.telemetry.smoothed_freq_hz = self.config.center_freq_hz;
        self.telemetry.smoothed_q = self.config.q;
        self.telemetry.applied_gain_left_db = g0;
        self.telemetry.applied_gain_right_db = g0;
    }

    pub fn reset(&mut self) {
        for ch in 0..2 {
            self.sc_filters[ch].reset();
            self.detectors[ch].reset();
            self.eq_svfs[ch].reset();
        }
        self.telemetry = BandTelemetrySnapshot::default();
        self.snap_smoothers();
    }

    pub fn config(&self) -> &BandConfig {
        &self.config
    }

    pub fn telemetry(&self) -> BandTelemetrySnapshot {
        self.telemetry
    }

    pub fn compute_static_magnitude_db(
        &self,
        probe_hz: f64,
        gain_db: f64,
    ) -> Result<f64, DynamicEqError> {
        let mf = self.config.sample_rate_hz * MAX_FREQ_NYQUIST_RATIO;
        chk(
            probe_hz,
            MIN_FREQ_HZ,
            mf,
            DynamicEqError::InvalidProbeFrequency,
        )?;
        let c = TptSvfCoefficients::for_band(
            self.config.shape,
            self.config.center_freq_hz,
            self.config.q,
            gain_db,
            self.config.sample_rate_hz,
        );
        Ok(c.magnitude_db_at(probe_hz, self.config.sample_rate_hz))
    }

    pub fn process_sample(
        &mut self,
        left: f64,
        right: f64,
        ext_left: Option<f64>,
        ext_right: Option<f64>,
    ) -> (f64, f64) {
        let (in_l, in_r) = (sanitize_sample(left), sanitize_sample(right));
        let (rk_l, rk_r) = match self.config.sidechain.source {
            SidechainSource::Internal => (in_l, in_r),
            SidechainSource::External => (
                sanitize_sample(ext_left.unwrap_or(0.0)),
                sanitize_sample(ext_right.unwrap_or(0.0)),
            ),
        };

        let is_ms = matches!(
            self.config.stereo_link_mode,
            StereoLinkMode::MidSide | StereoLinkMode::MidOnly | StereoLinkMode::SideOnly
        );
        let (p_in_l, p_in_r, p_key_l, p_key_r) = if is_ms {
            (
                (in_l + in_r) * SQRT_HALF,
                (in_l - in_r) * SQRT_HALF,
                (rk_l + rk_r) * SQRT_HALF,
                (rk_l - rk_r) * SQRT_HALF,
            )
        } else {
            (in_l, in_r, rk_l, rk_r)
        };

        let (sc_f, sc_q) = (
            self.smoothers[2].next_sample(),
            self.smoothers[3].next_sample(),
        );
        for f in &mut self.sc_filters {
            f.sync_from_config(&self.config, sc_f, sc_q);
        }

        let key_l = self.sc_filters[0].process_sample(p_key_l);
        let key_r = self.sc_filters[1].process_sample(p_key_r);
        let env_l = self.detectors[0].process_sample(key_l);
        let env_r = self.detectors[1].process_sample(key_r);
        let (lnk_l, lnk_r) = link_stereo_envelopes(
            env_l,
            env_r,
            self.config.stereo_link_mode,
            self.config.stereo_link_amount,
        );

        let act_l = self.config.stereo_link_mode != StereoLinkMode::SideOnly;
        let act_r = self.config.stereo_link_mode != StereoLinkMode::MidOnly;
        let dyn_l = if act_l {
            compute_dynamic_gain_delta_db(lnk_l, &self.config.curve)
        } else {
            0.0
        };
        let dyn_r = if act_r {
            compute_dynamic_gain_delta_db(lnk_r, &self.config.curve)
        } else {
            0.0
        };
        let st = self.config.curve.static_gain_db;
        let tg_l = f64::clamp(
            if act_l { st + dyn_l } else { 0.0 },
            -MAX_TOTAL_GAIN_DB,
            MAX_TOTAL_GAIN_DB,
        );
        let tg_r = f64::clamp(
            if act_r { st + dyn_r } else { 0.0 },
            -MAX_TOTAL_GAIN_DB,
            MAX_TOTAL_GAIN_DB,
        );
        self.smoothers[4].set_target(tg_l);
        self.smoothers[5].set_target(tg_r);

        let sm_f = self.smoothers[0].next_sample();
        let sm_q = self.smoothers[1].next_sample();
        let sm_gl = self.smoothers[4].next_sample();
        let sm_gr = self.smoothers[5].next_sample();
        let wet = self.bypass_wet.next_sample();

        let sr = self.config.sample_rate_hz;
        let c_l = TptSvfCoefficients::for_band(self.config.shape, sm_f, sm_q, sm_gl, sr);
        let c_r = if abs_f64(sm_gr - sm_gl) <= 1.0e-9 {
            c_l
        } else {
            TptSvfCoefficients::for_band(self.config.shape, sm_f, sm_q, sm_gr, sr)
        };

        let f_l = self.eq_svfs[0].process_sample(p_in_l, &c_l);
        let f_r = self.eq_svfs[1].process_sample(p_in_r, &c_r);
        let (w_l, w_r) = if self.config.sidechain_audition {
            (key_l, key_r)
        } else {
            (f_l, f_r)
        };
        let (d_l, d_r) = if is_ms {
            ((w_l + w_r) * SQRT_HALF, (w_l - w_r) * SQRT_HALF)
        } else {
            (w_l, w_r)
        };

        self.telemetry = BandTelemetrySnapshot {
            detector_left_db: env_l,
            detector_right_db: env_r,
            linked_left_db: lnk_l,
            linked_right_db: lnk_r,
            dynamic_gain_left_db: dyn_l,
            dynamic_gain_right_db: dyn_r,
            applied_gain_left_db: sm_gl,
            applied_gain_right_db: sm_gr,
            smoothed_freq_hz: sm_f,
            smoothed_q: sm_q,
        };
        (
            flush_denormal(in_l + wet * (d_l - in_l)),
            flush_denormal(in_r + wet * (d_r - in_r)),
        )
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        ext_left: Option<&[f64]>,
        ext_right: Option<&[f64]>,
    ) -> Result<(), DynamicEqError> {
        check_block_len(
            left.len(),
            right.len(),
            ext_left.map(|s| s.len()),
            ext_right.map(|s| s.len()),
        )?;
        for i in 0..left.len() {
            (left[i], right[i]) = self.process_sample(
                left[i],
                right[i],
                ext_left.map(|b| b[i]),
                ext_right.map(|b| b[i]),
            );
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        ext_left: Option<&[f32]>,
        ext_right: Option<&[f32]>,
    ) -> Result<(), DynamicEqError> {
        check_block_len(
            left.len(),
            right.len(),
            ext_left.map(|s| s.len()),
            ext_right.map(|s| s.len()),
        )?;
        for i in 0..left.len() {
            (left[i], right[i]) = {
                let (l, r) = self.process_sample(
                    left[i] as f64,
                    right[i] as f64,
                    ext_left.map(|b| b[i] as f64),
                    ext_right.map(|b| b[i] as f64),
                );
                (l as f32, r as f32)
            };
        }
        Ok(())
    }
}

fn chk(v: f64, lo: f64, hi: f64, e: DynamicEqError) -> Result<(), DynamicEqError> {
    if v.is_finite() && v >= lo && v <= hi {
        Ok(())
    } else {
        Err(e)
    }
}

fn check_block_len(
    n: usize,
    r: usize,
    el: Option<usize>,
    er: Option<usize>,
) -> Result<(), DynamicEqError> {
    if r != n || el.is_some_and(|x| x != n) || er.is_some_and(|x| x != n) {
        return Err(DynamicEqError::ChannelBufferLengthMismatch);
    }
    Ok(())
}

fn follow(cur: f64, target: f64, coeff: f64) -> f64 {
    flush_denormal(cur + coeff * (target - cur))
}

fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() {
        flush_denormal(sample)
    } else {
        0.0
    }
}

pub fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_EPSILON {
        0.0
    } else {
        x
    }
}

pub fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let exp = ((x.to_bits() >> 52) & 0x7ff) as i64 - 1023;
    let half_exp = if exp >= 0 { exp / 2 } else { (exp - 1) / 2 };
    let mut y = f64::from_bits(((half_exp + 1023) as u64) << 52) * 1.25;
    let mut i = 0;
    while i < 8 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x < -708.0 {
        return 0.0;
    }
    if x > 709.0 {
        return f64::MAX;
    }
    let scaled = x * INV_LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    sum * f64::from_bits(((k + 1023) as u64) << 52)
}

pub fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return DETECTOR_FLOOR_DB * LN_10 * 0.05;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52));
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        exp += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut power = u;
    let mut series = 0.0;
    let mut denom = 1.0;
    let mut i = 0;
    while i < 9 {
        series += power / denom;
        power *= u2;
        denom += 2.0;
        i += 1;
    }
    (exp as f64) * LN_2 + 2.0 * series
}

pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN_10
}

pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

pub fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

pub fn linear_to_db(linear: f64) -> f64 {
    f64::max(
        20.0 * log10_f64(f64::max(abs_f64(linear), DETECTOR_FLOOR_LINEAR)),
        DETECTOR_FLOOR_DB,
    )
}

pub fn tan_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let clamped = f64::min(abs_f64(x), HALF_PI - 1.0e-7);
    let val = if clamped <= QUARTER_PI {
        tan_reduced_cf(clamped)
    } else {
        1.0 / f64::max(tan_reduced_cf(HALF_PI - clamped), 1.0e-15)
    };
    sign * val
}

fn tan_reduced_cf(x: f64) -> f64 {
    let x2 = x * x;
    let mut denom = 15.0;
    let mut k = 13.0;
    while k >= 1.0 {
        denom = k - x2 / denom;
        k -= 2.0;
    }
    x / denom
}

pub fn time_constant_coeff(time_ms: f64, sr: f64) -> f64 {
    if time_ms <= 0.0 || sr <= 0.0 {
        return 1.0;
    }
    f64::clamp(1.0 - exp_f64(-1.0 / (time_ms * 0.001 * sr)), 0.0, 1.0)
}

#[cfg(test)]
mod tests;
