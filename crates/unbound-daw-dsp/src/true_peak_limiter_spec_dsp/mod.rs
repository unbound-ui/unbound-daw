use core::error::Error;
use core::fmt;

pub const OVERSAMPLE_FACTOR: usize = 4;
pub const POLYPHASE_TAPS_PER_PHASE: usize = 12;
pub const MAX_LOOKAHEAD_SAMPLES: usize = 1024;
const WINDOW_RING_CAP: usize = MAX_LOOKAHEAD_SAMPLES + 2;

pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
pub const MIN_CEILING_DBTP: f32 = -24.0;
pub const MAX_CEILING_DBTP: f32 = 0.0;
pub const MIN_INPUT_GAIN_DB: f32 = -24.0;
pub const MAX_INPUT_GAIN_DB: f32 = 24.0;
pub const MIN_LOOKAHEAD_MS: f32 = 0.0;
pub const MAX_LOOKAHEAD_MS: f32 = 5.0;
pub const MIN_RELEASE_MS: f32 = 5.0;
pub const MAX_RELEASE_MS: f32 = 2_000.0;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-30;
pub const FLOOR_DBTP: f32 = -144.0;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

const BS1770_PHASE_TAPS: [[f32; POLYPHASE_TAPS_PER_PHASE]; OVERSAMPLE_FACTOR] = [
    [
        0.001_706_279_2,
        0.010_968_925,
        -0.019_622_186,
        0.033_150_513,
        -0.059_354_056,
        0.137_111_53,
        0.970_627_8,
        -0.102_132_85,
        0.047_531_99,
        -0.026_569_168,
        0.014_868_984,
        -0.008_287_629,
    ],
    [
        -0.004_290_443,
        0.014_811_648,
        -0.028_519_023,
        0.049_867_32,
        -0.095_682_25,
        0.299_135_6,
        0.869_555_23,
        -0.165_204_85,
        0.087_130_51,
        -0.050_540_04,
        0.028_662_754,
        -0.004_926_454_7,
    ],
    [
        -0.008_310_426,
        0.026_642_362,
        -0.050_599_296,
        0.087_232_52,
        -0.165_398_26,
        0.601_009_13,
        0.601_009_13,
        -0.165_398_26,
        0.087_232_52,
        -0.050_599_296,
        0.026_642_362,
        -0.008_310_426,
    ],
    [
        -0.004_926_454_7,
        0.028_662_754,
        -0.050_540_04,
        0.087_130_51,
        -0.165_204_85,
        0.869_555_23,
        0.299_135_6,
        -0.095_682_25,
        0.049_867_32,
        -0.028_519_023,
        0.014_811_648,
        -0.004_290_443,
    ],
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LimiterError {
    InvalidSampleRate { value: u32 },
    InvalidCeilingDbTp { value: f32 },
    InvalidInputGainDb { value: f32 },
    InvalidLookaheadMs { value: f32 },
    LookaheadBufferOverflow { required: usize, max: usize },
    InvalidReleaseMs { value: f32 },
    InvalidAdaptiveStrength { value: f32 },
    InvalidStereoLink { value: f32 },
    BufferLengthMismatch { left: usize, right: usize },
}

impl fmt::Display for LimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率超出允许范围：{value} 赫兹，必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} 赫兹之间"
                )
            }
            Self::InvalidCeilingDbTp { value } => {
                write!(
                    f,
                    "天花板电平超出允许范围：{value}，必须为有限值且位于 {MIN_CEILING_DBTP} 至 {MAX_CEILING_DBTP} 分贝之间"
                )
            }
            Self::InvalidInputGainDb { value } => {
                write!(
                    f,
                    "输入增益超出允许范围：{value}，必须为有限值且位于 {MIN_INPUT_GAIN_DB} 至 {MAX_INPUT_GAIN_DB} 分贝之间"
                )
            }
            Self::InvalidLookaheadMs { value } => {
                write!(
                    f,
                    "前瞻时间超出允许范围：{value} 毫秒，必须为有限值且位于 {MIN_LOOKAHEAD_MS} 至 {MAX_LOOKAHEAD_MS} 毫秒之间"
                )
            }
            Self::LookaheadBufferOverflow { required, max } => {
                write!(
                    f,
                    "前瞻缓冲采样数超出上限：需要 {required} 个采样点，最大允许 {max} 个采样点"
                )
            }
            Self::InvalidReleaseMs { value } => {
                write!(
                    f,
                    "释放时间超出允许范围：{value} 毫秒，必须为有限值且位于 {MIN_RELEASE_MS} 至 {MAX_RELEASE_MS} 毫秒之间"
                )
            }
            Self::InvalidAdaptiveStrength { value } => {
                write!(
                    f,
                    "自适应释放强度超出允许范围：{value}，必须为有限值且位于 0.0 至 1.0 之间"
                )
            }
            Self::InvalidStereoLink { value } => {
                write!(
                    f,
                    "立体声联动系数超出允许范围：{value}，必须为有限值且位于 0.0 至 1.0 之间"
                )
            }
            Self::BufferLengthMismatch { left, right } => {
                write!(
                    f,
                    "左右声道缓冲长度不一致：左声道 {left} 个采样点，右声道 {right} 个采样点"
                )
            }
        }
    }
}

impl Error for LimiterError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimiterConfig {
    pub sample_rate_hz: u32,
    pub ceiling_dbtp: f32,
    pub input_gain_db: f32,
    pub lookahead_ms: f32,
    pub release_ms: f32,
    pub adaptive_release_strength: f32,
    pub stereo_link: f32,
}

impl LimiterConfig {
    pub fn default_mastering(sample_rate_hz: u32) -> Self {
        Self {
            sample_rate_hz,
            ceiling_dbtp: -1.0,
            input_gain_db: 0.0,
            lookahead_ms: 2.0,
            release_ms: 120.0,
            adaptive_release_strength: 0.65,
            stereo_link: 1.0,
        }
    }

    pub fn validate(&self) -> Result<usize, LimiterError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(LimiterError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.ceiling_dbtp.is_finite()
            || self.ceiling_dbtp < MIN_CEILING_DBTP
            || self.ceiling_dbtp > MAX_CEILING_DBTP
        {
            return Err(LimiterError::InvalidCeilingDbTp {
                value: self.ceiling_dbtp,
            });
        }
        if !self.input_gain_db.is_finite()
            || self.input_gain_db < MIN_INPUT_GAIN_DB
            || self.input_gain_db > MAX_INPUT_GAIN_DB
        {
            return Err(LimiterError::InvalidInputGainDb {
                value: self.input_gain_db,
            });
        }
        if !self.lookahead_ms.is_finite()
            || self.lookahead_ms < MIN_LOOKAHEAD_MS
            || self.lookahead_ms > MAX_LOOKAHEAD_MS
        {
            return Err(LimiterError::InvalidLookaheadMs {
                value: self.lookahead_ms,
            });
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(LimiterError::InvalidReleaseMs {
                value: self.release_ms,
            });
        }
        if !self.adaptive_release_strength.is_finite()
            || self.adaptive_release_strength < 0.0
            || self.adaptive_release_strength > 1.0
        {
            return Err(LimiterError::InvalidAdaptiveStrength {
                value: self.adaptive_release_strength,
            });
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(LimiterError::InvalidStereoLink {
                value: self.stereo_link,
            });
        }
        let samples_f = (self.lookahead_ms * 0.001) * (self.sample_rate_hz as f32);
        let lookahead_samples = if samples_f <= 0.0 {
            0
        } else {
            (samples_f + 0.5) as usize
        };
        if lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(LimiterError::LookaheadBufferOverflow {
                required: lookahead_samples,
                max: MAX_LOOKAHEAD_SAMPLES,
            });
        }
        Ok(lookahead_samples)
    }
}

pub fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample.abs() < DENORMAL_FLUSH_THRESHOLD {
        if sample != 0.0 || sample.is_sign_negative() {
            return (0.0, sample != 0.0);
        }
        return (0.0, false);
    }
    (sample, false)
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    10.0_f32.powf(db * 0.05)
}

pub fn linear_to_db(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= 0.0 {
        return FLOOR_DBTP;
    }
    let db = 20.0 * linear.log10();
    if db < FLOOR_DBTP { FLOOR_DBTP } else { db }
}

pub fn fnv1a64_update_f32(mut hash: u64, sample: f32) -> u64 {
    let (clean, _) = sanitize_sample(sample);
    let canonical = if clean == 0.0 { 0.0_f32 } else { clean };
    for byte in canonical.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn compute_stereo_fnv1a64(left: &[f32], right: &[f32]) -> Result<u64, LimiterError> {
    if left.len() != right.len() {
        return Err(LimiterError::BufferLengthMismatch {
            left: left.len(),
            right: right.len(),
        });
    }
    let mut hash = FNV1A_64_OFFSET_BASIS;
    let mut idx = 0usize;
    while idx < left.len() {
        hash = fnv1a64_update_f32(hash, left[idx]);
        hash = fnv1a64_update_f32(hash, right[idx]);
        idx += 1;
    }
    Ok(hash)
}

#[derive(Clone, Debug)]
pub struct TruePeakEstimator4x {
    history: [f32; POLYPHASE_TAPS_PER_PHASE],
    write_pos: usize,
    peak_linear: f32,
}

impl Default for TruePeakEstimator4x {
    fn default() -> Self {
        Self::new()
    }
}

impl TruePeakEstimator4x {
    pub fn new() -> Self {
        Self {
            history: [0.0; POLYPHASE_TAPS_PER_PHASE],
            write_pos: 0,
            peak_linear: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.history = [0.0; POLYPHASE_TAPS_PER_PHASE];
        self.write_pos = 0;
        self.peak_linear = 0.0;
    }

    pub fn process_sample(&mut self, sample: f32) -> f32 {
        let (clean, _) = sanitize_sample(sample);
        self.history[self.write_pos] = clean;
        let mut max_abs = clean.abs();
        let mut phase = 0usize;
        while phase < OVERSAMPLE_FACTOR {
            let mut acc = 0.0_f32;
            let mut tap = 0usize;
            while tap < POLYPHASE_TAPS_PER_PHASE {
                let idx =
                    (self.write_pos + POLYPHASE_TAPS_PER_PHASE - tap) % POLYPHASE_TAPS_PER_PHASE;
                acc += self.history[idx] * BS1770_PHASE_TAPS[phase][tap];
                tap += 1;
            }
            let (interp_clean, _) = sanitize_sample(acc);
            let abs_val = interp_clean.abs();
            if abs_val > max_abs {
                max_abs = abs_val;
            }
            phase += 1;
        }
        self.write_pos = (self.write_pos + 1) % POLYPHASE_TAPS_PER_PHASE;
        if max_abs > self.peak_linear {
            self.peak_linear = max_abs;
        }
        max_abs
    }

    pub fn peak_linear(&self) -> f32 {
        self.peak_linear
    }

    pub fn peak_dbtp(&self) -> f32 {
        linear_to_db(self.peak_linear)
    }
}

#[derive(Clone, Debug)]
struct MinWindowDeque {
    indices: [u64; WINDOW_RING_CAP],
    values: [f32; WINDOW_RING_CAP],
    head: usize,
    tail: usize,
    len: usize,
}

impl MinWindowDeque {
    fn new() -> Self {
        Self {
            indices: [0; WINDOW_RING_CAP],
            values: [1.0; WINDOW_RING_CAP],
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.len = 0;
    }

    fn push(&mut self, index: u64, value: f32, window_len: usize) {
        let min_valid = index.saturating_sub(window_len as u64);
        while self.len > 0 && self.indices[self.head] < min_valid {
            self.head = (self.head + 1) % WINDOW_RING_CAP;
            self.len -= 1;
        }
        while self.len > 0 {
            let back = (self.tail + WINDOW_RING_CAP - 1) % WINDOW_RING_CAP;
            if self.values[back] >= value {
                self.tail = back;
                self.len -= 1;
            } else {
                break;
            }
        }
        self.indices[self.tail] = index;
        self.values[self.tail] = value;
        self.tail = (self.tail + 1) % WINDOW_RING_CAP;
        self.len += 1;
    }

    fn current_min(&self) -> f32 {
        if self.len == 0 {
            1.0
        } else {
            self.values[self.head]
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimiterTelemetry {
    pub frames_processed: u64,
    pub max_input_true_peak_dbtp: f32,
    pub max_output_true_peak_dbtp: f32,
    pub max_gain_reduction_db: f32,
    pub current_gain_reduction_db: f32,
    pub current_release_coeff: f32,
    pub sanitized_sample_count: u64,
    pub ceiling_clamp_count: u64,
    pub output_fnv1a64: u64,
}

impl Default for LimiterTelemetry {
    fn default() -> Self {
        Self {
            frames_processed: 0,
            max_input_true_peak_dbtp: FLOOR_DBTP,
            max_output_true_peak_dbtp: FLOOR_DBTP,
            max_gain_reduction_db: 0.0,
            current_gain_reduction_db: 0.0,
            current_release_coeff: 0.0,
            sanitized_sample_count: 0,
            ceiling_clamp_count: 0,
            output_fnv1a64: FNV1A_64_OFFSET_BASIS,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TruePeakLimiterSpecDsp {
    config: LimiterConfig,
    lookahead_samples: usize,
    input_gain_lin: f32,
    ceiling_lin: f32,
    attack_coeff: f32,
    slow_tracker_coeff: f32,
    delay_l: [f32; MAX_LOOKAHEAD_SAMPLES + 1],
    delay_r: [f32; MAX_LOOKAHEAD_SAMPLES + 1],
    write_pos: usize,
    in_est_l: TruePeakEstimator4x,
    in_est_r: TruePeakEstimator4x,
    out_est_l: TruePeakEstimator4x,
    out_est_r: TruePeakEstimator4x,
    deque_l: MinWindowDeque,
    deque_r: MinWindowDeque,
    env_l: f32,
    env_r: f32,
    slow_gr_l: f32,
    slow_gr_r: f32,
    frame_counter: u64,
    max_input_tp_lin: f32,
    max_output_tp_lin: f32,
    max_gr_db: f32,
    current_gr_db: f32,
    current_release_coeff: f32,
    sanitized_count: u64,
    clamp_count: u64,
    output_hash: u64,
}

impl TruePeakLimiterSpecDsp {
    pub fn new(config: LimiterConfig) -> Result<Self, LimiterError> {
        let lookahead_samples = config.validate()?;
        let (attack_coeff, slow_tracker_coeff) =
            compute_time_coeffs(config.sample_rate_hz, lookahead_samples, config.release_ms);
        Ok(Self {
            config,
            lookahead_samples,
            input_gain_lin: db_to_linear(config.input_gain_db),
            ceiling_lin: db_to_linear(config.ceiling_dbtp),
            attack_coeff,
            slow_tracker_coeff,
            delay_l: [0.0; MAX_LOOKAHEAD_SAMPLES + 1],
            delay_r: [0.0; MAX_LOOKAHEAD_SAMPLES + 1],
            write_pos: 0,
            in_est_l: TruePeakEstimator4x::new(),
            in_est_r: TruePeakEstimator4x::new(),
            out_est_l: TruePeakEstimator4x::new(),
            out_est_r: TruePeakEstimator4x::new(),
            deque_l: MinWindowDeque::new(),
            deque_r: MinWindowDeque::new(),
            env_l: 1.0,
            env_r: 1.0,
            slow_gr_l: 0.0,
            slow_gr_r: 0.0,
            frame_counter: 0,
            max_input_tp_lin: 0.0,
            max_output_tp_lin: 0.0,
            max_gr_db: 0.0,
            current_gr_db: 0.0,
            current_release_coeff: 0.0,
            sanitized_count: 0,
            clamp_count: 0,
            output_hash: FNV1A_64_OFFSET_BASIS,
        })
    }

    pub fn reconfigure(&mut self, config: LimiterConfig) -> Result<(), LimiterError> {
        let lookahead_samples = config.validate()?;
        let (attack_coeff, slow_tracker_coeff) =
            compute_time_coeffs(config.sample_rate_hz, lookahead_samples, config.release_ms);
        self.config = config;
        self.lookahead_samples = lookahead_samples;
        self.input_gain_lin = db_to_linear(config.input_gain_db);
        self.ceiling_lin = db_to_linear(config.ceiling_dbtp);
        self.attack_coeff = attack_coeff;
        self.slow_tracker_coeff = slow_tracker_coeff;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_l = [0.0; MAX_LOOKAHEAD_SAMPLES + 1];
        self.delay_r = [0.0; MAX_LOOKAHEAD_SAMPLES + 1];
        self.write_pos = 0;
        self.in_est_l.reset();
        self.in_est_r.reset();
        self.out_est_l.reset();
        self.out_est_r.reset();
        self.deque_l.reset();
        self.deque_r.reset();
        self.env_l = 1.0;
        self.env_r = 1.0;
        self.slow_gr_l = 0.0;
        self.slow_gr_r = 0.0;
        self.frame_counter = 0;
        self.max_input_tp_lin = 0.0;
        self.max_output_tp_lin = 0.0;
        self.max_gr_db = 0.0;
        self.current_gr_db = 0.0;
        self.current_release_coeff = 0.0;
        self.sanitized_count = 0;
        self.clamp_count = 0;
        self.output_hash = FNV1A_64_OFFSET_BASIS;
    }

    pub fn config(&self) -> LimiterConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.lookahead_samples
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> [f32; 2] {
        let (clean_l, dirty_l) = sanitize_sample(left);
        let (clean_r, dirty_r) = sanitize_sample(right);
        if dirty_l {
            self.sanitized_count += 1;
        }
        if dirty_r {
            self.sanitized_count += 1;
        }

        let (drive_l, ovf_l) = sanitize_sample(clean_l * self.input_gain_lin);
        let (drive_r, ovf_r) = sanitize_sample(clean_r * self.input_gain_lin);
        if ovf_l {
            self.sanitized_count += 1;
        }
        if ovf_r {
            self.sanitized_count += 1;
        }

        let tp_l = self.in_est_l.process_sample(drive_l);
        let tp_r = self.in_est_r.process_sample(drive_r);
        let max_tp = tp_l.max(tp_r);
        if max_tp > self.max_input_tp_lin {
            self.max_input_tp_lin = max_tp;
        }

        let link = self.config.stereo_link;
        let det_l = tp_l + link * (max_tp - tp_l);
        let det_r = tp_r + link * (max_tp - tp_r);

        let target_l = if det_l > self.ceiling_lin {
            (self.ceiling_lin / det_l).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let target_r = if det_r > self.ceiling_lin {
            (self.ceiling_lin / det_r).clamp(0.0, 1.0)
        } else {
            1.0
        };

        let ring_len = MAX_LOOKAHEAD_SAMPLES + 1;
        self.delay_l[self.write_pos] = drive_l;
        self.delay_r[self.write_pos] = drive_r;
        let read_pos = (self.write_pos + ring_len - self.lookahead_samples) % ring_len;
        let del_l = self.delay_l[read_pos];
        let del_r = self.delay_r[read_pos];
        self.write_pos = (self.write_pos + 1) % ring_len;

        let idx = self.frame_counter;
        self.deque_l.push(idx, target_l, self.lookahead_samples);
        self.deque_r.push(idx, target_r, self.lookahead_samples);
        let req_l = self.deque_l.current_min();
        let req_r = self.deque_r.current_min();

        let (next_env_l, next_slow_l, rel_coeff_l) = update_envelope(
            self.env_l,
            self.slow_gr_l,
            req_l,
            del_l.abs(),
            self.ceiling_lin,
            self.attack_coeff,
            self.slow_tracker_coeff,
            self.config.release_ms,
            self.config.adaptive_release_strength,
            self.config.sample_rate_hz,
        );
        let (next_env_r, next_slow_r, rel_coeff_r) = update_envelope(
            self.env_r,
            self.slow_gr_r,
            req_r,
            del_r.abs(),
            self.ceiling_lin,
            self.attack_coeff,
            self.slow_tracker_coeff,
            self.config.release_ms,
            self.config.adaptive_release_strength,
            self.config.sample_rate_hz,
        );
        self.env_l = next_env_l;
        self.env_r = next_env_r;
        self.slow_gr_l = next_slow_l;
        self.slow_gr_r = next_slow_r;
        self.current_release_coeff = rel_coeff_l.max(rel_coeff_r);

        let mut out_l = del_l * self.env_l;
        let mut out_r = del_r * self.env_r;
        if out_l > self.ceiling_lin {
            out_l = self.ceiling_lin;
            self.clamp_count += 1;
        } else if out_l < -self.ceiling_lin {
            out_l = -self.ceiling_lin;
            self.clamp_count += 1;
        }
        if out_r > self.ceiling_lin {
            out_r = self.ceiling_lin;
            self.clamp_count += 1;
        } else if out_r < -self.ceiling_lin {
            out_r = -self.ceiling_lin;
            self.clamp_count += 1;
        }

        let (final_l, _) = sanitize_sample(out_l);
        let (final_r, _) = sanitize_sample(out_r);

        let out_tp_l = self.out_est_l.process_sample(final_l);
        let out_tp_r = self.out_est_r.process_sample(final_r);
        let out_tp = out_tp_l.max(out_tp_r);
        if out_tp > self.max_output_tp_lin {
            self.max_output_tp_lin = out_tp;
        }

        let min_env = self.env_l.min(self.env_r);
        let gr_db = if min_env < 1.0 {
            -linear_to_db(min_env)
        } else {
            0.0
        };
        self.current_gr_db = gr_db;
        if gr_db > self.max_gr_db {
            self.max_gr_db = gr_db;
        }

        self.output_hash = fnv1a64_update_f32(self.output_hash, final_l);
        self.output_hash = fnv1a64_update_f32(self.output_hash, final_r);
        self.frame_counter += 1;

        [final_l, final_r]
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<LimiterTelemetry, LimiterError> {
        if left.len() != right.len() {
            return Err(LimiterError::BufferLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }
        let mut idx = 0usize;
        while idx < left.len() {
            let [out_l, out_r] = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(self.telemetry())
    }

    pub fn process_interleaved_in_place(&mut self, buffer: &mut [[f32; 2]]) -> LimiterTelemetry {
        let mut idx = 0usize;
        while idx < buffer.len() {
            let frame = buffer[idx];
            buffer[idx] = self.process_frame(frame[0], frame[1]);
            idx += 1;
        }
        self.telemetry()
    }

    pub fn telemetry(&self) -> LimiterTelemetry {
        LimiterTelemetry {
            frames_processed: self.frame_counter,
            max_input_true_peak_dbtp: linear_to_db(self.max_input_tp_lin),
            max_output_true_peak_dbtp: linear_to_db(self.max_output_tp_lin),
            max_gain_reduction_db: self.max_gr_db,
            current_gain_reduction_db: self.current_gr_db,
            current_release_coeff: self.current_release_coeff,
            sanitized_sample_count: self.sanitized_count,
            ceiling_clamp_count: self.clamp_count,
            output_fnv1a64: self.output_hash,
        }
    }
}

fn compute_time_coeffs(
    sample_rate_hz: u32,
    lookahead_samples: usize,
    release_ms: f32,
) -> (f32, f32) {
    let sr = sample_rate_hz as f32;
    let attack_coeff = if lookahead_samples == 0 {
        0.0
    } else {
        (-4.6 / (lookahead_samples as f32)).exp()
    };
    let slow_ms = (release_ms * 2.5).clamp(MIN_RELEASE_MS, MAX_RELEASE_MS * 4.0);
    let slow_tracker_coeff = (-1.0 / (slow_ms * 0.001 * sr)).exp();
    (attack_coeff, slow_tracker_coeff)
}

#[allow(clippy::too_many_arguments)]
fn update_envelope(
    env: f32,
    slow_gr: f32,
    req_gain: f32,
    delayed_abs: f32,
    ceiling_lin: f32,
    attack_coeff: f32,
    slow_tracker_coeff: f32,
    release_ms: f32,
    adaptive_strength: f32,
    sample_rate_hz: u32,
) -> (f32, f32, f32) {
    let delayed_guard = if delayed_abs > ceiling_lin {
        (ceiling_lin / delayed_abs).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let clamped_req = req_gain.min(delayed_guard);

    let (mut next_env, rel_coeff) = if clamped_req < env {
        let stepped = clamped_req + (env - clamped_req) * attack_coeff;
        (stepped.min(delayed_guard), 0.0)
    } else {
        let depth = (1.0 - env).clamp(0.0, 1.0);
        let adaptive_mult = 1.0 + adaptive_strength * (slow_gr * 2.5 + depth * 0.5);
        let effective_ms = (release_ms * adaptive_mult).clamp(MIN_RELEASE_MS, MAX_RELEASE_MS * 4.0);
        let coeff = (-1.0 / (effective_ms * 0.001 * (sample_rate_hz as f32))).exp();
        let stepped = clamped_req + (env - clamped_req) * coeff;
        (stepped.min(1.0), coeff)
    };

    if next_env < 0.0 || !next_env.is_finite() {
        next_env = 0.0;
    }
    if next_env > 1.0 {
        next_env = 1.0;
    }

    let inst_gr = (1.0 - next_env).clamp(0.0, 1.0);
    let next_slow = if inst_gr > slow_gr {
        inst_gr
    } else {
        inst_gr + (slow_gr - inst_gr) * slow_tracker_coeff
    };

    (next_env, next_slow, rel_coeff)
}

#[cfg(test)]
mod tests;
