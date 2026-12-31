#[cfg(test)]
mod tests;

pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;

pub const DEFAULT_FREQUENCY_HZ: f32 = 6_500.0;
pub const MIN_FREQUENCY_HZ: f32 = 1_000.0;
pub const MAX_FREQUENCY_HZ: f32 = 16_000.0;
pub const MAX_NYQUIST_RATIO: f32 = 0.45;

pub const DEFAULT_Q_FACTOR: f32 = 1.8;
pub const MIN_Q_FACTOR: f32 = 0.5;
pub const MAX_Q_FACTOR: f32 = 12.0;

pub const DEFAULT_THRESHOLD_DB: f32 = -20.0;
pub const MIN_THRESHOLD_DB: f32 = -60.0;
pub const MAX_THRESHOLD_DB: f32 = 0.0;

pub const DEFAULT_RATIO: f32 = 4.0;
pub const MIN_RATIO: f32 = 1.0;
pub const MAX_RATIO: f32 = 20.0;

pub const DEFAULT_MAX_REDUCTION_DB: f32 = 12.0;
pub const MIN_MAX_REDUCTION_DB: f32 = 0.0;
pub const MAX_MAX_REDUCTION_DB: f32 = 36.0;

pub const DEFAULT_KNEE_DB: f32 = 3.0;
pub const MIN_KNEE_DB: f32 = 0.0;
pub const MAX_KNEE_DB: f32 = 12.0;

pub const DEFAULT_ATTACK_MS: f32 = 1.5;
pub const MIN_ATTACK_MS: f32 = 0.1;
pub const MAX_ATTACK_MS: f32 = 50.0;

pub const DEFAULT_RELEASE_MS: f32 = 45.0;
pub const MIN_RELEASE_MS: f32 = 5.0;
pub const MAX_RELEASE_MS: f32 = 500.0;

pub const DEFAULT_BYPASS_SMOOTHING_MS: f32 = 5.0;
pub const MIN_BYPASS_SMOOTHING_MS: f32 = 0.5;
pub const MAX_BYPASS_SMOOTHING_MS: f32 = 50.0;

pub const MIN_LINEAR_LEVEL: f32 = 1.0e-7;
pub const FLOOR_DB: f32 = -140.0;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-24;

const PI: f32 = core::f32::consts::PI;
const LN2: f32 = core::f32::consts::LN_2;
const INV_LN2: f32 = core::f32::consts::LOG2_E;
const LN10: f32 = core::f32::consts::LN_10;
const LOG10_E: f32 = core::f32::consts::LOG10_E;
const LN10_OVER_20: f32 = LN10 / 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeEsserMode {
    SplitBand,
    WideBand,
}

impl DeEsserMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SplitBand => "分频衰减",
            Self::WideBand => "宽带衰减",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

impl DetectorMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Peak => "峰值检测",
            Self::Rms => "均方根检测",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeEsserError {
    InvalidSampleRate,
    InvalidFrequency,
    FrequencyExceedsNyquistLimit,
    InvalidQFactor,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidMaxReductionDb,
    InvalidKneeDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidBypassSmoothingMs,
    BufferLengthMismatch,
}

impl DeEsserError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围（需在 8000 至 384000 赫兹之间）",
            Self::InvalidFrequency => "中心频率超出允许范围（需在 1000 至 16000 赫兹之间）",
            Self::FrequencyExceedsNyquistLimit => "中心频率超过奈奎斯特安全上限",
            Self::InvalidQFactor => "带通品质因数超出允许范围（需在 0.5 至 12.0 之间）",
            Self::InvalidThresholdDb => "门限电平超出允许范围（需在 -60.0 至 0.0 分贝之间）",
            Self::InvalidRatio => "压缩比率超出允许范围（需在 1.0 至 20.0 之间）",
            Self::InvalidMaxReductionDb => "最大衰减深度超出允许范围（需在 0.0 至 36.0 分贝之间）",
            Self::InvalidKneeDb => "软拐点宽度超出允许范围（需在 0.0 至 12.0 分贝之间）",
            Self::InvalidAttackMs => "起音时间超出允许范围（需在 0.1 至 50.0 毫秒之间）",
            Self::InvalidReleaseMs => "释放时间超出允许范围（需在 5.0 至 500.0 毫秒之间）",
            Self::InvalidBypassSmoothingMs => {
                "旁通平滑时间超出允许范围（需在 0.5 至 50.0 毫秒之间）"
            }
            Self::BufferLengthMismatch => "左右声道或侧链缓冲区长度不一致",
        }
    }
}

impl core::fmt::Display for DeEsserError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for DeEsserError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeEsserConfig {
    pub sample_rate_hz: f32,
    pub frequency_hz: f32,
    pub q_factor: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub max_reduction_db: f32,
    pub knee_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub bypass_smoothing_ms: f32,
    pub mode: DeEsserMode,
    pub detector_mode: DetectorMode,
    pub listen_mode: bool,
    pub bypassed: bool,
}

impl Default for DeEsserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            frequency_hz: DEFAULT_FREQUENCY_HZ,
            q_factor: DEFAULT_Q_FACTOR,
            threshold_db: DEFAULT_THRESHOLD_DB,
            ratio: DEFAULT_RATIO,
            max_reduction_db: DEFAULT_MAX_REDUCTION_DB,
            knee_db: DEFAULT_KNEE_DB,
            attack_ms: DEFAULT_ATTACK_MS,
            release_ms: DEFAULT_RELEASE_MS,
            bypass_smoothing_ms: DEFAULT_BYPASS_SMOOTHING_MS,
            mode: DeEsserMode::SplitBand,
            detector_mode: DetectorMode::Rms,
            listen_mode: false,
            bypassed: false,
        }
    }
}

impl DeEsserConfig {
    pub fn validate(&self) -> Result<(), DeEsserError> {
        if !in_finite_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(DeEsserError::InvalidSampleRate);
        }
        if !in_finite_range(self.frequency_hz, MIN_FREQUENCY_HZ, MAX_FREQUENCY_HZ) {
            return Err(DeEsserError::InvalidFrequency);
        }
        if self.frequency_hz > self.sample_rate_hz * MAX_NYQUIST_RATIO {
            return Err(DeEsserError::FrequencyExceedsNyquistLimit);
        }
        if !in_finite_range(self.q_factor, MIN_Q_FACTOR, MAX_Q_FACTOR) {
            return Err(DeEsserError::InvalidQFactor);
        }
        if !in_finite_range(self.threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(DeEsserError::InvalidThresholdDb);
        }
        if !in_finite_range(self.ratio, MIN_RATIO, MAX_RATIO) {
            return Err(DeEsserError::InvalidRatio);
        }
        if !in_finite_range(
            self.max_reduction_db,
            MIN_MAX_REDUCTION_DB,
            MAX_MAX_REDUCTION_DB,
        ) {
            return Err(DeEsserError::InvalidMaxReductionDb);
        }
        if !in_finite_range(self.knee_db, MIN_KNEE_DB, MAX_KNEE_DB) {
            return Err(DeEsserError::InvalidKneeDb);
        }
        if !in_finite_range(self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(DeEsserError::InvalidAttackMs);
        }
        if !in_finite_range(self.release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS) {
            return Err(DeEsserError::InvalidReleaseMs);
        }
        if !in_finite_range(
            self.bypass_smoothing_ms,
            MIN_BYPASS_SMOOTHING_MS,
            MAX_BYPASS_SMOOTHING_MS,
        ) {
            return Err(DeEsserError::InvalidBypassSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SanitizeStats {
    pub nan_count: u64,
    pub inf_count: u64,
    pub subnormal_count: u64,
}

impl SanitizeStats {
    pub const fn total_count(&self) -> u64 {
        self.nan_count
            .saturating_add(self.inf_count)
            .saturating_add(self.subnormal_count)
    }

    pub fn reset(&mut self) {
        self.nan_count = 0;
        self.inf_count = 0;
        self.subnormal_count = 0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeEsserTelemetry {
    pub current_gain_reduction_db: f32,
    pub peak_gain_reduction_db: f32,
    pub detector_level_db: f32,
    pub bypass_mix: f32,
    pub processed_frames: u64,
    pub sanitize_stats: SanitizeStats,
}

#[derive(Clone, Copy, Debug)]
struct SvFilterCoeffs {
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl SvFilterCoeffs {
    fn from_params(sample_rate_hz: f32, frequency_hz: f32, q_factor: f32) -> Self {
        let clamped_freq = frequency_hz.clamp(MIN_FREQUENCY_HZ, sample_rate_hz * MAX_NYQUIST_RATIO);
        let g = tan_f32(PI * clamped_freq / sample_rate_hz);
        let k = 1.0 / q_factor.max(MIN_Q_FACTOR);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        Self { k, a1, a2, a3 }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct SvFilterState {
    ic1eq: f32,
    ic2eq: f32,
}

impl SvFilterState {
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    fn process_bandpass_unity(&mut self, input: f32, coeffs: SvFilterCoeffs) -> f32 {
        let v3 = input - self.ic2eq;
        let v1 = coeffs.a1 * self.ic1eq + coeffs.a2 * v3;
        let v2 = self.ic2eq + coeffs.a2 * self.ic1eq + coeffs.a3 * v3;
        let next_ic1 = 2.0 * v1 - self.ic1eq;
        let next_ic2 = 2.0 * v2 - self.ic2eq;
        self.ic1eq = flush_state_sample(next_ic1);
        self.ic2eq = flush_state_sample(next_ic2);
        flush_state_sample(coeffs.k * v1)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DeEsserSibilanceDsp {
    config: DeEsserConfig,
    coeffs: SvFilterCoeffs,
    attack_coeff: f32,
    release_coeff: f32,
    rms_coeff: f32,
    bypass_step: f32,
    sc_left: SvFilterState,
    sc_right: SvFilterState,
    split_left: SvFilterState,
    split_right: SvFilterState,
    detector_env: f32,
    gain_reduction_db: f32,
    peak_gain_reduction_db: f32,
    bypass_mix: f32,
    processed_frames: u64,
    sanitize_stats: SanitizeStats,
}

impl DeEsserSibilanceDsp {
    pub fn new(config: DeEsserConfig) -> Result<Self, DeEsserError> {
        config.validate()?;
        let coeffs = SvFilterCoeffs::from_params(
            config.sample_rate_hz,
            config.frequency_hz,
            config.q_factor,
        );
        let attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        let release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        let rms_coeff = time_ms_to_coeff(5.0, config.sample_rate_hz);
        let bypass_frames = (config.bypass_smoothing_ms * 0.001 * config.sample_rate_hz).max(1.0);
        let bypass_step = 1.0 / bypass_frames;
        let bypass_mix = if config.bypassed { 1.0 } else { 0.0 };

        Ok(Self {
            config,
            coeffs,
            attack_coeff,
            release_coeff,
            rms_coeff,
            bypass_step,
            sc_left: SvFilterState::default(),
            sc_right: SvFilterState::default(),
            split_left: SvFilterState::default(),
            split_right: SvFilterState::default(),
            detector_env: 0.0,
            gain_reduction_db: 0.0,
            peak_gain_reduction_db: 0.0,
            bypass_mix,
            processed_frames: 0,
            sanitize_stats: SanitizeStats::default(),
        })
    }

    pub const fn config(&self) -> DeEsserConfig {
        self.config
    }

    pub fn update_config(&mut self, config: DeEsserConfig) -> Result<(), DeEsserError> {
        config.validate()?;
        self.config = config;
        self.coeffs = SvFilterCoeffs::from_params(
            config.sample_rate_hz,
            config.frequency_hz,
            config.q_factor,
        );
        self.attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        self.rms_coeff = time_ms_to_coeff(5.0, config.sample_rate_hz);
        let bypass_frames = (config.bypass_smoothing_ms * 0.001 * config.sample_rate_hz).max(1.0);
        self.bypass_step = 1.0 / bypass_frames;
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    pub fn set_listen_mode(&mut self, listen_mode: bool) {
        self.config.listen_mode = listen_mode;
    }

    pub fn set_mode(&mut self, mode: DeEsserMode) {
        self.config.mode = mode;
    }

    pub fn reset(&mut self) {
        self.sc_left.reset();
        self.sc_right.reset();
        self.split_left.reset();
        self.split_right.reset();
        self.detector_env = 0.0;
        self.gain_reduction_db = 0.0;
        self.peak_gain_reduction_db = 0.0;
        self.bypass_mix = if self.config.bypassed { 1.0 } else { 0.0 };
        self.processed_frames = 0;
        self.sanitize_stats.reset();
    }

    pub fn reset_peak_hold(&mut self) {
        self.peak_gain_reduction_db = self.gain_reduction_db;
    }

    pub fn telemetry(&self) -> DeEsserTelemetry {
        DeEsserTelemetry {
            current_gain_reduction_db: self.gain_reduction_db,
            peak_gain_reduction_db: self.peak_gain_reduction_db,
            detector_level_db: linear_to_db(self.detector_level_linear()),
            bypass_mix: self.bypass_mix,
            processed_frames: self.processed_frames,
            sanitize_stats: self.sanitize_stats,
        }
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.process_sample_with_sidechain(input, input)
    }

    pub fn process_sample_with_sidechain(&mut self, input: f32, sidechain: f32) -> f32 {
        let dry = sanitize_sample(input, &mut self.sanitize_stats);
        let sc_in = sanitize_sample(sidechain, &mut self.sanitize_stats);
        let sc_band = self.sc_left.process_bandpass_unity(sc_in, self.coeffs);
        let target_gr_db = self.update_detector_and_gr(sc_band.abs());
        let gain_lin = db_to_linear(-target_gr_db);

        let wet = if self.config.listen_mode {
            sc_band
        } else {
            match self.config.mode {
                DeEsserMode::SplitBand => {
                    let sib_band = self.split_left.process_bandpass_unity(dry, self.coeffs);
                    dry - sib_band * (1.0 - gain_lin)
                }
                DeEsserMode::WideBand => dry * gain_lin,
            }
        };

        let mix = self.advance_bypass_mix();
        let out = wet * (1.0 - mix) + dry * mix;
        self.processed_frames = self.processed_frames.saturating_add(1);
        sanitize_sample(out, &mut self.sanitize_stats)
    }

    pub fn process_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.process_stereo_with_sidechain(left, right, left, right)
    }

    pub fn process_stereo_with_sidechain(
        &mut self,
        left: f32,
        right: f32,
        sc_left_in: f32,
        sc_right_in: f32,
    ) -> (f32, f32) {
        let dry_l = sanitize_sample(left, &mut self.sanitize_stats);
        let dry_r = sanitize_sample(right, &mut self.sanitize_stats);
        let sc_l_in = sanitize_sample(sc_left_in, &mut self.sanitize_stats);
        let sc_r_in = sanitize_sample(sc_right_in, &mut self.sanitize_stats);

        let sc_band_l = self.sc_left.process_bandpass_unity(sc_l_in, self.coeffs);
        let sc_band_r = self.sc_right.process_bandpass_unity(sc_r_in, self.coeffs);
        let linked_abs = sc_band_l.abs().max(sc_band_r.abs());
        let target_gr_db = self.update_detector_and_gr(linked_abs);
        let gain_lin = db_to_linear(-target_gr_db);

        let (wet_l, wet_r) = if self.config.listen_mode {
            (sc_band_l, sc_band_r)
        } else {
            match self.config.mode {
                DeEsserMode::SplitBand => {
                    let sib_l = self.split_left.process_bandpass_unity(dry_l, self.coeffs);
                    let sib_r = self.split_right.process_bandpass_unity(dry_r, self.coeffs);
                    let scale = 1.0 - gain_lin;
                    (dry_l - sib_l * scale, dry_r - sib_r * scale)
                }
                DeEsserMode::WideBand => (dry_l * gain_lin, dry_r * gain_lin),
            }
        };

        let mix = self.advance_bypass_mix();
        let wet_mix = 1.0 - mix;
        let out_l = wet_l * wet_mix + dry_l * mix;
        let out_r = wet_r * wet_mix + dry_r * mix;
        self.processed_frames = self.processed_frames.saturating_add(1);
        (
            sanitize_sample(out_l, &mut self.sanitize_stats),
            sanitize_sample(out_r, &mut self.sanitize_stats),
        )
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DeEsserError> {
        if left.len() != right.len() {
            return Err(DeEsserError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_stereo_sidechain_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        sc_left: &[f32],
        sc_right: &[f32],
    ) -> Result<(), DeEsserError> {
        if left.len() != right.len() || left.len() != sc_left.len() || left.len() != sc_right.len()
        {
            return Err(DeEsserError::BufferLengthMismatch);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_stereo_with_sidechain(
                left[idx],
                right[idx],
                sc_left[idx],
                sc_right[idx],
            );
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(())
    }

    fn detector_level_linear(&self) -> f32 {
        match self.config.detector_mode {
            DetectorMode::Peak => self.detector_env.max(0.0),
            DetectorMode::Rms => sqrt_f32(self.detector_env.max(0.0)),
        }
    }

    fn update_detector_and_gr(&mut self, abs_sample: f32) -> f32 {
        match self.config.detector_mode {
            DetectorMode::Peak => {
                if abs_sample > self.detector_env {
                    self.detector_env = abs_sample;
                } else {
                    self.detector_env = flush_state_sample(
                        self.release_coeff * self.detector_env
                            + (1.0 - self.release_coeff) * abs_sample,
                    );
                }
            }
            DetectorMode::Rms => {
                let sq = abs_sample * abs_sample;
                let next = self.rms_coeff * self.detector_env + (1.0 - self.rms_coeff) * sq;
                self.detector_env = flush_state_sample(next.max(0.0));
            }
        }

        let level_db = linear_to_db(self.detector_level_linear());
        let raw_gr_db = compute_gain_reduction_db(
            level_db,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
            self.config.max_reduction_db,
        );

        let coeff = if raw_gr_db > self.gain_reduction_db {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let smoothed_gr = coeff * self.gain_reduction_db + (1.0 - coeff) * raw_gr_db;
        self.gain_reduction_db =
            flush_state_sample(smoothed_gr.clamp(0.0, self.config.max_reduction_db));
        if self.gain_reduction_db > self.peak_gain_reduction_db {
            self.peak_gain_reduction_db = self.gain_reduction_db;
        }
        self.gain_reduction_db
    }

    fn advance_bypass_mix(&mut self) -> f32 {
        let target = if self.config.bypassed { 1.0 } else { 0.0 };
        if self.bypass_mix < target {
            self.bypass_mix = (self.bypass_mix + self.bypass_step).min(target);
        } else if self.bypass_mix > target {
            self.bypass_mix = (self.bypass_mix - self.bypass_step).max(target);
        }
        self.bypass_mix
    }
}

pub fn compute_gain_reduction_db(
    level_db: f32,
    threshold_db: f32,
    ratio: f32,
    knee_db: f32,
    max_reduction_db: f32,
) -> f32 {
    if !level_db.is_finite() || max_reduction_db <= 0.0 || ratio <= 1.0 {
        return 0.0;
    }
    let slope = 1.0 - 1.0 / ratio;
    let overshoot = level_db - threshold_db;
    let reduction = if knee_db <= 0.0 {
        if overshoot <= 0.0 {
            0.0
        } else {
            overshoot * slope
        }
    } else {
        let half_knee = 0.5 * knee_db;
        if overshoot <= -half_knee {
            0.0
        } else if overshoot < half_knee {
            let delta = overshoot + half_knee;
            (delta * delta) / (2.0 * knee_db) * slope
        } else {
            overshoot * slope
        }
    };
    reduction.clamp(0.0, max_reduction_db)
}

pub fn sanitize_sample(sample: f32, stats: &mut SanitizeStats) -> f32 {
    if sample.is_nan() {
        stats.nan_count = stats.nan_count.saturating_add(1);
        0.0
    } else if sample.is_infinite() {
        stats.inf_count = stats.inf_count.saturating_add(1);
        0.0
    } else if sample.is_subnormal() {
        stats.subnormal_count = stats.subnormal_count.saturating_add(1);
        0.0
    } else if sample.abs() < DENORMAL_FLUSH_THRESHOLD && sample != 0.0 {
        stats.subnormal_count = stats.subnormal_count.saturating_add(1);
        0.0
    } else {
        sample
    }
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() || db <= FLOOR_DB {
        return 0.0;
    }
    let linear = exp_f32(db * LN10_OVER_20);
    if linear.is_finite() && linear >= DENORMAL_FLUSH_THRESHOLD {
        linear
    } else {
        0.0
    }
}

pub fn linear_to_db(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= MIN_LINEAR_LEVEL {
        return FLOOR_DB;
    }
    (20.0 * log10_f32(linear)).max(FLOOR_DB)
}

fn flush_state_sample(value: f32) -> f32 {
    if !value.is_finite() || value.is_subnormal() || value.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn in_finite_range(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && value >= min && value <= max
}

fn time_ms_to_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let time_sec = (time_ms * 0.001).max(1.0e-5);
    exp_f32(-1.0 / (time_sec * sample_rate_hz)).clamp(0.0, 0.999_999)
}

fn exp_f32(x: f32) -> f32 {
    if x <= -87.0 {
        return 0.0;
    }
    if x >= 88.0 {
        return f32::MAX;
    }
    let k_float = x * INV_LN2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = x - (k as f32) * LN2;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * (0.5 + r * (1.0 / 6.0 + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0)))));
    ldexp_f32(poly, k)
}

fn ldexp_f32(value: f32, exp: i32) -> f32 {
    let mut result = value;
    let mut remaining = exp;
    while remaining > 0 {
        let step = remaining.min(30);
        let scale = (1u32 << (step as u32)) as f32;
        result *= scale;
        remaining -= step;
    }
    while remaining < 0 {
        let step = (-remaining).min(30);
        let scale = 1.0 / ((1u32 << (step as u32)) as f32);
        result *= scale;
        remaining += step;
    }
    result
}

fn ln_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return FLOOR_DB;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 23) & 0xff) as i32) - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let mut m = f32::from_bits(mant_bits);
    let mut k = exp;
    if m > core::f32::consts::SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let series =
        y * (1.0 + y2 * (1.0 / 3.0 + y2 * (1.0 / 5.0 + y2 * (1.0 / 7.0 + y2 * (1.0 / 9.0)))));
    (k as f32) * LN2 + 2.0 * series
}

fn log10_f32(x: f32) -> f32 {
    ln_f32(x) * LOG10_E
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + 0x1fc0_0000;
    let mut est = f32::from_bits(guess_bits);
    for _ in 0..4 {
        est = 0.5 * (est + x / est);
    }
    est
}

fn sin_cos_small(x: f32) -> (f32, f32) {
    let x2 = x * x;
    let sin_val = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0)))));
    let cos_val =
        1.0 + x2 * (-0.5 + x2 * (1.0 / 24.0 + x2 * (-1.0 / 720.0 + x2 * (1.0 / 40_320.0))));
    (sin_val, cos_val)
}

fn tan_f32(x: f32) -> f32 {
    let quarter_pi = core::f32::consts::FRAC_PI_4;
    if x <= quarter_pi {
        let (s, c) = sin_cos_small(x);
        s / c.max(1.0e-6)
    } else {
        let complement = core::f32::consts::FRAC_PI_2 - x;
        let (s, c) = sin_cos_small(complement);
        c / s.max(1.0e-6)
    }
}
