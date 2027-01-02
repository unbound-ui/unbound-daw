#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_RMS_WINDOW_SAMPLES: usize = 2048;
const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const MIN_LINEAR_FLOOR: f64 = 1.0e-12;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const MIN_DB_FLOOR: f64 = -144.0;
const MAX_DB_CEILING: f64 = 48.0;
const LN2: f64 = 0.693_147_180_559_945_3;
const INV_LN2: f64 = 1.442_695_040_888_963_4;
const LN10: f64 = 2.302_585_092_994_046;
const INV_LN10: f64 = 0.434_294_481_903_251_8;
const SQRT2: f64 = 1.414_213_562_373_095_1;
const INV_SQRT2: f64 = 0.707_106_781_186_547_6;

#[inline]
fn abs_f64(value: f64) -> f64 {
    f64::from_bits(value.to_bits() & 0x7fff_ffff_ffff_ffff)
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

#[inline]
fn min_f64(a: f64, b: f64) -> f64 {
    if a <= b { a } else { b }
}

#[inline]
fn clamp_f64(value: f64, lo: f64, hi: f64) -> f64 {
    min_f64(max_f64(value, lo), hi)
}

#[inline]
fn sanitize_sample(value: f64) -> (f64, bool) {
    if !value.is_finite() {
        return (0.0, true);
    }
    if abs_f64(value) < DENORMAL_THRESHOLD {
        return (0.0, false);
    }
    (value, false)
}

#[inline]
fn sanitize_non_neg(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    if value < DENORMAL_THRESHOLD {
        return 0.0;
    }
    value
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

#[inline]
fn scale_pow2(mantissa: f64, exp2: i32) -> f64 {
    if exp2 < -1022 {
        let shift = -1022 - exp2;
        if shift > 53 {
            return 0.0;
        }
        let sub_bits = ((1023 + exp2) as u64) << 52;
        if exp2 >= -1022 {
            return mantissa * f64::from_bits(sub_bits);
        }
        let factor = f64::from_bits(1u64 << (52 - shift));
        return mantissa * factor;
    }
    if exp2 > 1023 {
        return f64::INFINITY;
    }
    let bits = ((exp2 + 1023) as u64) << 52;
    mantissa * f64::from_bits(bits)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        if x.is_sign_positive() {
            return f64::MAX;
        }
        return 0.0;
    }
    if x < -708.0 {
        return 0.0;
    }
    if x > 709.0 {
        return f64::MAX;
    }
    let kf = floor_f64(x * INV_LN2 + 0.5);
    let k = kf as i32;
    let r = x - kf * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut idx = 1;
    while idx <= 16 {
        term = term * r / (idx as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 * abs_f64(sum) {
            break;
        }
        idx += 1;
    }
    let scaled = scale_pow2(sum, k);
    if !scaled.is_finite() || scaled < 0.0 {
        0.0
    } else {
        scaled
    }
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return MIN_DB_FLOOR * LN10 * 0.05;
    }
    let bits = x.to_bits();
    let mut exp_unbiased = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    if exp_unbiased == -1023 {
        let mut norm = x;
        let mut sub_shift = 0;
        while norm < 1.0 && sub_shift < 64 {
            norm *= 2.0;
            sub_shift += 1;
        }
        let nbits = norm.to_bits();
        exp_unbiased = (((nbits >> 52) & 0x7ff) as i32 - 1023) - sub_shift;
        m = f64::from_bits((nbits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    }
    if m > SQRT2 {
        m *= INV_SQRT2 * INV_SQRT2;
        exp_unbiased += 1;
    } else if m < INV_SQRT2 {
        m *= 2.0;
        exp_unbiased -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut sum = 0.0;
    let mut k = 1;
    while k <= 25 {
        let contrib = pow_t / (k as f64);
        sum += contrib;
        if abs_f64(contrib) < 1.0e-16 {
            break;
        }
        pow_t *= t2;
        k += 2;
    }
    2.0 * sum + (exp_unbiased as f64) * LN2
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN10)
}

#[inline]
fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let half_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut guess = f64::from_bits(half_bits);
    if !guess.is_finite() || guess <= 0.0 {
        guess = x;
    }
    let mut iter = 0;
    while iter < 8 {
        guess = 0.5 * (guess + x / guess);
        iter += 1;
    }
    if !guess.is_finite() || guess < 0.0 {
        0.0
    } else {
        guess
    }
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    let safe = max_f64(sanitize_non_neg(linear), MIN_LINEAR_FLOOR);
    let db = 20.0 * ln_f64(safe) * INV_LN10;
    clamp_f64(db, MIN_DB_FLOOR, MAX_DB_CEILING)
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f64(db, MIN_DB_FLOOR, MAX_DB_CEILING);
    pow10_f64(clamped * 0.05)
}

#[inline]
fn time_ms_to_coeff(ms: f64, sample_rate: f64) -> f64 {
    let safe_ms = max_f64(ms, 0.001);
    let safe_sr = max_f64(sample_rate, 1.0);
    let tau_samples = safe_ms * 0.001 * safe_sr;
    clamp_f64(exp_f64(-1.0 / tau_samples), 0.0, 0.999_999_99)
}

#[inline]
fn ms_to_samples(ms: f64, sample_rate: f64) -> usize {
    let raw = max_f64(ms, 0.0) * 0.001 * max_f64(sample_rate, 1.0);
    if !raw.is_finite() || raw <= 0.0 {
        return 0;
    }
    (raw + 0.5) as usize
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorError {
    InvalidSampleRate,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidHoldMs,
    InvalidRmsWindowMs,
    InvalidLookaheadSamples,
    InvalidStereoLink,
    InvalidAutoRelease,
    InvalidFloorDb,
    BufferLengthMismatch,
}

impl DetectorError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是有限正数且位于 8000 至 384000 Hz 之间",
            Self::InvalidAttackMs => "攻击时间必须是有限正数且位于 0.01 至 5000 ms 之间",
            Self::InvalidReleaseMs => "释放时间必须是有限正数且位于 0.1 至 20000 ms 之间",
            Self::InvalidHoldMs => "保持时间必须是有限非负数且不超过 2000 ms",
            Self::InvalidRmsWindowMs => "均方根窗口时长无效或滑动窗口采样数超过固定栈缓冲上限 2048",
            Self::InvalidLookaheadSamples => "前瞻缓冲采样数超过固定栈缓冲上限 512",
            Self::InvalidStereoLink => "立体声联动权重必须位于 0.0 至 1.0 之间",
            Self::InvalidAutoRelease => "自适应释放权重必须位于 0.0 至 1.0 之间",
            Self::InvalidFloorDb => "噪声门底电平必须位于 -144.0 至 0.0 dB 之间",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for DetectorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    ExponentialRms,
    SlidingRms,
    BranchingSmooth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BallisticsCurve {
    Exponential,
    Branched,
    SmoothDualStage,
    LogDomain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    Independent,
    MaxPeak,
    Average,
    RmsLinked,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeDetectorConfig {
    pub sample_rate: f64,
    pub detection_mode: DetectionMode,
    pub ballistics_curve: BallisticsCurve,
    pub stereo_link_mode: StereoLinkMode,
    pub stereo_link_amount: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub hold_ms: f64,
    pub rms_window_ms: f64,
    pub lookahead_samples: usize,
    pub auto_release_amount: f64,
    pub floor_db: f64,
}

impl Default for EnvelopeDetectorConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            detection_mode: DetectionMode::SlidingRms,
            ballistics_curve: BallisticsCurve::Branched,
            stereo_link_mode: StereoLinkMode::MaxPeak,
            stereo_link_amount: 1.0,
            attack_ms: 10.0,
            release_ms: 150.0,
            hold_ms: 0.0,
            rms_window_ms: 10.0,
            lookahead_samples: 64,
            auto_release_amount: 0.0,
            floor_db: -120.0,
        }
    }
}

impl EnvelopeDetectorConfig {
    pub fn validate(&self) -> Result<(), DetectorError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < 8_000.0
            || self.sample_rate > 384_000.0
        {
            return Err(DetectorError::InvalidSampleRate);
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.01 || self.attack_ms > 5_000.0 {
            return Err(DetectorError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite() || self.release_ms < 0.1 || self.release_ms > 20_000.0 {
            return Err(DetectorError::InvalidReleaseMs);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 || self.hold_ms > 2_000.0 {
            return Err(DetectorError::InvalidHoldMs);
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < 0.1
            || self.rms_window_ms > 1_000.0
        {
            return Err(DetectorError::InvalidRmsWindowMs);
        }
        if self.detection_mode == DetectionMode::SlidingRms {
            let win_samples = ms_to_samples(self.rms_window_ms, self.sample_rate);
            if win_samples == 0 || win_samples > MAX_RMS_WINDOW_SAMPLES {
                return Err(DetectorError::InvalidRmsWindowMs);
            }
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(DetectorError::InvalidLookaheadSamples);
        }
        if !self.stereo_link_amount.is_finite()
            || self.stereo_link_amount < 0.0
            || self.stereo_link_amount > 1.0
        {
            return Err(DetectorError::InvalidStereoLink);
        }
        if !self.auto_release_amount.is_finite()
            || self.auto_release_amount < 0.0
            || self.auto_release_amount > 1.0
        {
            return Err(DetectorError::InvalidAutoRelease);
        }
        if !self.floor_db.is_finite() || self.floor_db < MIN_DB_FLOOR || self.floor_db > 0.0 {
            return Err(DetectorError::InvalidFloorDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeFrame {
    pub left: f64,
    pub right: f64,
    pub linked: f64,
    pub linked_db: f64,
    pub crest_factor_db: f64,
    pub delayed_left: f64,
    pub delayed_right: f64,
    pub lookahead_peak: f64,
    pub non_finite_sanitized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectorTelemetry {
    pub last_left_env: f64,
    pub last_right_env: f64,
    pub last_linked_env: f64,
    pub last_linked_db: f64,
    pub peak_hold_value: f64,
    pub sanitized_sample_count: u64,
    pub processed_frames: u64,
    pub rms_window_samples: usize,
    pub lookahead_samples: usize,
    pub hold_remaining_samples: usize,
}

#[derive(Clone, Copy)]
struct SlidingRmsState {
    ring: [f64; MAX_RMS_WINDOW_SAMPLES],
    write_pos: usize,
    window_len: usize,
    sum_sq: f64,
    drift_counter: usize,
}

impl SlidingRmsState {
    fn new(window_len: usize) -> Self {
        let clamped = if window_len == 0 {
            1
        } else if window_len > MAX_RMS_WINDOW_SAMPLES {
            MAX_RMS_WINDOW_SAMPLES
        } else {
            window_len
        };
        Self {
            ring: [0.0; MAX_RMS_WINDOW_SAMPLES],
            write_pos: 0,
            window_len: clamped,
            sum_sq: 0.0,
            drift_counter: 0,
        }
    }

    fn reset(&mut self) {
        let mut i = 0;
        while i < self.window_len {
            self.ring[i] = 0.0;
            i += 1;
        }
        self.write_pos = 0;
        self.sum_sq = 0.0;
        self.drift_counter = 0;
    }

    fn set_window_len(&mut self, window_len: usize) {
        let clamped = if window_len == 0 {
            1
        } else if window_len > MAX_RMS_WINDOW_SAMPLES {
            MAX_RMS_WINDOW_SAMPLES
        } else {
            window_len
        };
        self.window_len = clamped;
        self.reset();
    }

    fn push(&mut self, sample: f64) -> f64 {
        let sq = sanitize_non_neg(sample * sample);
        let old = self.ring[self.write_pos];
        self.ring[self.write_pos] = sq;
        self.write_pos += 1;
        if self.write_pos >= self.window_len {
            self.write_pos = 0;
        }
        self.sum_sq = sanitize_non_neg(self.sum_sq - old + sq);
        self.drift_counter += 1;
        if self.drift_counter >= self.window_len {
            let mut acc = 0.0;
            let mut i = 0;
            while i < self.window_len {
                acc += self.ring[i];
                i += 1;
            }
            self.sum_sq = sanitize_non_neg(acc);
            self.drift_counter = 0;
        }
        sqrt_f64(self.sum_sq / (self.window_len as f64))
    }
}

#[derive(Clone, Copy)]
struct LookaheadPeakBuffer {
    left_delay: [f64; MAX_LOOKAHEAD_SAMPLES],
    right_delay: [f64; MAX_LOOKAHEAD_SAMPLES],
    deque_idx: [u64; MAX_LOOKAHEAD_SAMPLES],
    deque_val: [f64; MAX_LOOKAHEAD_SAMPLES],
    deque_head: usize,
    deque_tail: usize,
    deque_len: usize,
    write_pos: usize,
    depth: usize,
    sample_clock: u64,
}

impl LookaheadPeakBuffer {
    fn new(depth: usize) -> Self {
        let clamped = if depth > MAX_LOOKAHEAD_SAMPLES {
            MAX_LOOKAHEAD_SAMPLES
        } else {
            depth
        };
        Self {
            left_delay: [0.0; MAX_LOOKAHEAD_SAMPLES],
            right_delay: [0.0; MAX_LOOKAHEAD_SAMPLES],
            deque_idx: [0; MAX_LOOKAHEAD_SAMPLES],
            deque_val: [0.0; MAX_LOOKAHEAD_SAMPLES],
            deque_head: 0,
            deque_tail: 0,
            deque_len: 0,
            write_pos: 0,
            depth: clamped,
            sample_clock: 0,
        }
    }

    fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_LOOKAHEAD_SAMPLES {
            self.left_delay[i] = 0.0;
            self.right_delay[i] = 0.0;
            self.deque_idx[i] = 0;
            self.deque_val[i] = 0.0;
            i += 1;
        }
        self.deque_head = 0;
        self.deque_tail = 0;
        self.deque_len = 0;
        self.write_pos = 0;
        self.sample_clock = 0;
    }

    fn set_depth(&mut self, depth: usize) {
        self.depth = if depth > MAX_LOOKAHEAD_SAMPLES {
            MAX_LOOKAHEAD_SAMPLES
        } else {
            depth
        };
        self.reset();
    }

    fn push(&mut self, left: f64, right: f64, peak_metric: f64) -> (f64, f64, f64) {
        let safe_peak = sanitize_non_neg(peak_metric);
        if self.depth == 0 {
            return (left, right, safe_peak);
        }
        let delayed_left = self.left_delay[self.write_pos];
        let delayed_right = self.right_delay[self.write_pos];
        self.left_delay[self.write_pos] = left;
        self.right_delay[self.write_pos] = right;
        self.write_pos += 1;
        if self.write_pos >= self.depth {
            self.write_pos = 0;
        }

        let current_idx = self.sample_clock;
        self.sample_clock = self.sample_clock.wrapping_add(1);
        let min_valid_idx = current_idx.saturating_sub((self.depth - 1) as u64);

        while self.deque_len > 0 {
            let head_idx = self.deque_idx[self.deque_head];
            if head_idx < min_valid_idx {
                self.deque_head += 1;
                if self.deque_head >= MAX_LOOKAHEAD_SAMPLES {
                    self.deque_head = 0;
                }
                self.deque_len -= 1;
            } else {
                break;
            }
        }

        while self.deque_len > 0 {
            let last_pos = if self.deque_tail == 0 {
                MAX_LOOKAHEAD_SAMPLES - 1
            } else {
                self.deque_tail - 1
            };
            if self.deque_val[last_pos] <= safe_peak {
                self.deque_tail = last_pos;
                self.deque_len -= 1;
            } else {
                break;
            }
        }

        self.deque_idx[self.deque_tail] = current_idx;
        self.deque_val[self.deque_tail] = safe_peak;
        self.deque_tail += 1;
        if self.deque_tail >= MAX_LOOKAHEAD_SAMPLES {
            self.deque_tail = 0;
        }
        self.deque_len += 1;

        let window_peak = self.deque_val[self.deque_head];
        (delayed_left, delayed_right, window_peak)
    }
}

#[derive(Clone, Copy)]
struct BallisticsState {
    primary: f64,
    secondary: f64,
    log_env: f64,
    hold_remaining: usize,
    exp_rms_sq: f64,
}

impl BallisticsState {
    fn new(floor_db: f64) -> Self {
        Self {
            primary: 0.0,
            secondary: 0.0,
            log_env: floor_db,
            hold_remaining: 0,
            exp_rms_sq: 0.0,
        }
    }

    fn reset(&mut self, floor_db: f64) {
        self.primary = 0.0;
        self.secondary = 0.0;
        self.log_env = floor_db;
        self.hold_remaining = 0;
        self.exp_rms_sq = 0.0;
    }

    fn step(
        &mut self,
        target: f64,
        curve: BallisticsCurve,
        attack_coeff: f64,
        release_coeff: f64,
        hold_samples: usize,
        floor_db: f64,
    ) -> f64 {
        let safe_target = sanitize_non_neg(target);
        let floor_lin = db_to_linear(floor_db);
        let effective_target = max_f64(safe_target, floor_lin);
        match curve {
            BallisticsCurve::Exponential => {
                let coeff = if effective_target > self.primary {
                    self.hold_remaining = hold_samples;
                    attack_coeff
                } else if self.hold_remaining > 0 {
                    self.hold_remaining -= 1;
                    return sanitize_non_neg(self.primary);
                } else {
                    release_coeff
                };
                self.primary =
                    sanitize_non_neg(coeff * self.primary + (1.0 - coeff) * effective_target);
                self.primary
            }
            BallisticsCurve::Branched => {
                if effective_target >= self.primary {
                    self.primary = sanitize_non_neg(
                        attack_coeff * self.primary + (1.0 - attack_coeff) * effective_target,
                    );
                    self.hold_remaining = hold_samples;
                } else if self.hold_remaining > 0 {
                    self.hold_remaining -= 1;
                } else {
                    self.primary = sanitize_non_neg(
                        release_coeff * self.primary + (1.0 - release_coeff) * effective_target,
                    );
                }
                let smoothed = sanitize_non_neg(
                    release_coeff * self.secondary + (1.0 - release_coeff) * self.primary,
                );
                self.secondary = max_f64(smoothed, self.primary * 0.5 + smoothed * 0.5);
                self.primary
            }
            BallisticsCurve::SmoothDualStage => {
                if effective_target > self.primary {
                    self.hold_remaining = hold_samples;
                    self.primary = sanitize_non_neg(
                        attack_coeff * self.primary + (1.0 - attack_coeff) * effective_target,
                    );
                } else if self.hold_remaining > 0 {
                    self.hold_remaining -= 1;
                } else {
                    self.primary = sanitize_non_neg(
                        release_coeff * self.primary + (1.0 - release_coeff) * effective_target,
                    );
                }
                let stage_coeff = if self.primary > self.secondary {
                    attack_coeff
                } else {
                    release_coeff
                };
                self.secondary = sanitize_non_neg(
                    stage_coeff * self.secondary + (1.0 - stage_coeff) * self.primary,
                );
                self.secondary
            }
            BallisticsCurve::LogDomain => {
                let target_db = max_f64(linear_to_db(effective_target), floor_db);
                let coeff = if target_db > self.log_env {
                    self.hold_remaining = hold_samples;
                    attack_coeff
                } else if self.hold_remaining > 0 {
                    self.hold_remaining -= 1;
                    return db_to_linear(self.log_env);
                } else {
                    release_coeff
                };
                self.log_env = clamp_f64(
                    coeff * self.log_env + (1.0 - coeff) * target_db,
                    floor_db,
                    MAX_DB_CEILING,
                );
                let linear = db_to_linear(self.log_env);
                self.primary = sanitize_non_neg(linear);
                self.primary
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct EnvelopeFollowerRmsBallisticsDetector {
    config: EnvelopeDetectorConfig,
    attack_coeff: f64,
    release_coeff: f64,
    fast_release_coeff: f64,
    rms_coeff: f64,
    hold_samples: usize,
    left_rms: SlidingRmsState,
    right_rms: SlidingRmsState,
    lookahead: LookaheadPeakBuffer,
    left_ballistics: BallisticsState,
    right_ballistics: BallisticsState,
    linked_ballistics: BallisticsState,
    peak_hold_value: f64,
    last_left_env: f64,
    last_right_env: f64,
    last_linked_env: f64,
    sanitized_sample_count: u64,
    processed_frames: u64,
}

impl EnvelopeFollowerRmsBallisticsDetector {
    pub fn new(config: EnvelopeDetectorConfig) -> Result<Self, DetectorError> {
        config.validate()?;
        let rms_samples = Self::compute_rms_samples(&config);
        let fast_release_ms = max_f64(config.release_ms * 0.25, 0.1);
        Ok(Self {
            config,
            attack_coeff: time_ms_to_coeff(config.attack_ms, config.sample_rate),
            release_coeff: time_ms_to_coeff(config.release_ms, config.sample_rate),
            fast_release_coeff: time_ms_to_coeff(fast_release_ms, config.sample_rate),
            rms_coeff: time_ms_to_coeff(config.rms_window_ms, config.sample_rate),
            hold_samples: ms_to_samples(config.hold_ms, config.sample_rate),
            left_rms: SlidingRmsState::new(rms_samples),
            right_rms: SlidingRmsState::new(rms_samples),
            lookahead: LookaheadPeakBuffer::new(config.lookahead_samples),
            left_ballistics: BallisticsState::new(config.floor_db),
            right_ballistics: BallisticsState::new(config.floor_db),
            linked_ballistics: BallisticsState::new(config.floor_db),
            peak_hold_value: 0.0,
            last_left_env: 0.0,
            last_right_env: 0.0,
            last_linked_env: 0.0,
            sanitized_sample_count: 0,
            processed_frames: 0,
        })
    }

    fn compute_rms_samples(config: &EnvelopeDetectorConfig) -> usize {
        if config.detection_mode == DetectionMode::SlidingRms {
            let s = ms_to_samples(config.rms_window_ms, config.sample_rate);
            if s == 0 {
                1
            } else if s > MAX_RMS_WINDOW_SAMPLES {
                MAX_RMS_WINDOW_SAMPLES
            } else {
                s
            }
        } else {
            1
        }
    }

    pub fn reconfigure(&mut self, config: EnvelopeDetectorConfig) -> Result<(), DetectorError> {
        config.validate()?;
        let rms_samples = Self::compute_rms_samples(&config);
        let fast_release_ms = max_f64(config.release_ms * 0.25, 0.1);
        let rms_changed = rms_samples != self.left_rms.window_len;
        let lookahead_changed = config.lookahead_samples != self.lookahead.depth;
        self.config = config;
        self.attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate);
        self.release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate);
        self.fast_release_coeff = time_ms_to_coeff(fast_release_ms, config.sample_rate);
        self.rms_coeff = time_ms_to_coeff(config.rms_window_ms, config.sample_rate);
        self.hold_samples = ms_to_samples(config.hold_ms, config.sample_rate);
        if rms_changed {
            self.left_rms.set_window_len(rms_samples);
            self.right_rms.set_window_len(rms_samples);
        }
        if lookahead_changed {
            self.lookahead.set_depth(config.lookahead_samples);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_rms.reset();
        self.right_rms.reset();
        self.lookahead.reset();
        self.left_ballistics.reset(self.config.floor_db);
        self.right_ballistics.reset(self.config.floor_db);
        self.linked_ballistics.reset(self.config.floor_db);
        self.peak_hold_value = 0.0;
        self.last_left_env = 0.0;
        self.last_right_env = 0.0;
        self.last_linked_env = 0.0;
        self.sanitized_sample_count = 0;
        self.processed_frames = 0;
    }

    pub fn config(&self) -> EnvelopeDetectorConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    fn compute_channel_level(&mut self, left: f64, right: f64) -> (f64, f64, f64, f64) {
        let abs_l = abs_f64(left);
        let abs_r = abs_f64(right);
        let rms_l = match self.config.detection_mode {
            DetectionMode::Peak => abs_l,
            DetectionMode::ExponentialRms => {
                let sq = sanitize_non_neg(left * left);
                self.left_ballistics.exp_rms_sq = sanitize_non_neg(
                    self.rms_coeff * self.left_ballistics.exp_rms_sq + (1.0 - self.rms_coeff) * sq,
                );
                sqrt_f64(self.left_ballistics.exp_rms_sq)
            }
            DetectionMode::SlidingRms => self.left_rms.push(left),
            DetectionMode::BranchingSmooth => {
                let sliding = self.left_rms.push(left);
                max_f64(abs_l, sliding)
            }
        };
        let rms_r = match self.config.detection_mode {
            DetectionMode::Peak => abs_r,
            DetectionMode::ExponentialRms => {
                let sq = sanitize_non_neg(right * right);
                self.right_ballistics.exp_rms_sq = sanitize_non_neg(
                    self.rms_coeff * self.right_ballistics.exp_rms_sq + (1.0 - self.rms_coeff) * sq,
                );
                sqrt_f64(self.right_ballistics.exp_rms_sq)
            }
            DetectionMode::SlidingRms => self.right_rms.push(right),
            DetectionMode::BranchingSmooth => {
                let sliding = self.right_rms.push(right);
                max_f64(abs_r, sliding)
            }
        };
        (rms_l, rms_r, abs_l, abs_r)
    }

    fn link_stereo(&self, left_level: f64, right_level: f64) -> f64 {
        match self.config.stereo_link_mode {
            StereoLinkMode::Independent => max_f64(left_level, right_level),
            StereoLinkMode::MaxPeak => max_f64(left_level, right_level),
            StereoLinkMode::Average => 0.5 * (left_level + right_level),
            StereoLinkMode::RmsLinked => {
                sqrt_f64(0.5 * (left_level * left_level + right_level * right_level))
            }
        }
    }

    fn effective_release_coeff(&self, crest_ratio: f64) -> f64 {
        let amt = self.config.auto_release_amount;
        if amt <= 0.0 {
            return self.release_coeff;
        }
        let norm_crest = clamp_f64((crest_ratio - 1.0) / 5.0, 0.0, 1.0);
        let blend = amt * norm_crest;
        self.release_coeff * (1.0 - blend) + self.fast_release_coeff * blend
    }

    pub fn process_sample(&mut self, left: f64, right: f64) -> EnvelopeFrame {
        let (clean_l, bad_l) = sanitize_sample(left);
        let (clean_r, bad_r) = sanitize_sample(right);
        let sanitized = bad_l || bad_r;
        if bad_l {
            self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
        }
        if bad_r {
            self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
        }

        let (det_l, det_r, abs_l, abs_r) = self.compute_channel_level(clean_l, clean_r);
        let inst_peak = max_f64(abs_l, abs_r);
        let (delayed_left, delayed_right, lookahead_peak) =
            self.lookahead.push(clean_l, clean_r, inst_peak);

        let effective_det_l = if self.config.lookahead_samples > 0
            && self.config.detection_mode == DetectionMode::Peak
        {
            max_f64(det_l, lookahead_peak)
        } else {
            det_l
        };
        let effective_det_r = if self.config.lookahead_samples > 0
            && self.config.detection_mode == DetectionMode::Peak
        {
            max_f64(det_r, lookahead_peak)
        } else {
            det_r
        };

        let rms_ref = max_f64(0.5 * (det_l + det_r), MIN_LINEAR_FLOOR);
        let crest_ratio = max_f64(inst_peak / rms_ref, 1.0);
        let crest_factor_db = clamp_f64(20.0 * ln_f64(crest_ratio) * INV_LN10, 0.0, 48.0);
        let rel_coeff = self.effective_release_coeff(crest_ratio);

        let linked_raw = self.link_stereo(effective_det_l, effective_det_r);
        let linked_env = self.linked_ballistics.step(
            linked_raw,
            self.config.ballistics_curve,
            self.attack_coeff,
            rel_coeff,
            self.hold_samples,
            self.config.floor_db,
        );

        let raw_left_env = self.left_ballistics.step(
            effective_det_l,
            self.config.ballistics_curve,
            self.attack_coeff,
            rel_coeff,
            self.hold_samples,
            self.config.floor_db,
        );
        let raw_right_env = self.right_ballistics.step(
            effective_det_r,
            self.config.ballistics_curve,
            self.attack_coeff,
            rel_coeff,
            self.hold_samples,
            self.config.floor_db,
        );

        let (left_env, right_env) = match self.config.stereo_link_mode {
            StereoLinkMode::Independent => (raw_left_env, raw_right_env),
            _ => {
                let w = self.config.stereo_link_amount;
                let l = raw_left_env * (1.0 - w) + linked_env * w;
                let r = raw_right_env * (1.0 - w) + linked_env * w;
                (l, r)
            }
        };

        let out_linked = match self.config.stereo_link_mode {
            StereoLinkMode::Independent => max_f64(left_env, right_env),
            _ => linked_env,
        };
        let linked_db = linear_to_db(out_linked);

        if out_linked > self.peak_hold_value {
            self.peak_hold_value = out_linked;
        }
        self.last_left_env = left_env;
        self.last_right_env = right_env;
        self.last_linked_env = out_linked;
        self.processed_frames = self.processed_frames.saturating_add(1);

        EnvelopeFrame {
            left: left_env,
            right: right_env,
            linked: out_linked,
            linked_db,
            crest_factor_db,
            delayed_left,
            delayed_right,
            lookahead_peak,
            non_finite_sanitized: sanitized,
        }
    }

    pub fn process_mono(&mut self, sample: f64) -> EnvelopeFrame {
        self.process_sample(sample, sample)
    }

    pub fn process_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        env_out: &mut [f64],
        delayed_left: &mut [f64],
        delayed_right: &mut [f64],
    ) -> Result<usize, DetectorError> {
        let len = left_in.len();
        if right_in.len() != len
            || env_out.len() != len
            || delayed_left.len() != len
            || delayed_right.len() != len
        {
            return Err(DetectorError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < len {
            let frame = self.process_sample(left_in[i], right_in[i]);
            env_out[i] = frame.linked;
            delayed_left[i] = frame.delayed_left;
            delayed_right[i] = frame.delayed_right;
            i += 1;
        }
        Ok(len)
    }

    pub fn process_linked_envelopes(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        out: &mut [EnvelopeFrame],
    ) -> Result<usize, DetectorError> {
        let len = left_in.len();
        if right_in.len() != len || out.len() != len {
            return Err(DetectorError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < len {
            out[i] = self.process_sample(left_in[i], right_in[i]);
            i += 1;
        }
        Ok(len)
    }

    pub fn telemetry(&self) -> DetectorTelemetry {
        DetectorTelemetry {
            last_left_env: self.last_left_env,
            last_right_env: self.last_right_env,
            last_linked_env: self.last_linked_env,
            last_linked_db: linear_to_db(self.last_linked_env),
            peak_hold_value: self.peak_hold_value,
            sanitized_sample_count: self.sanitized_sample_count,
            processed_frames: self.processed_frames,
            rms_window_samples: self.left_rms.window_len,
            lookahead_samples: self.lookahead.depth,
            hold_remaining_samples: self.linked_ballistics.hold_remaining,
        }
    }
}

#[cfg(test)]
mod tests;
