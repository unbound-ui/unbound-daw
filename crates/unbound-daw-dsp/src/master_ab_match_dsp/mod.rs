#[cfg(test)]
mod tests;

use core::fmt;

pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_CROSSFADE_MS: f64 = 20.0;
pub const MIN_CROSSFADE_MS: f64 = 0.0;
pub const MAX_CROSSFADE_MS: f64 = 500.0;
pub const DEFAULT_MAX_MATCH_GAIN_DB: f64 = 18.0;
pub const MAX_MATCH_GAIN_LIMIT_DB: f64 = 36.0;
pub const DEFAULT_GAIN_SMOOTHING_MS: f64 = 50.0;
pub const MIN_GAIN_SMOOTHING_MS: f64 = 1.0;
pub const MAX_GAIN_SMOOTHING_MS: f64 = 1_000.0;
pub const SHORT_TERM_SUBBLOCK_COUNT: usize = 30;
pub const MOMENTARY_SUBBLOCK_COUNT: usize = 4;
pub const ABSOLUTE_GATE_LUFS: f64 = -70.0;
pub const LOUDNESS_FLOOR_LUFS: f64 = -120.0;
pub const DENORMAL_FLOOR: f64 = 1.0e-20;
pub const ENERGY_EPSILON: f64 = 1.0e-24;
pub const DEFAULT_PHASE_WINDOW_MS: f64 = 300.0;

const K_WEIGHT_STAGE1_GAIN_DB: f64 = 3.999_843_853_973_347;
const K_WEIGHT_STAGE1_Q: f64 = 0.707_175_236_955_419_6;
const K_WEIGHT_STAGE1_F0_HZ: f64 = 1_681.974_450_955_533;
const K_WEIGHT_STAGE1_VB_EXP: f64 = 0.499_666_774_154_541_6;
const K_WEIGHT_STAGE2_Q: f64 = 0.500_327_037_323_877_3;
const K_WEIGHT_STAGE2_F0_HZ: f64 = 38.135_470_876_024_44;
const SUBBLOCK_DURATION_SEC: f64 = 0.1;
const LUFS_OFFSET_DB: f64 = -0.691;
const PI: f64 = core::f64::consts::PI;
const FRAC_1_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MasterAbError {
    InvalidSampleRate(u32),
    InvalidCrossfadeMs(f64),
    InvalidMaxMatchGainDb(f64),
    InvalidGainSmoothingMs(f64),
    BufferLengthMismatch {
        left_a: usize,
        right_a: usize,
        left_b: usize,
        right_b: usize,
    },
    OutputLengthMismatch {
        expected: usize,
        actual_left: usize,
        actual_right: usize,
    },
}

impl fmt::Display for MasterAbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率超出有效范围：{rate} Hz（允许 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidCrossfadeMs(ms) => {
                write!(
                    f,
                    "交叉淡化时长无效：{ms} 毫秒（允许 {MIN_CROSSFADE_MS}..={MAX_CROSSFADE_MS} 毫秒且必须为有限值）"
                )
            }
            Self::InvalidMaxMatchGainDb(db) => {
                write!(
                    f,
                    "最大匹配增益无效：{db} dB（允许 0..={MAX_MATCH_GAIN_LIMIT_DB} dB 且必须为有限值）"
                )
            }
            Self::InvalidGainSmoothingMs(ms) => {
                write!(
                    f,
                    "增益平滑时长无效：{ms} 毫秒（允许 {MIN_GAIN_SMOOTHING_MS}..={MAX_GAIN_SMOOTHING_MS} 毫秒且必须为有限值）"
                )
            }
            Self::BufferLengthMismatch {
                left_a,
                right_a,
                left_b,
                right_b,
            } => {
                write!(
                    f,
                    "A/B 立体声输入缓冲区长度不一致（A: {left_a}/{right_a}，B: {left_b}/{right_b}）"
                )
            }
            Self::OutputLengthMismatch {
                expected,
                actual_left,
                actual_right,
            } => {
                write!(
                    f,
                    "输出缓冲区长度不匹配（期望 {expected}，实际左/右声道 {actual_left}/{actual_right}）"
                )
            }
        }
    }
}

impl core::error::Error for MasterAbError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbSource {
    Program,
    Reference,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasterAbConfig {
    pub sample_rate_hz: u32,
    pub crossfade_ms: f64,
    pub max_match_gain_db: f64,
    pub gain_smoothing_ms: f64,
    pub loudness_match_enabled: bool,
}

impl Default for MasterAbConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            crossfade_ms: DEFAULT_CROSSFADE_MS,
            max_match_gain_db: DEFAULT_MAX_MATCH_GAIN_DB,
            gain_smoothing_ms: DEFAULT_GAIN_SMOOTHING_MS,
            loudness_match_enabled: true,
        }
    }
}

impl MasterAbConfig {
    pub fn validate(&self) -> Result<(), MasterAbError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(MasterAbError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.crossfade_ms.is_finite()
            || self.crossfade_ms < MIN_CROSSFADE_MS
            || self.crossfade_ms > MAX_CROSSFADE_MS
        {
            return Err(MasterAbError::InvalidCrossfadeMs(self.crossfade_ms));
        }
        if !self.max_match_gain_db.is_finite()
            || self.max_match_gain_db < 0.0
            || self.max_match_gain_db > MAX_MATCH_GAIN_LIMIT_DB
        {
            return Err(MasterAbError::InvalidMaxMatchGainDb(self.max_match_gain_db));
        }
        if !self.gain_smoothing_ms.is_finite()
            || self.gain_smoothing_ms < MIN_GAIN_SMOOTHING_MS
            || self.gain_smoothing_ms > MAX_GAIN_SMOOTHING_MS
        {
            return Err(MasterAbError::InvalidGainSmoothingMs(
                self.gain_smoothing_ms,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoPhaseMetrics {
    pub correlation: f64,
    pub mid_energy: f64,
    pub side_energy: f64,
    pub side_to_mid_ratio: f64,
    pub side_to_total_ratio: f64,
    pub mid_side_balance_db: f64,
}

impl Default for StereoPhaseMetrics {
    fn default() -> Self {
        Self {
            correlation: 0.0,
            mid_energy: 0.0,
            side_energy: 0.0,
            side_to_mid_ratio: 0.0,
            side_to_total_ratio: 0.0,
            mid_side_balance_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasterAbSnapshot {
    pub program_momentary_lufs: f64,
    pub program_short_term_lufs: f64,
    pub reference_momentary_lufs: f64,
    pub reference_short_term_lufs: f64,
    pub match_gain_db: f64,
    pub match_gain_linear: f64,
    pub active_source: AbSource,
    pub mix_position: f64,
    pub program_phase: StereoPhaseMetrics,
    pub reference_phase: StereoPhaseMetrics,
    pub non_finite_sanitized_count: u64,
}

#[inline]
pub fn sanitize_sample(sample: f64) -> (f64, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample.abs() < DENORMAL_FLOOR {
        return (0.0, false);
    }
    (sample, false)
}

#[inline]
fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    10.0_f64.powf(db * 0.05)
}

#[inline]
fn linear_to_db(gain: f64) -> f64 {
    if !gain.is_finite() || gain <= 0.0 {
        return LOUDNESS_FLOOR_LUFS;
    }
    20.0 * gain.log10()
}

#[inline]
fn energy_to_lufs(mean_square_sum: f64) -> f64 {
    if !mean_square_sum.is_finite() || mean_square_sum <= ENERGY_EPSILON {
        return LOUDNESS_FLOOR_LUFS;
    }
    let lufs = LUFS_OFFSET_DB + 10.0 * mean_square_sum.log10();
    if lufs < LOUDNESS_FLOOR_LUFS {
        LOUDNESS_FLOOR_LUFS
    } else {
        normalize_zero(lufs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn k_weight_stage1(sample_rate_hz: f64) -> Self {
        let vh = 10.0_f64.powf(K_WEIGHT_STAGE1_GAIN_DB * 0.05);
        let vb = vh.powf(K_WEIGHT_STAGE1_VB_EXP);
        let k = (PI * K_WEIGHT_STAGE1_F0_HZ / sample_rate_hz).tan();
        let k2 = k * k;
        let k_over_q = k / K_WEIGHT_STAGE1_Q;
        let a0 = 1.0 + k_over_q + k2;
        Self {
            b0: (vh + vb * k_over_q + k2) / a0,
            b1: 2.0 * (k2 - vh) / a0,
            b2: (vh - vb * k_over_q + k2) / a0,
            a1: 2.0 * (k2 - 1.0) / a0,
            a2: (1.0 - k_over_q + k2) / a0,
        }
    }

    fn k_weight_stage2(sample_rate_hz: f64) -> Self {
        let k = (PI * K_WEIGHT_STAGE2_F0_HZ / sample_rate_hz).tan();
        let k2 = k * k;
        let k_over_q = k / K_WEIGHT_STAGE2_Q;
        let a0 = 1.0 + k_over_q + k2;
        Self {
            b0: 1.0 / a0,
            b1: -2.0 / a0,
            b2: 1.0 / a0,
            a1: 2.0 * (k2 - 1.0) / a0,
            a2: (1.0 - k_over_q + k2) / a0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64, c: BiquadCoeffs) -> f64 {
        let (clean_x, _) = sanitize_sample(x);
        let y = c.b0 * clean_x + self.z1;
        let next_z1 = c.b1 * clean_x - c.a1 * y + self.z2;
        let next_z2 = c.b2 * clean_x - c.a2 * y;
        let (san_z1, _) = sanitize_sample(next_z1);
        let (san_z2, _) = sanitize_sample(next_z2);
        let (san_y, _) = sanitize_sample(y);
        self.z1 = san_z1;
        self.z2 = san_z2;
        normalize_zero(san_y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct KWeightChannel {
    stage1_coeffs: BiquadCoeffs,
    stage2_coeffs: BiquadCoeffs,
    stage1_state: BiquadState,
    stage2_state: BiquadState,
}

impl KWeightChannel {
    fn new(sample_rate_hz: u32) -> Self {
        let sr = sample_rate_hz as f64;
        Self {
            stage1_coeffs: BiquadCoeffs::k_weight_stage1(sr),
            stage2_coeffs: BiquadCoeffs::k_weight_stage2(sr),
            stage1_state: BiquadState::default(),
            stage2_state: BiquadState::default(),
        }
    }

    fn reset(&mut self) {
        self.stage1_state.reset();
        self.stage2_state.reset();
    }

    #[inline]
    fn process(&mut self, sample: f64) -> f64 {
        let mid = self.stage1_state.process(sample, self.stage1_coeffs);
        self.stage2_state.process(mid, self.stage2_coeffs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlidingLoudnessMeter {
    left_filter: KWeightChannel,
    right_filter: KWeightChannel,
    subblock_frames: usize,
    subblock_pos: usize,
    accum_sq_l: f64,
    accum_sq_r: f64,
    blocks: [f64; SHORT_TERM_SUBBLOCK_COUNT],
    write_idx: usize,
    filled_blocks: usize,
    momentary_lufs: f64,
    short_term_lufs: f64,
}

impl SlidingLoudnessMeter {
    pub fn new(sample_rate_hz: u32) -> Result<Self, MasterAbError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(MasterAbError::InvalidSampleRate(sample_rate_hz));
        }
        let raw_frames = (sample_rate_hz as f64 * SUBBLOCK_DURATION_SEC).round();
        let subblock_frames = if raw_frames < 1.0 {
            1
        } else {
            raw_frames as usize
        };
        Ok(Self {
            left_filter: KWeightChannel::new(sample_rate_hz),
            right_filter: KWeightChannel::new(sample_rate_hz),
            subblock_frames,
            subblock_pos: 0,
            accum_sq_l: 0.0,
            accum_sq_r: 0.0,
            blocks: [0.0; SHORT_TERM_SUBBLOCK_COUNT],
            write_idx: 0,
            filled_blocks: 0,
            momentary_lufs: LOUDNESS_FLOOR_LUFS,
            short_term_lufs: LOUDNESS_FLOOR_LUFS,
        })
    }

    pub fn reset(&mut self) {
        self.left_filter.reset();
        self.right_filter.reset();
        self.subblock_pos = 0;
        self.accum_sq_l = 0.0;
        self.accum_sq_r = 0.0;
        self.blocks = [0.0; SHORT_TERM_SUBBLOCK_COUNT];
        self.write_idx = 0;
        self.filled_blocks = 0;
        self.momentary_lufs = LOUDNESS_FLOOR_LUFS;
        self.short_term_lufs = LOUDNESS_FLOOR_LUFS;
    }

    #[inline]
    pub fn push_stereo(&mut self, left: f64, right: f64) {
        let wl = self.left_filter.process(left);
        let wr = self.right_filter.process(right);
        self.accum_sq_l += wl * wl;
        self.accum_sq_r += wr * wr;
        self.subblock_pos += 1;

        if self.subblock_pos >= self.subblock_frames {
            let inv = 1.0 / (self.subblock_frames as f64);
            let block_power = (self.accum_sq_l + self.accum_sq_r) * inv;
            self.blocks[self.write_idx] = if block_power.is_finite() && block_power >= 0.0 {
                block_power
            } else {
                0.0
            };
            self.write_idx = (self.write_idx + 1) % SHORT_TERM_SUBBLOCK_COUNT;
            if self.filled_blocks < SHORT_TERM_SUBBLOCK_COUNT {
                self.filled_blocks += 1;
            }
            self.subblock_pos = 0;
            self.accum_sq_l = 0.0;
            self.accum_sq_r = 0.0;
            self.recompute_loudness();
        }
    }

    fn recompute_loudness(&mut self) {
        if self.filled_blocks == 0 {
            self.momentary_lufs = LOUDNESS_FLOOR_LUFS;
            self.short_term_lufs = LOUDNESS_FLOOR_LUFS;
            return;
        }

        let m_count = if self.filled_blocks < MOMENTARY_SUBBLOCK_COUNT {
            self.filled_blocks
        } else {
            MOMENTARY_SUBBLOCK_COUNT
        };
        let mut m_sum = 0.0;
        let mut i = 0;
        while i < m_count {
            let idx =
                (self.write_idx + SHORT_TERM_SUBBLOCK_COUNT - 1 - i) % SHORT_TERM_SUBBLOCK_COUNT;
            m_sum += self.blocks[idx];
            i += 1;
        }
        self.momentary_lufs = energy_to_lufs(m_sum / (m_count as f64));

        let mut s_sum = 0.0;
        let mut j = 0;
        while j < self.filled_blocks {
            let idx =
                (self.write_idx + SHORT_TERM_SUBBLOCK_COUNT - 1 - j) % SHORT_TERM_SUBBLOCK_COUNT;
            s_sum += self.blocks[idx];
            j += 1;
        }
        self.short_term_lufs = energy_to_lufs(s_sum / (self.filled_blocks as f64));
    }

    pub fn momentary_lufs(&self) -> f64 {
        if self.filled_blocks == 0 && self.subblock_pos > 0 {
            let inv = 1.0 / (self.subblock_pos as f64);
            return energy_to_lufs((self.accum_sq_l + self.accum_sq_r) * inv);
        }
        self.momentary_lufs
    }

    pub fn short_term_lufs(&self) -> f64 {
        if self.filled_blocks == 0 && self.subblock_pos > 0 {
            let inv = 1.0 / (self.subblock_pos as f64);
            return energy_to_lufs((self.accum_sq_l + self.accum_sq_r) * inv);
        }
        self.short_term_lufs
    }

    pub fn filled_subblocks(&self) -> usize {
        self.filled_blocks
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseCorrelationMeter {
    alpha: f64,
    acc_ll: f64,
    acc_rr: f64,
    acc_lr: f64,
    acc_mid: f64,
    acc_side: f64,
}

impl PhaseCorrelationMeter {
    pub fn new(sample_rate_hz: u32, window_ms: f64) -> Result<Self, MasterAbError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(MasterAbError::InvalidSampleRate(sample_rate_hz));
        }
        let safe_window_ms = if window_ms.is_finite() && window_ms >= 1.0 {
            window_ms
        } else {
            DEFAULT_PHASE_WINDOW_MS
        };
        let tau_samples = (sample_rate_hz as f64) * (safe_window_ms * 0.001);
        let alpha = 1.0 - (-1.0 / tau_samples).exp();
        Ok(Self {
            alpha: alpha.clamp(1.0e-7, 1.0),
            acc_ll: 0.0,
            acc_rr: 0.0,
            acc_lr: 0.0,
            acc_mid: 0.0,
            acc_side: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.acc_ll = 0.0;
        self.acc_rr = 0.0;
        self.acc_lr = 0.0;
        self.acc_mid = 0.0;
        self.acc_side = 0.0;
    }

    #[inline]
    pub fn push_stereo(&mut self, left: f64, right: f64) {
        let (l, _) = sanitize_sample(left);
        let (r, _) = sanitize_sample(right);
        let mid = (l + r) * FRAC_1_SQRT_2;
        let side = (l - r) * FRAC_1_SQRT_2;
        let a = self.alpha;
        let one_minus_a = 1.0 - a;
        self.acc_ll = one_minus_a * self.acc_ll + a * (l * l);
        self.acc_rr = one_minus_a * self.acc_rr + a * (r * r);
        self.acc_lr = one_minus_a * self.acc_lr + a * (l * r);
        self.acc_mid = one_minus_a * self.acc_mid + a * (mid * mid);
        self.acc_side = one_minus_a * self.acc_side + a * (side * side);
    }

    pub fn metrics(&self) -> StereoPhaseMetrics {
        let denom_sq = self.acc_ll * self.acc_rr;
        let correlation = if denom_sq > ENERGY_EPSILON {
            (self.acc_lr / denom_sq.sqrt()).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let total = self.acc_mid + self.acc_side;
        let side_to_mid_ratio = if self.acc_mid > ENERGY_EPSILON {
            self.acc_side / self.acc_mid
        } else if self.acc_side > ENERGY_EPSILON {
            f64::MAX
        } else {
            0.0
        };
        let side_to_total_ratio = if total > ENERGY_EPSILON {
            (self.acc_side / total).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mid_side_balance_db =
            if self.acc_mid <= ENERGY_EPSILON && self.acc_side <= ENERGY_EPSILON {
                0.0
            } else if self.acc_mid <= ENERGY_EPSILON {
                60.0
            } else if self.acc_side <= ENERGY_EPSILON {
                -60.0
            } else {
                (10.0 * (self.acc_side / self.acc_mid).log10()).clamp(-60.0, 60.0)
            };
        StereoPhaseMetrics {
            correlation: normalize_zero(correlation),
            mid_energy: normalize_zero(self.acc_mid),
            side_energy: normalize_zero(self.acc_side),
            side_to_mid_ratio: normalize_zero(side_to_mid_ratio),
            side_to_total_ratio: normalize_zero(side_to_total_ratio),
            mid_side_balance_db: normalize_zero(mid_side_balance_db),
        }
    }
}

pub fn measure_stereo_phase(left: &[f64], right: &[f64]) -> (StereoPhaseMetrics, u64) {
    let len = if left.len() < right.len() {
        left.len()
    } else {
        right.len()
    };
    if len == 0 {
        return (StereoPhaseMetrics::default(), 0);
    }
    let mut sum_ll = 0.0;
    let mut sum_rr = 0.0;
    let mut sum_lr = 0.0;
    let mut sum_mid = 0.0;
    let mut sum_side = 0.0;
    let mut non_finite = 0_u64;
    let mut i = 0;
    while i < len {
        let (l, bad_l) = sanitize_sample(left[i]);
        let (r, bad_r) = sanitize_sample(right[i]);
        if bad_l {
            non_finite = non_finite.saturating_add(1);
        }
        if bad_r {
            non_finite = non_finite.saturating_add(1);
        }
        let mid = (l + r) * FRAC_1_SQRT_2;
        let side = (l - r) * FRAC_1_SQRT_2;
        sum_ll += l * l;
        sum_rr += r * r;
        sum_lr += l * r;
        sum_mid += mid * mid;
        sum_side += side * side;
        i += 1;
    }
    let inv = 1.0 / (len as f64);
    let mean_ll = sum_ll * inv;
    let mean_rr = sum_rr * inv;
    let mean_lr = sum_lr * inv;
    let mean_mid = sum_mid * inv;
    let mean_side = sum_side * inv;
    let denom_sq = mean_ll * mean_rr;
    let correlation = if denom_sq > ENERGY_EPSILON {
        (mean_lr / denom_sq.sqrt()).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let total = mean_mid + mean_side;
    let side_to_mid_ratio = if mean_mid > ENERGY_EPSILON {
        mean_side / mean_mid
    } else if mean_side > ENERGY_EPSILON {
        f64::MAX
    } else {
        0.0
    };
    let side_to_total_ratio = if total > ENERGY_EPSILON {
        (mean_side / total).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mid_side_balance_db = if mean_mid <= ENERGY_EPSILON && mean_side <= ENERGY_EPSILON {
        0.0
    } else if mean_mid <= ENERGY_EPSILON {
        60.0
    } else if mean_side <= ENERGY_EPSILON {
        -60.0
    } else {
        (10.0 * (mean_side / mean_mid).log10()).clamp(-60.0, 60.0)
    };
    (
        StereoPhaseMetrics {
            correlation: normalize_zero(correlation),
            mid_energy: normalize_zero(mean_mid),
            side_energy: normalize_zero(mean_side),
            side_to_mid_ratio: normalize_zero(side_to_mid_ratio),
            side_to_total_ratio: normalize_zero(side_to_total_ratio),
            mid_side_balance_db: normalize_zero(mid_side_balance_db),
        },
        non_finite,
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasterAbMatcher {
    config: MasterAbConfig,
    program_meter: SlidingLoudnessMeter,
    reference_meter: SlidingLoudnessMeter,
    program_phase: PhaseCorrelationMeter,
    reference_phase: PhaseCorrelationMeter,
    target_source: AbSource,
    mix_position: f64,
    crossfade_step: f64,
    current_match_gain_linear: f64,
    target_match_gain_linear: f64,
    gain_smooth_alpha: f64,
    non_finite_count: u64,
}

impl MasterAbMatcher {
    pub fn new(config: MasterAbConfig) -> Result<Self, MasterAbError> {
        config.validate()?;
        let program_meter = SlidingLoudnessMeter::new(config.sample_rate_hz)?;
        let reference_meter = SlidingLoudnessMeter::new(config.sample_rate_hz)?;
        let program_phase =
            PhaseCorrelationMeter::new(config.sample_rate_hz, DEFAULT_PHASE_WINDOW_MS)?;
        let reference_phase =
            PhaseCorrelationMeter::new(config.sample_rate_hz, DEFAULT_PHASE_WINDOW_MS)?;
        let crossfade_step = compute_crossfade_step(config.sample_rate_hz, config.crossfade_ms);
        let gain_smooth_alpha =
            compute_smoothing_alpha(config.sample_rate_hz, config.gain_smoothing_ms);
        Ok(Self {
            config,
            program_meter,
            reference_meter,
            program_phase,
            reference_phase,
            target_source: AbSource::Program,
            mix_position: 0.0,
            crossfade_step,
            current_match_gain_linear: 1.0,
            target_match_gain_linear: 1.0,
            gain_smooth_alpha,
            non_finite_count: 0,
        })
    }

    pub fn reset(&mut self) {
        self.program_meter.reset();
        self.reference_meter.reset();
        self.program_phase.reset();
        self.reference_phase.reset();
        self.mix_position = match self.target_source {
            AbSource::Program => 0.0,
            AbSource::Reference => 1.0,
        };
        self.current_match_gain_linear = 1.0;
        self.target_match_gain_linear = 1.0;
        self.non_finite_count = 0;
    }

    pub fn set_source(&mut self, source: AbSource) {
        self.target_source = source;
    }

    pub fn source(&self) -> AbSource {
        self.target_source
    }

    pub fn set_loudness_match_enabled(&mut self, enabled: bool) {
        self.config.loudness_match_enabled = enabled;
        self.update_target_match_gain();
    }

    pub fn set_crossfade_ms(&mut self, crossfade_ms: f64) -> Result<(), MasterAbError> {
        if !crossfade_ms.is_finite()
            || crossfade_ms < MIN_CROSSFADE_MS
            || crossfade_ms > MAX_CROSSFADE_MS
        {
            return Err(MasterAbError::InvalidCrossfadeMs(crossfade_ms));
        }
        self.config.crossfade_ms = crossfade_ms;
        self.crossfade_step = compute_crossfade_step(self.config.sample_rate_hz, crossfade_ms);
        Ok(())
    }

    pub fn set_max_match_gain_db(&mut self, max_match_gain_db: f64) -> Result<(), MasterAbError> {
        if !max_match_gain_db.is_finite()
            || max_match_gain_db < 0.0
            || max_match_gain_db > MAX_MATCH_GAIN_LIMIT_DB
        {
            return Err(MasterAbError::InvalidMaxMatchGainDb(max_match_gain_db));
        }
        self.config.max_match_gain_db = max_match_gain_db;
        self.update_target_match_gain();
        Ok(())
    }

    pub fn non_finite_count(&self) -> u64 {
        self.non_finite_count
    }

    fn update_target_match_gain(&mut self) {
        if !self.config.loudness_match_enabled {
            self.target_match_gain_linear = 1.0;
            return;
        }
        let prog = self.program_meter.short_term_lufs();
        let refe = self.reference_meter.short_term_lufs();
        if prog <= ABSOLUTE_GATE_LUFS || refe <= ABSOLUTE_GATE_LUFS {
            self.target_match_gain_linear = 1.0;
            return;
        }
        let delta_db = (prog - refe).clamp(
            -self.config.max_match_gain_db,
            self.config.max_match_gain_db,
        );
        self.target_match_gain_linear = db_to_linear(delta_db);
    }

    #[inline]
    pub fn process_frame(&mut self, a_l: f64, a_r: f64, b_l: f64, b_r: f64) -> (f64, f64) {
        let (clean_al, bad_al) = sanitize_sample(a_l);
        let (clean_ar, bad_ar) = sanitize_sample(a_r);
        let (clean_bl, bad_bl) = sanitize_sample(b_l);
        let (clean_br, bad_br) = sanitize_sample(b_r);
        let bad_count = (bad_al as u64) + (bad_ar as u64) + (bad_bl as u64) + (bad_br as u64);
        if bad_count > 0 {
            self.non_finite_count = self.non_finite_count.saturating_add(bad_count);
        }

        self.program_meter.push_stereo(clean_al, clean_ar);
        self.reference_meter.push_stereo(clean_bl, clean_br);
        self.program_phase.push_stereo(clean_al, clean_ar);
        self.reference_phase.push_stereo(clean_bl, clean_br);

        self.update_target_match_gain();
        let alpha = self.gain_smooth_alpha;
        self.current_match_gain_linear +=
            alpha * (self.target_match_gain_linear - self.current_match_gain_linear);

        let target_mix = match self.target_source {
            AbSource::Program => 0.0,
            AbSource::Reference => 1.0,
        };
        if self.mix_position < target_mix {
            let next = self.mix_position + self.crossfade_step;
            self.mix_position = if next > target_mix { target_mix } else { next };
        } else if self.mix_position > target_mix {
            let next = self.mix_position - self.crossfade_step;
            self.mix_position = if next < target_mix { target_mix } else { next };
        }

        let theta = self.mix_position * (PI * 0.5);
        let gain_a = theta.cos();
        let gain_b = theta.sin() * self.current_match_gain_linear;

        let out_l = normalize_zero(clean_al * gain_a + clean_bl * gain_b);
        let out_r = normalize_zero(clean_ar * gain_a + clean_br * gain_b);
        let (final_l, _) = sanitize_sample(out_l);
        let (final_r, _) = sanitize_sample(out_r);
        (normalize_zero(final_l), normalize_zero(final_r))
    }

    pub fn process_block(
        &mut self,
        a_l: &[f64],
        a_r: &[f64],
        b_l: &[f64],
        b_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), MasterAbError> {
        let n = a_l.len();
        if a_r.len() != n || b_l.len() != n || b_r.len() != n {
            return Err(MasterAbError::BufferLengthMismatch {
                left_a: n,
                right_a: a_r.len(),
                left_b: b_l.len(),
                right_b: b_r.len(),
            });
        }
        if out_l.len() != n || out_r.len() != n {
            return Err(MasterAbError::OutputLengthMismatch {
                expected: n,
                actual_left: out_l.len(),
                actual_right: out_r.len(),
            });
        }
        let mut i = 0;
        while i < n {
            let (l, r) = self.process_frame(a_l[i], a_r[i], b_l[i], b_r[i]);
            out_l[i] = l;
            out_r[i] = r;
            i += 1;
        }
        Ok(())
    }

    pub fn snapshot(&self) -> MasterAbSnapshot {
        let match_gain_linear = self.current_match_gain_linear;
        let match_gain_db = normalize_zero(linear_to_db(match_gain_linear));
        MasterAbSnapshot {
            program_momentary_lufs: self.program_meter.momentary_lufs(),
            program_short_term_lufs: self.program_meter.short_term_lufs(),
            reference_momentary_lufs: self.reference_meter.momentary_lufs(),
            reference_short_term_lufs: self.reference_meter.short_term_lufs(),
            match_gain_db,
            match_gain_linear,
            active_source: self.target_source,
            mix_position: self.mix_position,
            program_phase: self.program_phase.metrics(),
            reference_phase: self.reference_phase.metrics(),
            non_finite_sanitized_count: self.non_finite_count,
        }
    }
}

fn compute_crossfade_step(sample_rate_hz: u32, crossfade_ms: f64) -> f64 {
    if crossfade_ms <= 0.0 {
        return 1.0;
    }
    let frames = (sample_rate_hz as f64) * (crossfade_ms * 0.001);
    if frames <= 1.0 { 1.0 } else { 1.0 / frames }
}

fn compute_smoothing_alpha(sample_rate_hz: u32, smoothing_ms: f64) -> f64 {
    let tau_frames = (sample_rate_hz as f64) * (smoothing_ms * 0.001);
    if tau_frames <= 1.0 {
        1.0
    } else {
        (1.0 - (-1.0 / tau_frames).exp()).clamp(1.0e-6, 1.0)
    }
}
