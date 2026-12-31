#[cfg(test)]
mod tests;

const MAX_BANDS: usize = 8;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_FREQ_HZ: f32 = 20.0;
const MAX_FREQ_HZ: f32 = 22000.0;
const MIN_Q: f32 = 0.1;
const MAX_Q: f32 = 20.0;
const MIN_STATIC_GAIN_DB: f32 = -24.0;
const MAX_STATIC_GAIN_DB: f32 = 24.0;
const MIN_THRESHOLD_DB: f32 = -80.0;
const MAX_THRESHOLD_DB: f32 = 12.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 20.0;
const MIN_KNEE_DB: f32 = 0.0;
const MAX_KNEE_DB: f32 = 24.0;
const MIN_RANGE_DB: f32 = -24.0;
const MAX_RANGE_DB: f32 = 24.0;
const MIN_ATTACK_MS: f32 = 0.1;
const MAX_ATTACK_MS: f32 = 500.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 3000.0;
const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_GAIN_DB: f32 = 24.0;
const MIN_WIDTH: f32 = 0.0;
const MAX_WIDTH: f32 = 2.0;
const MIN_DB_FLOOR: f32 = -120.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const NYQUIST_RATIO: f32 = 0.45;
const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;
const LN_2: f32 = core::f32::consts::LN_2;
const INV_LN_2: f32 = core::f32::consts::LOG2_E;
const LN_10: f32 = core::f32::consts::LN_10;
const INV_LN_10: f32 = 0.4342945;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MsDynamicEqError {
    InvalidSampleRate,
    InvalidBandIndex,
    InvalidFrequency,
    InvalidQ,
    InvalidStaticGainDb,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidRangeDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidSidechainLink,
    InvalidMix,
    InvalidWidth,
    InvalidOutputGainDb,
    InvalidChannelPair,
    BufferLengthMismatch,
}

impl MsDynamicEqError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于 8000 至 384000 赫兹之间",
            Self::InvalidBandIndex => "频段索引越界，仅支持 0 至 7 共 8 个频段",
            Self::InvalidFrequency => "中心频率无效，必须为有限数值且位于 20 至 22000 赫兹之间",
            Self::InvalidQ => "品质因数无效，必须为有限数值且位于 0.1 至 20 之间",
            Self::InvalidStaticGainDb => "静态增益无效，必须为有限数值且位于 -24 至 24 分贝之间",
            Self::InvalidThresholdDb => "触发阈值无效，必须为有限数值且位于 -80 至 12 分贝之间",
            Self::InvalidRatio => "动态压缩比无效，必须为有限数值且位于 1 至 20 之间",
            Self::InvalidKneeDb => "软拐点宽度无效，必须为有限数值且位于 0 至 24 分贝之间",
            Self::InvalidRangeDb => "动态范围无效，必须为有限数值且位于 -24 至 24 分贝之间",
            Self::InvalidAttackMs => "起音时间无效，必须为有限数值且位于 0.1 至 500 毫秒之间",
            Self::InvalidReleaseMs => "释放时间无效，必须为有限数值且位于 5 至 3000 毫秒之间",
            Self::InvalidSidechainLink => "侧链联动系数无效，必须为有限数值且位于 0 至 1 之间",
            Self::InvalidMix => "干湿混合比无效，必须为有限数值且位于 0 至 1 之间",
            Self::InvalidWidth => "立体声宽度无效，必须为有限数值且位于 0 至 2 之间",
            Self::InvalidOutputGainDb => "输出增益无效，必须为有限数值且位于 -24 至 24 分贝之间",
            Self::InvalidChannelPair => "输入采样值必须为有限数值",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl core::fmt::Display for MsDynamicEqError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StereoMode {
    #[default]
    MidSide,
    Stereo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BandTarget {
    #[default]
    Linked,
    Primary,
    Secondary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterShape {
    #[default]
    Bell,
    LowShelf,
    HighShelf,
    Tilt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetectionMode {
    Peak,
    #[default]
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandParams {
    pub enabled: bool,
    pub solo: bool,
    pub target: BandTarget,
    pub shape: FilterShape,
    pub detection: DetectionMode,
    pub freq_hz: f32,
    pub q: f32,
    pub static_gain_db: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub knee_db: f32,
    pub range_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub sc_link: f32,
    pub external_sidechain: bool,
}

impl Default for BandParams {
    fn default() -> Self {
        Self {
            enabled: false,
            solo: false,
            target: BandTarget::Linked,
            shape: FilterShape::Bell,
            detection: DetectionMode::Rms,
            freq_hz: 1000.0,
            q: 1.0,
            static_gain_db: 0.0,
            threshold_db: -18.0,
            ratio: 3.0,
            knee_db: 6.0,
            range_db: -6.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            sc_link: 1.0,
            external_sidechain: false,
        }
    }
}

impl BandParams {
    pub fn validate(&self) -> Result<(), MsDynamicEqError> {
        if !self.freq_hz.is_finite() || self.freq_hz < MIN_FREQ_HZ || self.freq_hz > MAX_FREQ_HZ {
            return Err(MsDynamicEqError::InvalidFrequency);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(MsDynamicEqError::InvalidQ);
        }
        if !self.static_gain_db.is_finite()
            || self.static_gain_db < MIN_STATIC_GAIN_DB
            || self.static_gain_db > MAX_STATIC_GAIN_DB
        {
            return Err(MsDynamicEqError::InvalidStaticGainDb);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(MsDynamicEqError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(MsDynamicEqError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(MsDynamicEqError::InvalidKneeDb);
        }
        if !self.range_db.is_finite()
            || self.range_db < MIN_RANGE_DB
            || self.range_db > MAX_RANGE_DB
        {
            return Err(MsDynamicEqError::InvalidRangeDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(MsDynamicEqError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(MsDynamicEqError::InvalidReleaseMs);
        }
        if !self.sc_link.is_finite() || self.sc_link < 0.0 || self.sc_link > 1.0 {
            return Err(MsDynamicEqError::InvalidSidechainLink);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlobalParams {
    pub bypass: bool,
    pub mode: StereoMode,
    pub delta_listen: bool,
    pub mix: f32,
    pub width: f32,
    pub output_gain_db: f32,
}

impl Default for GlobalParams {
    fn default() -> Self {
        Self {
            bypass: false,
            mode: StereoMode::MidSide,
            delta_listen: false,
            mix: 1.0,
            width: 1.0,
            output_gain_db: 0.0,
        }
    }
}

impl GlobalParams {
    pub fn validate(&self) -> Result<(), MsDynamicEqError> {
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(MsDynamicEqError::InvalidMix);
        }
        if !self.width.is_finite() || self.width < MIN_WIDTH || self.width > MAX_WIDTH {
            return Err(MsDynamicEqError::InvalidWidth);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(MsDynamicEqError::InvalidOutputGainDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BandMeter {
    pub primary_detector_db: f32,
    pub secondary_detector_db: f32,
    pub primary_dyn_gain_db: f32,
    pub secondary_dyn_gain_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MsDynamicEqMeter {
    pub input_peak_primary: f32,
    pub input_peak_secondary: f32,
    pub output_peak_left: f32,
    pub output_peak_right: f32,
    pub bands: [BandMeter; MAX_BANDS],
}

#[derive(Debug, Clone, Copy)]
struct SvfState {
    ic1eq: f32,
    ic2eq: f32,
}

impl Default for SvfState {
    fn default() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }
}

impl SvfState {
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32, coeffs: &SvfCoeffs) -> f32 {
        let v3 = input - self.ic2eq;
        let v1 = coeffs.a1 * self.ic1eq + coeffs.a2 * v3;
        let v2 = self.ic2eq + coeffs.a2 * self.ic1eq + coeffs.a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        coeffs.m0 * input + coeffs.m1 * v1 + coeffs.m2 * v2
    }

    #[inline]
    fn process_bandpass(&mut self, input: f32, a1: f32, a2: f32, a3: f32, k: f32) -> f32 {
        let v3 = input - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        k * v1
    }
}

#[derive(Debug, Clone, Copy)]
struct SvfCoeffs {
    a1: f32,
    a2: f32,
    a3: f32,
    m0: f32,
    m1: f32,
    m2: f32,
}

impl SvfCoeffs {
    fn compute(
        shape: FilterShape,
        freq_hz: f32,
        q: f32,
        gain_db: f32,
        sample_rate_hz: f32,
    ) -> Self {
        let max_freq = sample_rate_hz * NYQUIST_RATIO;
        let clamped_freq = clamp_f32(freq_hz, MIN_FREQ_HZ, max_freq);
        let g = tan_f32(PI * clamped_freq / sample_rate_hz);
        let q_safe = max_f32(q, MIN_Q);
        let a = pow10_f32(gain_db * 0.025);

        match shape {
            FilterShape::Bell => {
                let k = 1.0 / (q_safe * a);
                let a1 = 1.0 / (1.0 + g * (g + k));
                let a2 = g * a1;
                let a3 = g * a2;
                let m0 = 1.0;
                let m1 = k * (a * a - 1.0);
                let m2 = 0.0;
                Self {
                    a1,
                    a2,
                    a3,
                    m0,
                    m1,
                    m2,
                }
            }
            FilterShape::LowShelf => {
                let g_eff = g / sqrt_f32(a);
                let k = 1.0 / q_safe;
                let a1 = 1.0 / (1.0 + g_eff * (g_eff + k));
                let a2 = g_eff * a1;
                let a3 = g_eff * a2;
                let m0 = 1.0;
                let m1 = k * (a - 1.0);
                let m2 = a * a - 1.0;
                Self {
                    a1,
                    a2,
                    a3,
                    m0,
                    m1,
                    m2,
                }
            }
            FilterShape::HighShelf => {
                let g_eff = g * sqrt_f32(a);
                let k = 1.0 / q_safe;
                let a1 = 1.0 / (1.0 + g_eff * (g_eff + k));
                let a2 = g_eff * a1;
                let a3 = g_eff * a2;
                let m0 = a * a;
                let m1 = k * (1.0 - a) * a;
                let m2 = 1.0 - a * a;
                Self {
                    a1,
                    a2,
                    a3,
                    m0,
                    m1,
                    m2,
                }
            }
            FilterShape::Tilt => {
                let g_eff = g / sqrt_f32(a);
                let k = 1.0 / q_safe;
                let inv_a = 1.0 / a;
                let a1 = 1.0 / (1.0 + g_eff * (g_eff + k));
                let a2 = g_eff * a1;
                let a3 = g_eff * a2;
                let m0 = inv_a;
                let m1 = k * (a - 1.0) * inv_a;
                let m2 = (a * a - 1.0) * inv_a;
                Self {
                    a1,
                    a2,
                    a3,
                    m0,
                    m1,
                    m2,
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BandRuntime {
    params: BandParams,
    eq_primary: SvfState,
    eq_secondary: SvfState,
    sc_primary: SvfState,
    sc_secondary: SvfState,
    sc_a1: f32,
    sc_a2: f32,
    sc_a3: f32,
    sc_k: f32,
    attack_coeff: f32,
    release_coeff: f32,
    rms_coeff: f32,
    env_primary: f32,
    env_secondary: f32,
    gain_smooth_primary: f32,
    gain_smooth_secondary: f32,
    last_det_primary_db: f32,
    last_det_secondary_db: f32,
}

impl Default for BandRuntime {
    fn default() -> Self {
        Self {
            params: BandParams::default(),
            eq_primary: SvfState::default(),
            eq_secondary: SvfState::default(),
            sc_primary: SvfState::default(),
            sc_secondary: SvfState::default(),
            sc_a1: 0.0,
            sc_a2: 0.0,
            sc_a3: 0.0,
            sc_k: 1.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            rms_coeff: 0.0,
            env_primary: 0.0,
            env_secondary: 0.0,
            gain_smooth_primary: 0.0,
            gain_smooth_secondary: 0.0,
            last_det_primary_db: MIN_DB_FLOOR,
            last_det_secondary_db: MIN_DB_FLOOR,
        }
    }
}

impl BandRuntime {
    fn update_coeffs(&mut self, sample_rate_hz: f32) {
        let max_freq = sample_rate_hz * NYQUIST_RATIO;
        let f = clamp_f32(self.params.freq_hz, MIN_FREQ_HZ, max_freq);
        let q = max_f32(self.params.q, MIN_Q);
        let g = tan_f32(PI * f / sample_rate_hz);
        self.sc_k = 1.0 / q;
        self.sc_a1 = 1.0 / (1.0 + g * (g + self.sc_k));
        self.sc_a2 = g * self.sc_a1;
        self.sc_a3 = g * self.sc_a2;

        self.attack_coeff = time_coeff(self.params.attack_ms, sample_rate_hz);
        self.release_coeff = time_coeff(self.params.release_ms, sample_rate_hz);
        self.rms_coeff = time_coeff(10.0, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.eq_primary.reset();
        self.eq_secondary.reset();
        self.sc_primary.reset();
        self.sc_secondary.reset();
        self.env_primary = 0.0;
        self.env_secondary = 0.0;
        self.gain_smooth_primary = 0.0;
        self.gain_smooth_secondary = 0.0;
        self.last_det_primary_db = MIN_DB_FLOOR;
        self.last_det_secondary_db = MIN_DB_FLOOR;
    }

    fn compute_dynamic_gain_db(&self, detector_db: f32) -> f32 {
        let range_db = self.params.range_db;
        if abs_f32(range_db) < 1.0e-5 {
            return 0.0;
        }
        let over = detector_db - self.params.threshold_db;
        let knee = self.params.knee_db;
        let excess = if knee <= 0.001 {
            max_f32(over, 0.0)
        } else {
            let half = knee * 0.5;
            if over <= -half {
                0.0
            } else if over >= half {
                over
            } else {
                let t = over + half;
                (t * t) / (2.0 * knee)
            }
        };
        let slope = 1.0 - 1.0 / max_f32(self.params.ratio, MIN_RATIO);
        let mag = excess * slope;
        if range_db < 0.0 {
            clamp_f32(-mag, range_db, 0.0)
        } else {
            clamp_f32(mag, 0.0, range_db)
        }
    }

    #[inline]
    fn step_envelope(&mut self, primary_sc: f32, secondary_sc: f32) -> (f32, f32) {
        let bp_p = self
            .sc_primary
            .process_bandpass(primary_sc, self.sc_a1, self.sc_a2, self.sc_a3, self.sc_k);
        let bp_s = self.sc_secondary.process_bandpass(
            secondary_sc,
            self.sc_a1,
            self.sc_a2,
            self.sc_a3,
            self.sc_k,
        );

        let level_p = match self.params.detection {
            DetectionMode::Peak => {
                let a = abs_f32(bp_p);
                let c = if a > self.env_primary {
                    self.attack_coeff
                } else {
                    self.release_coeff
                };
                self.env_primary = flush_denormal(c * self.env_primary + (1.0 - c) * a);
                self.env_primary
            }
            DetectionMode::Rms => {
                let sq = bp_p * bp_p;
                self.env_primary =
                    flush_denormal(self.rms_coeff * self.env_primary + (1.0 - self.rms_coeff) * sq);
                sqrt_f32(self.env_primary)
            }
        };

        let level_s = match self.params.detection {
            DetectionMode::Peak => {
                let a = abs_f32(bp_s);
                let c = if a > self.env_secondary {
                    self.attack_coeff
                } else {
                    self.release_coeff
                };
                self.env_secondary = flush_denormal(c * self.env_secondary + (1.0 - c) * a);
                self.env_secondary
            }
            DetectionMode::Rms => {
                let sq = bp_s * bp_s;
                self.env_secondary = flush_denormal(
                    self.rms_coeff * self.env_secondary + (1.0 - self.rms_coeff) * sq,
                );
                sqrt_f32(self.env_secondary)
            }
        };

        let max_level = max_f32(level_p, level_s);
        let link = self.params.sc_link;
        let det_p = match self.params.target {
            BandTarget::Primary => level_p,
            BandTarget::Secondary => level_s,
            BandTarget::Linked => level_p * (1.0 - link) + max_level * link,
        };
        let det_s = match self.params.target {
            BandTarget::Primary => level_p,
            BandTarget::Secondary => level_s,
            BandTarget::Linked => level_s * (1.0 - link) + max_level * link,
        };

        let det_p_db = lin_to_db(det_p);
        let det_s_db = lin_to_db(det_s);
        self.last_det_primary_db = det_p_db;
        self.last_det_secondary_db = det_s_db;

        let target_p = self.compute_dynamic_gain_db(det_p_db);
        let target_s = self.compute_dynamic_gain_db(det_s_db);

        let c_p = if abs_f32(target_p) > abs_f32(self.gain_smooth_primary) {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let c_s = if abs_f32(target_s) > abs_f32(self.gain_smooth_secondary) {
            self.attack_coeff
        } else {
            self.release_coeff
        };

        self.gain_smooth_primary =
            flush_denormal(c_p * self.gain_smooth_primary + (1.0 - c_p) * target_p);
        self.gain_smooth_secondary =
            flush_denormal(c_s * self.gain_smooth_secondary + (1.0 - c_s) * target_s);

        (self.gain_smooth_primary, self.gain_smooth_secondary)
    }

    fn process_pair(
        &mut self,
        primary: f32,
        secondary: f32,
        sc_primary: f32,
        sc_secondary: f32,
        sample_rate_hz: f32,
    ) -> (f32, f32) {
        let (dyn_p, dyn_s) = self.step_envelope(sc_primary, sc_secondary);

        let out_p = match self.params.target {
            BandTarget::Primary | BandTarget::Linked => {
                let total_gain = clamp_f32(
                    self.params.static_gain_db + dyn_p,
                    MIN_STATIC_GAIN_DB + MIN_RANGE_DB,
                    MAX_STATIC_GAIN_DB + MAX_RANGE_DB,
                );
                let coeffs = SvfCoeffs::compute(
                    self.params.shape,
                    self.params.freq_hz,
                    self.params.q,
                    total_gain,
                    sample_rate_hz,
                );
                self.eq_primary.process(primary, &coeffs)
            }
            BandTarget::Secondary => primary,
        };

        let out_s = match self.params.target {
            BandTarget::Secondary | BandTarget::Linked => {
                let total_gain = clamp_f32(
                    self.params.static_gain_db + dyn_s,
                    MIN_STATIC_GAIN_DB + MIN_RANGE_DB,
                    MAX_STATIC_GAIN_DB + MAX_RANGE_DB,
                );
                let coeffs = SvfCoeffs::compute(
                    self.params.shape,
                    self.params.freq_hz,
                    self.params.q,
                    total_gain,
                    sample_rate_hz,
                );
                self.eq_secondary.process(secondary, &coeffs)
            }
            BandTarget::Primary => secondary,
        };

        (out_p, out_s)
    }

    fn meter(&self) -> BandMeter {
        BandMeter {
            primary_detector_db: self.last_det_primary_db,
            secondary_detector_db: self.last_det_secondary_db,
            primary_dyn_gain_db: self.gain_smooth_primary,
            secondary_dyn_gain_db: self.gain_smooth_secondary,
        }
    }
}

pub struct MsDynamicEq {
    sample_rate_hz: f32,
    global: GlobalParams,
    bands: [BandRuntime; MAX_BANDS],
    meter: MsDynamicEqMeter,
}

impl MsDynamicEq {
    pub fn new(sample_rate_hz: f32) -> Result<Self, MsDynamicEqError> {
        validate_sample_rate(sample_rate_hz)?;
        let mut engine = Self {
            sample_rate_hz,
            global: GlobalParams::default(),
            bands: [BandRuntime::default(); MAX_BANDS],
            meter: MsDynamicEqMeter::default(),
        };
        let default_freqs = [80.0, 200.0, 500.0, 1200.0, 3000.0, 6000.0, 10000.0, 16000.0];
        let mut idx = 0;
        while idx < MAX_BANDS {
            engine.bands[idx].params.freq_hz = default_freqs[idx];
            engine.bands[idx].update_coeffs(sample_rate_hz);
            idx += 1;
        }
        Ok(engine)
    }

    pub fn band_count(&self) -> usize {
        MAX_BANDS
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), MsDynamicEqError> {
        validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        let mut idx = 0;
        while idx < MAX_BANDS {
            self.bands[idx].update_coeffs(sample_rate_hz);
            idx += 1;
        }
        Ok(())
    }

    pub fn global_params(&self) -> GlobalParams {
        self.global
    }

    pub fn set_global_params(&mut self, params: GlobalParams) -> Result<(), MsDynamicEqError> {
        params.validate()?;
        self.global = params;
        Ok(())
    }

    pub fn band_params(&self, index: usize) -> Result<BandParams, MsDynamicEqError> {
        if index >= MAX_BANDS {
            return Err(MsDynamicEqError::InvalidBandIndex);
        }
        Ok(self.bands[index].params)
    }

    pub fn set_band_params(
        &mut self,
        index: usize,
        params: BandParams,
    ) -> Result<(), MsDynamicEqError> {
        if index >= MAX_BANDS {
            return Err(MsDynamicEqError::InvalidBandIndex);
        }
        params.validate()?;
        self.bands[index].params = params;
        self.bands[index].update_coeffs(self.sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut idx = 0;
        while idx < MAX_BANDS {
            self.bands[idx].reset();
            idx += 1;
        }
        self.meter = MsDynamicEqMeter::default();
    }

    pub fn reset_meters(&mut self) {
        self.meter.input_peak_primary = 0.0;
        self.meter.input_peak_secondary = 0.0;
        self.meter.output_peak_left = 0.0;
        self.meter.output_peak_right = 0.0;
    }

    pub fn meter(&self) -> MsDynamicEqMeter {
        let mut snapshot = self.meter;
        let mut idx = 0;
        while idx < MAX_BANDS {
            snapshot.bands[idx] = self.bands[idx].meter();
            idx += 1;
        }
        snapshot
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.process_frame_with_sc(left, right, left, right)
    }

    pub fn process_frame_with_sc(
        &mut self,
        left: f32,
        right: f32,
        sc_left: f32,
        sc_right: f32,
    ) -> (f32, f32) {
        let safe_l = sanitize(left);
        let safe_r = sanitize(right);
        let safe_sc_l = sanitize(sc_left);
        let safe_sc_r = sanitize(sc_right);

        if self.global.bypass {
            self.meter.output_peak_left = max_f32(self.meter.output_peak_left, abs_f32(safe_l));
            self.meter.output_peak_right = max_f32(self.meter.output_peak_right, abs_f32(safe_r));
            return (safe_l, safe_r);
        }

        let (mut p, mut s, sc_p, sc_s) = match self.global.mode {
            StereoMode::MidSide => {
                let (m, sd) = ms_encode(safe_l, safe_r);
                let (scm, scsd) = ms_encode(safe_sc_l, safe_sc_r);
                (m, sd, scm, scsd)
            }
            StereoMode::Stereo => (safe_l, safe_r, safe_sc_l, safe_sc_r),
        };

        self.meter.input_peak_primary = max_f32(self.meter.input_peak_primary, abs_f32(p));
        self.meter.input_peak_secondary = max_f32(self.meter.input_peak_secondary, abs_f32(s));

        let mut any_solo = false;
        let mut idx = 0;
        while idx < MAX_BANDS {
            if self.bands[idx].params.enabled && self.bands[idx].params.solo {
                any_solo = true;
                break;
            }
            idx += 1;
        }

        let p_in = p;
        let s_in = s;
        idx = 0;
        while idx < MAX_BANDS {
            let active =
                self.bands[idx].params.enabled && (!any_solo || self.bands[idx].params.solo);
            if active {
                let (det_p, det_s) = if self.bands[idx].params.external_sidechain {
                    (sc_p, sc_s)
                } else {
                    (p, s)
                };
                let (np, ns) =
                    self.bands[idx].process_pair(p, s, det_p, det_s, self.sample_rate_hz);
                p = np;
                s = ns;
            }
            idx += 1;
        }

        let (proc_p, proc_s) = if self.global.delta_listen {
            (p - p_in, s - s_in)
        } else {
            (p, s)
        };

        let (wet_l, wet_r) = match self.global.mode {
            StereoMode::MidSide => ms_decode(proc_p, proc_s * self.global.width),
            StereoMode::Stereo => {
                let (m, sd) = ms_encode(proc_p, proc_s);
                ms_decode(m, sd * self.global.width)
            }
        };

        let mix = self.global.mix;
        let out_gain = db_to_lin(self.global.output_gain_db);
        let out_l = flush_denormal((safe_l * (1.0 - mix) + wet_l * mix) * out_gain);
        let out_r = flush_denormal((safe_r * (1.0 - mix) + wet_r * mix) * out_gain);

        self.meter.output_peak_left = max_f32(self.meter.output_peak_left, abs_f32(out_l));
        self.meter.output_peak_right = max_f32(self.meter.output_peak_right, abs_f32(out_r));

        (out_l, out_r)
    }

    pub fn process_frame_checked(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), MsDynamicEqError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(MsDynamicEqError::InvalidChannelPair);
        }
        Ok(self.process_frame(left, right))
    }

    pub fn process_planar(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), MsDynamicEqError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(MsDynamicEqError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            let (ol, or) = self.process_frame(in_left[idx], in_right[idx]);
            out_left[idx] = ol;
            out_right[idx] = or;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_planar_with_sc(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        sc_left: &[f32],
        sc_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), MsDynamicEqError> {
        let len = in_left.len();
        if in_right.len() != len
            || sc_left.len() != len
            || sc_right.len() != len
            || out_left.len() != len
            || out_right.len() != len
        {
            return Err(MsDynamicEqError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            let (ol, or) = self.process_frame_with_sc(
                in_left[idx],
                in_right[idx],
                sc_left[idx],
                sc_right[idx],
            );
            out_left[idx] = ol;
            out_right[idx] = or;
            idx += 1;
        }
        Ok(())
    }

    pub fn magnitude_response_db(&self, target: BandTarget, freq_hz: f32) -> f32 {
        let f = clamp_f32(freq_hz, MIN_FREQ_HZ, self.sample_rate_hz * NYQUIST_RATIO);
        let w = TAU * f / self.sample_rate_hz;
        let cos_w = cos_f32(w);
        let sin_w = sin_f32(w);
        let mut total_db = 0.0;
        let mut idx = 0;
        while idx < MAX_BANDS {
            let band = &self.bands[idx];
            if !band.params.enabled {
                idx += 1;
                continue;
            }
            let applies = match (band.params.target, target) {
                (BandTarget::Linked, _) => true,
                (BandTarget::Primary, BandTarget::Primary) => true,
                (BandTarget::Secondary, BandTarget::Secondary) => true,
                (BandTarget::Primary, BandTarget::Linked) => true,
                (BandTarget::Secondary, BandTarget::Linked) => true,
                _ => false,
            };
            if applies {
                let dyn_db = match target {
                    BandTarget::Secondary => band.gain_smooth_secondary,
                    _ => band.gain_smooth_primary,
                };
                let gain_db = clamp_f32(
                    band.params.static_gain_db + dyn_db,
                    MIN_STATIC_GAIN_DB + MIN_RANGE_DB,
                    MAX_STATIC_GAIN_DB + MAX_RANGE_DB,
                );
                let coeffs = SvfCoeffs::compute(
                    band.params.shape,
                    band.params.freq_hz,
                    band.params.q,
                    gain_db,
                    self.sample_rate_hz,
                );
                total_db += svf_magnitude_db(&coeffs, cos_w, sin_w);
            }
            idx += 1;
        }
        total_db + self.global.output_gain_db
    }
}

pub fn ms_encode(left: f32, right: f32) -> (f32, f32) {
    (0.5 * (left + right), 0.5 * (left - right))
}

pub fn ms_decode(mid: f32, side: f32) -> (f32, f32) {
    (mid + side, mid - side)
}

pub fn db_to_lin(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    pow10_f32(clamp_f32(db, MIN_DB_FLOOR, 48.0) * 0.05)
}

pub fn lin_to_db(lin: f32) -> f32 {
    let v = abs_f32(lin);
    if !v.is_finite() || v <= 1.0e-6 {
        return MIN_DB_FLOOR;
    }
    max_f32(20.0 * log10_f32(v), MIN_DB_FLOOR)
}

fn svf_magnitude_db(coeffs: &SvfCoeffs, cos_w: f32, sin_w: f32) -> f32 {
    let denom_r = 1.0 + cos_w;
    let denom_i = sin_w;
    let denom_sq = max_f32(denom_r * denom_r + denom_i * denom_i, 1.0e-12);
    let zr = (sin_w * sin_w) / denom_sq;
    let zi = sin_w / max_f32(1.0 + cos_w, 1.0e-6);
    let _ = zr;
    let sr = 0.0;
    let si = zi;
    let g = if abs_f32(coeffs.a2) < 1.0e-9 {
        0.0
    } else {
        coeffs.a2 / max_f32(coeffs.a1, 1.0e-9)
    };
    let k = if abs_f32(coeffs.a2) < 1.0e-9 {
        1.0
    } else {
        (1.0 / max_f32(coeffs.a1, 1.0e-9) - 1.0) / max_f32(g, 1.0e-9) - g
    };
    let sr_n = sr;
    let si_n = si / max_f32(g, 1.0e-6);
    let d_r = 1.0 - si_n * si_n + k * sr_n;
    let d_i = k * si_n;
    let d_sq = max_f32(d_r * d_r + d_i * d_i, 1.0e-12);
    let n_r = (coeffs.m0 + coeffs.m2) - coeffs.m0 * si_n * si_n + coeffs.m1 * sr_n;
    let n_i = (coeffs.m0 * k + coeffs.m1) * si_n;
    let mag_sq = max_f32((n_r * n_r + n_i * n_i) / d_sq, 1.0e-12);
    10.0 * log10_f32(mag_sq)
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), MsDynamicEqError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(MsDynamicEqError::InvalidSampleRate);
    }
    Ok(())
}

#[inline]
fn sanitize(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

#[inline]
fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[inline]
fn time_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if time_ms <= 0.0 {
        return 0.0;
    }
    let samples = max_f32(time_ms * 0.001 * sample_rate_hz, 1.0);
    exp_f32(-1.0 / samples)
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

#[inline]
fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    min_f32(max_f32(x, lo), hi)
}

#[inline]
fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

fn sin_f32(x: f32) -> f32 {
    let k = floor_f32((x + PI) / TAU);
    let mut r = x - k * TAU;
    if r > HALF_PI {
        r = PI - r;
    } else if r < -HALF_PI {
        r = -PI - r;
    }
    let r2 = r * r;
    r * (1.0 + r2 * (-1.0 / 6.0 + r2 * (1.0 / 120.0 + r2 * (-1.0 / 5040.0))))
}

fn cos_f32(x: f32) -> f32 {
    sin_f32(x + HALF_PI)
}

fn tan_f32(x: f32) -> f32 {
    let c = cos_f32(x);
    if abs_f32(c) < 1.0e-6 {
        return if x >= 0.0 { 1.0e6 } else { -1.0e6 };
    }
    sin_f32(x) / c
}

fn exp_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -80.0, 80.0);
    let k_f = floor_f32(clamped * INV_LN_2 + 0.5);
    let k = k_f as i32;
    let r = clamped - k_f * LN_2;
    let p = 1.0 + r * (1.0 + r * (0.5 + r * (1.0 / 6.0 + r * (1.0 / 24.0 + r * (1.0 / 120.0)))));
    let exp_bits = ((k + 127).clamp(1, 254) as u32) << 23;
    p * f32::from_bits(exp_bits)
}

fn ln_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return -80.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) as i32) - 127;
    let mant = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    let (m, e) = if mant > 1.414_213_5 {
        (mant * 0.5, exp + 1)
    } else {
        (mant, exp)
    };
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let ln_m = 2.0 * y * (1.0 + y2 * (1.0 / 3.0 + y2 * (1.0 / 5.0 + y2 * (1.0 / 7.0))));
    ln_m + (e as f32) * LN_2
}

fn log10_f32(x: f32) -> f32 {
    ln_f32(x) * INV_LN_10
}

fn pow10_f32(x: f32) -> f32 {
    exp_f32(x * LN_10)
}
