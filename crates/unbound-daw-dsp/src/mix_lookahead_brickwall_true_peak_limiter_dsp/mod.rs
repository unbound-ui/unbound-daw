#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_CHANNELS: usize = 8;
const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const INTERP_TAPS: usize = 12;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_LOOKAHEAD_MS: f32 = 0.1;
const MAX_LOOKAHEAD_MS: f32 = 10.0;
const MIN_CEILING_DBTP: f32 = -24.0;
const MAX_CEILING_DBTP: f32 = 0.0;
const MIN_THRESHOLD_DB: f32 = -30.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 24.0;
const MIN_RELEASE_MS: f32 = 1.0;
const MAX_RELEASE_MS: f32 = 2_000.0;
const MIN_HOLD_MS: f32 = 0.0;
const MAX_HOLD_MS: f32 = 50.0;
const FLOOR_DB: f32 = -120.0;
const FLOOR_LINEAR: f32 = 1.0e-6;
const LN_2: f32 = core::f32::consts::LN_2;
const INV_LN_2: f32 = core::f32::consts::LOG2_E;
const LN_10_OVER_20: f32 = 0.115_129_255;
const TWENTY_OVER_LN_10: f32 = 8.685_889_6;

const PHASE_0: [f32; INTERP_TAPS] = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];

const PHASE_1: [f32; INTERP_TAPS] = [
    0.001_708_984_4,
    -0.011_474_609,
    0.036_865_234,
    -0.092_285_156,
    0.228_515_63,
    0.916_503_9,
    -0.101_074_22,
    0.034_667_97,
    -0.014_160_156,
    0.004_150_390_6,
    -0.000_976_562_5,
    0.000_244_140_63,
];

const PHASE_2: [f32; INTERP_TAPS] = [
    0.002_197_265_6,
    -0.013_916_016,
    0.045_898_438,
    -0.119_140_625,
    0.584_960_94,
    0.584_960_94,
    -0.119_140_625,
    0.045_898_438,
    -0.013_916_016,
    0.002_197_265_6,
    0.0,
    0.0,
];

const PHASE_3: [f32; INTERP_TAPS] = [
    0.000_244_140_63,
    -0.000_976_562_5,
    0.004_150_390_6,
    -0.014_160_156,
    0.034_667_97,
    -0.101_074_22,
    0.916_503_9,
    0.228_515_63,
    -0.092_285_156,
    0.036_865_234,
    -0.011_474_609,
    0.001_708_984_4,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimiterError {
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidLookahead,
    InvalidCeiling,
    InvalidThreshold,
    InvalidInputDrive,
    InvalidRelease,
    InvalidHold,
    InvalidStereoLink,
    InvalidAutoReleaseBlend,
    InvalidOversampleFactor,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl LimiterError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 至 384000 Hz 之间",
            Self::InvalidChannelCount => "声道数必须在 1 至 8 之间",
            Self::InvalidLookahead => "前瞻时间必须为有限数值且位于 0.1 至 10.0 毫秒之间",
            Self::InvalidCeiling => "真峰值上限必须为有限数值且位于 -24.0 至 0.0 dBTP 之间",
            Self::InvalidThreshold => "门限必须为有限数值且位于 -30.0 至 0.0 dB 之间",
            Self::InvalidInputDrive => "输入驱动增益必须为有限数值且位于 -24.0 至 24.0 dB 之间",
            Self::InvalidRelease => "释放时间必须为有限数值且位于 1.0 至 2000.0 毫秒之间",
            Self::InvalidHold => "保持时间必须为有限数值且位于 0.0 至 50.0 毫秒之间",
            Self::InvalidStereoLink => "声道联动系数必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidAutoReleaseBlend => "自动释放混合系数必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidOversampleFactor => "过采样倍率仅支持 1、2 或 4",
            Self::BufferLengthMismatch => "输入与输出缓冲长度不一致或未与声道数对齐",
            Self::NonFiniteInput => "检测到非有限输入采样值",
        }
    }
}

impl fmt::Display for LimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversampleFactor {
    X1,
    X2,
    X4,
}

impl OversampleFactor {
    pub fn as_usize(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn try_from_u8(value: u8) -> Result<Self, LimiterError> {
        match value {
            1 => Ok(Self::X1),
            2 => Ok(Self::X2),
            4 => Ok(Self::X4),
            _ => Err(LimiterError::InvalidOversampleFactor),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseMode {
    Fixed,
    ProgramDependent,
    DualStage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimiterMode {
    Transparent,
    Aggressive,
    BroadcastSafe,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterConfig {
    pub sample_rate_hz: f32,
    pub channels: usize,
    pub input_drive_db: f32,
    pub threshold_db: f32,
    pub ceiling_dbtp: f32,
    pub lookahead_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub auto_release_blend: f32,
    pub stereo_link: f32,
    pub oversample: OversampleFactor,
    pub release_mode: ReleaseMode,
    pub mode: LimiterMode,
    pub dc_block_enabled: bool,
}

impl Default for LimiterConfig {
    fn default() -> Self {
        Self::default_mastering()
    }
}

impl LimiterConfig {
    pub fn default_mastering() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            channels: 2,
            input_drive_db: 0.0,
            threshold_db: -1.0,
            ceiling_dbtp: -1.0,
            lookahead_ms: 2.5,
            hold_ms: 0.5,
            release_ms: 80.0,
            auto_release_blend: 0.35,
            stereo_link: 1.0,
            oversample: OversampleFactor::X4,
            release_mode: ReleaseMode::ProgramDependent,
            mode: LimiterMode::Transparent,
            dc_block_enabled: true,
        }
    }

    pub fn default_broadcast() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            channels: 2,
            input_drive_db: 0.0,
            threshold_db: -2.0,
            ceiling_dbtp: -2.0,
            lookahead_ms: 3.0,
            hold_ms: 1.0,
            release_ms: 120.0,
            auto_release_blend: 0.5,
            stereo_link: 1.0,
            oversample: OversampleFactor::X4,
            release_mode: ReleaseMode::DualStage,
            mode: LimiterMode::BroadcastSafe,
            dc_block_enabled: true,
        }
    }

    pub fn default_transparent() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            channels: 2,
            input_drive_db: 0.0,
            threshold_db: -0.5,
            ceiling_dbtp: -0.3,
            lookahead_ms: 1.5,
            hold_ms: 0.2,
            release_ms: 60.0,
            auto_release_blend: 0.25,
            stereo_link: 0.85,
            oversample: OversampleFactor::X4,
            release_mode: ReleaseMode::Fixed,
            mode: LimiterMode::Transparent,
            dc_block_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), LimiterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(LimiterError::InvalidSampleRate);
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(LimiterError::InvalidChannelCount);
        }
        if !self.lookahead_ms.is_finite()
            || self.lookahead_ms < MIN_LOOKAHEAD_MS
            || self.lookahead_ms > MAX_LOOKAHEAD_MS
        {
            return Err(LimiterError::InvalidLookahead);
        }
        if !self.ceiling_dbtp.is_finite()
            || self.ceiling_dbtp < MIN_CEILING_DBTP
            || self.ceiling_dbtp > MAX_CEILING_DBTP
        {
            return Err(LimiterError::InvalidCeiling);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(LimiterError::InvalidThreshold);
        }
        if !self.input_drive_db.is_finite()
            || self.input_drive_db < MIN_DRIVE_DB
            || self.input_drive_db > MAX_DRIVE_DB
        {
            return Err(LimiterError::InvalidInputDrive);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(LimiterError::InvalidRelease);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(LimiterError::InvalidHold);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(LimiterError::InvalidStereoLink);
        }
        if !self.auto_release_blend.is_finite()
            || self.auto_release_blend < 0.0
            || self.auto_release_blend > 1.0
        {
            return Err(LimiterError::InvalidAutoReleaseBlend);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterTelemetry {
    pub input_peak_dbtp: f32,
    pub output_peak_dbtp: f32,
    pub max_gain_reduction_db: f32,
    pub current_gain_reduction_db: f32,
    pub latency_samples: usize,
    pub clipped_sample_count: u64,
    pub limited_sample_count: u64,
    pub processed_frames: u64,
    pub active_release_ms: f32,
    pub inter_sample_peak_detected: bool,
}

impl Default for LimiterTelemetry {
    fn default() -> Self {
        Self {
            input_peak_dbtp: FLOOR_DB,
            output_peak_dbtp: FLOOR_DB,
            max_gain_reduction_db: 0.0,
            current_gain_reduction_db: 0.0,
            latency_samples: 0,
            clipped_sample_count: 0,
            limited_sample_count: 0,
            processed_frames: 0,
            active_release_ms: 0.0,
            inter_sample_peak_detected: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct MonotonicPeakWindow {
    indices: [u64; MAX_LOOKAHEAD_SAMPLES],
    values: [f32; MAX_LOOKAHEAD_SAMPLES],
    head: usize,
    tail: usize,
    count: usize,
}

impl MonotonicPeakWindow {
    fn new() -> Self {
        Self {
            indices: [0; MAX_LOOKAHEAD_SAMPLES],
            values: [0.0; MAX_LOOKAHEAD_SAMPLES],
            head: 0,
            tail: 0,
            count: 0,
        }
    }

    fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.count = 0;
    }

    fn push(&mut self, index: u64, value: f32, window_len: usize) {
        let clamped_window = window_len.max(1).min(MAX_LOOKAHEAD_SAMPLES) as u64;
        while self.count > 0 {
            let back_idx = if self.tail == 0 {
                MAX_LOOKAHEAD_SAMPLES - 1
            } else {
                self.tail - 1
            };
            if self.values[back_idx] <= value {
                self.tail = back_idx;
                self.count -= 1;
            } else {
                break;
            }
        }
        if self.count == MAX_LOOKAHEAD_SAMPLES {
            self.head = (self.head + 1) % MAX_LOOKAHEAD_SAMPLES;
            self.count -= 1;
        }
        self.indices[self.tail] = index;
        self.values[self.tail] = value;
        self.tail = (self.tail + 1) % MAX_LOOKAHEAD_SAMPLES;
        self.count += 1;

        while self.count > 0 {
            let front_age = index.saturating_sub(self.indices[self.head]);
            if front_age >= clamped_window {
                self.head = (self.head + 1) % MAX_LOOKAHEAD_SAMPLES;
                self.count -= 1;
            } else {
                break;
            }
        }
    }

    fn current_max(&self) -> f32 {
        if self.count == 0 {
            0.0
        } else {
            self.values[self.head]
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct TruePeakDetector {
    history: [f32; INTERP_TAPS],
    write_pos: usize,
}

impl TruePeakDetector {
    fn new() -> Self {
        Self {
            history: [0.0; INTERP_TAPS],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.history = [0.0; INTERP_TAPS];
        self.write_pos = 0;
    }

    fn push_and_measure(&mut self, sample: f32, factor: OversampleFactor) -> (f32, f32) {
        self.history[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) % INTERP_TAPS;

        let sample_peak = abs_f32(sample);
        if matches!(factor, OversampleFactor::X1) {
            return (sample_peak, sample_peak);
        }

        let p0 = abs_f32(self.eval_phase(&PHASE_0));
        let p2 = abs_f32(self.eval_phase(&PHASE_2));
        let mut peak = max_f32(sample_peak, max_f32(p0, p2));

        if matches!(factor, OversampleFactor::X4) {
            let p1 = abs_f32(self.eval_phase(&PHASE_1));
            let p3 = abs_f32(self.eval_phase(&PHASE_3));
            peak = max_f32(peak, max_f32(p1, p3));
        }

        (sample_peak, peak)
    }

    fn eval_phase(&self, coeffs: &[f32; INTERP_TAPS]) -> f32 {
        let mut acc = 0.0_f32;
        let mut i = 0;
        while i < INTERP_TAPS {
            let idx = (self.write_pos + i) % INTERP_TAPS;
            acc += self.history[idx] * coeffs[i];
            i += 1;
        }
        acc
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    prev_in: f32,
    prev_out: f32,
    coeff: f32,
}

impl DcBlocker {
    fn new(sample_rate_hz: f32) -> Self {
        let mut blocker = Self {
            prev_in: 0.0,
            prev_out: 0.0,
            coeff: 0.995,
        };
        blocker.set_sample_rate(sample_rate_hz);
        blocker
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        let cutoff_hz = 10.0_f32;
        let w = 2.0 * core::f32::consts::PI * cutoff_hz / sample_rate_hz.max(MIN_SAMPLE_RATE_HZ);
        self.coeff = clamp_f32(1.0 - w, 0.9, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, x: f32) -> f32 {
        let y = x - self.prev_in + self.coeff * self.prev_out;
        self.prev_in = x;
        self.prev_out = sanitize_sample(y);
        self.prev_out
    }
}

pub struct LookaheadBrickwallTruePeakLimiter {
    config: LimiterConfig,
    lookahead_samples: usize,
    hold_samples: usize,
    drive_linear: f32,
    ceiling_linear: f32,
    threshold_linear: f32,
    delay_line: [[f32; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS],
    delay_pos: usize,
    peak_detectors: [TruePeakDetector; MAX_CHANNELS],
    peak_windows: [MonotonicPeakWindow; MAX_CHANNELS],
    dc_blockers: [DcBlocker; MAX_CHANNELS],
    current_gain: [f32; MAX_CHANNELS],
    fast_gain: [f32; MAX_CHANNELS],
    slow_gain: [f32; MAX_CHANNELS],
    hold_counters: [usize; MAX_CHANNELS],
    program_env: [f32; MAX_CHANNELS],
    frame_index: u64,
    telemetry: LimiterTelemetry,
    input_peak_linear: f32,
    output_peak_linear: f32,
    min_gain_seen: f32,
}

impl LookaheadBrickwallTruePeakLimiter {
    pub fn new(config: LimiterConfig) -> Result<Self, LimiterError> {
        config.validate()?;
        let lookahead_samples = ms_to_samples(config.lookahead_ms, config.sample_rate_hz)
            .max(1)
            .min(MAX_LOOKAHEAD_SAMPLES);
        let hold_samples = ms_to_samples(config.hold_ms, config.sample_rate_hz);
        let mut limiter = Self {
            config,
            lookahead_samples,
            hold_samples,
            drive_linear: db_to_linear(config.input_drive_db),
            ceiling_linear: db_to_linear(config.ceiling_dbtp),
            threshold_linear: db_to_linear(config.threshold_db),
            delay_line: [[0.0; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS],
            delay_pos: 0,
            peak_detectors: [TruePeakDetector::new(); MAX_CHANNELS],
            peak_windows: [MonotonicPeakWindow::new(); MAX_CHANNELS],
            dc_blockers: [DcBlocker::new(config.sample_rate_hz); MAX_CHANNELS],
            current_gain: [1.0; MAX_CHANNELS],
            fast_gain: [1.0; MAX_CHANNELS],
            slow_gain: [1.0; MAX_CHANNELS],
            hold_counters: [0; MAX_CHANNELS],
            program_env: [0.0; MAX_CHANNELS],
            frame_index: 0,
            telemetry: LimiterTelemetry::default(),
            input_peak_linear: 0.0,
            output_peak_linear: 0.0,
            min_gain_seen: 1.0,
        };
        limiter.telemetry.latency_samples = lookahead_samples;
        limiter.telemetry.active_release_ms = config.release_ms;
        Ok(limiter)
    }

    pub fn update_config(&mut self, config: LimiterConfig) -> Result<(), LimiterError> {
        config.validate()?;
        let old_channels = self.config.channels;
        self.config = config;
        self.lookahead_samples = ms_to_samples(config.lookahead_ms, config.sample_rate_hz)
            .max(1)
            .min(MAX_LOOKAHEAD_SAMPLES);
        self.hold_samples = ms_to_samples(config.hold_ms, config.sample_rate_hz);
        self.drive_linear = db_to_linear(config.input_drive_db);
        self.ceiling_linear = db_to_linear(config.ceiling_dbtp);
        self.threshold_linear = db_to_linear(config.threshold_db);
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            self.dc_blockers[ch].set_sample_rate(config.sample_rate_hz);
            ch += 1;
        }
        if config.channels != old_channels {
            self.reset();
        }
        self.telemetry.latency_samples = self.lookahead_samples;
        self.telemetry.active_release_ms = config.release_ms;
        Ok(())
    }

    pub fn config(&self) -> LimiterConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.lookahead_samples
    }

    pub fn reset(&mut self) {
        self.delay_line = [[0.0; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS];
        self.delay_pos = 0;
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            self.peak_detectors[ch].reset();
            self.peak_windows[ch].reset();
            self.dc_blockers[ch].reset();
            self.current_gain[ch] = 1.0;
            self.fast_gain[ch] = 1.0;
            self.slow_gain[ch] = 1.0;
            self.hold_counters[ch] = 0;
            self.program_env[ch] = 0.0;
            ch += 1;
        }
        self.frame_index = 0;
        self.reset_telemetry();
    }

    pub fn reset_telemetry(&mut self) {
        self.input_peak_linear = 0.0;
        self.output_peak_linear = 0.0;
        self.min_gain_seen = 1.0;
        self.telemetry = LimiterTelemetry {
            latency_samples: self.lookahead_samples,
            active_release_ms: self.config.release_ms,
            ..LimiterTelemetry::default()
        };
    }

    pub fn telemetry(&self) -> LimiterTelemetry {
        self.telemetry
    }

    pub fn process_frame(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), LimiterError> {
        let channels = self.config.channels;
        if input.len() != channels || output.len() != channels {
            return Err(LimiterError::BufferLengthMismatch);
        }
        let mut ch = 0;
        while ch < channels {
            if !input[ch].is_finite() {
                return Err(LimiterError::NonFiniteInput);
            }
            ch += 1;
        }

        let mut driven = [0.0_f32; MAX_CHANNELS];
        let mut delayed_out = [0.0_f32; MAX_CHANNELS];
        let mut ch_window_peaks = [0.0_f32; MAX_CHANNELS];
        let mut max_window_peak = 0.0_f32;
        let mut frame_isp = false;

        ch = 0;
        while ch < channels {
            let mut s = input[ch] * self.drive_linear;
            if self.config.dc_block_enabled {
                s = self.dc_blockers[ch].process(s);
            }
            driven[ch] = s;

            let (sample_peak, true_peak) =
                self.peak_detectors[ch].push_and_measure(s, self.config.oversample);
            if true_peak > self.input_peak_linear {
                self.input_peak_linear = true_peak;
            }
            if true_peak > sample_peak * 1.01 && true_peak > self.ceiling_linear * 0.5 {
                frame_isp = true;
            }

            let effective_peak = match self.config.mode {
                LimiterMode::Transparent => true_peak,
                LimiterMode::Aggressive => true_peak * 1.03,
                LimiterMode::BroadcastSafe => true_peak * 1.05,
            };

            self.peak_windows[ch].push(self.frame_index, effective_peak, self.lookahead_samples);
            let win_peak = self.peak_windows[ch].current_max();
            ch_window_peaks[ch] = win_peak;
            if win_peak > max_window_peak {
                max_window_peak = win_peak;
            }

            delayed_out[ch] = self.delay_line[ch][self.delay_pos];
            self.delay_line[ch][self.delay_pos] = s;
            ch += 1;
        }

        self.delay_pos = (self.delay_pos + 1) % self.lookahead_samples;

        let effective_limit = min_f32(self.ceiling_linear, self.threshold_linear);
        let mut frame_min_gain = 1.0_f32;
        let mut last_release_ms = self.config.release_ms;
        let mut frame_limited = false;

        ch = 0;
        while ch < channels {
            let linked_peak = self.config.stereo_link * max_window_peak
                + (1.0 - self.config.stereo_link) * ch_window_peaks[ch];
            let target_gain = if linked_peak > effective_limit && linked_peak > FLOOR_LINEAR {
                clamp_f32(effective_limit / linked_peak, FLOOR_LINEAR, 1.0)
            } else {
                1.0
            };

            let gr_amount = 1.0 - target_gain;
            let env_coeff = exp_neg_alpha(40.0, self.config.sample_rate_hz);
            self.program_env[ch] = env_coeff * self.program_env[ch] + (1.0 - env_coeff) * gr_amount;

            let applied_gain = self.update_gain_stage(ch, target_gain, &mut last_release_ms);
            if applied_gain < 0.999_9 {
                frame_limited = true;
            }
            if applied_gain < frame_min_gain {
                frame_min_gain = applied_gain;
            }

            let mut y = sanitize_sample(delayed_out[ch] * applied_gain);
            if abs_f32(y) > self.ceiling_linear {
                y = if y >= 0.0 {
                    self.ceiling_linear
                } else {
                    -self.ceiling_linear
                };
                self.telemetry.clipped_sample_count += 1;
            }
            output[ch] = y;

            let out_abs = abs_f32(y);
            if out_abs > self.output_peak_linear {
                self.output_peak_linear = out_abs;
            }
            ch += 1;
        }

        if frame_min_gain < self.min_gain_seen {
            self.min_gain_seen = frame_min_gain;
        }
        if frame_limited {
            self.telemetry.limited_sample_count += 1;
        }
        if frame_isp {
            self.telemetry.inter_sample_peak_detected = true;
        }

        self.frame_index += 1;
        self.telemetry.processed_frames += 1;
        self.telemetry.input_peak_dbtp = linear_to_db(self.input_peak_linear);
        self.telemetry.output_peak_dbtp = linear_to_db(self.output_peak_linear);
        self.telemetry.max_gain_reduction_db = abs_f32(linear_to_db(self.min_gain_seen));
        self.telemetry.current_gain_reduction_db = abs_f32(linear_to_db(frame_min_gain));
        self.telemetry.active_release_ms = last_release_ms;
        self.telemetry.latency_samples = self.lookahead_samples;
        Ok(())
    }

    pub fn flush_frame(&mut self, output: &mut [f32]) -> Result<(), LimiterError> {
        let zeros = [0.0_f32; MAX_CHANNELS];
        let channels = self.config.channels;
        if output.len() != channels {
            return Err(LimiterError::BufferLengthMismatch);
        }
        self.process_frame(&zeros[..channels], output)
    }

    pub fn process_interleaved(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), LimiterError> {
        let channels = self.config.channels;
        if input.len() != output.len() || input.len() % channels != 0 {
            return Err(LimiterError::BufferLengthMismatch);
        }
        let mut offset = 0;
        while offset < input.len() {
            let end = offset + channels;
            self.process_frame(&input[offset..end], &mut output[offset..end])?;
            offset = end;
        }
        Ok(())
    }

    pub fn process_planar(
        &mut self,
        inputs: &[&[f32]],
        outputs: &mut [&mut [f32]],
    ) -> Result<(), LimiterError> {
        let channels = self.config.channels;
        if inputs.len() != channels || outputs.len() != channels {
            return Err(LimiterError::BufferLengthMismatch);
        }
        let frames = inputs[0].len();
        let mut ch = 0;
        while ch < channels {
            if inputs[ch].len() != frames || outputs[ch].len() != frames {
                return Err(LimiterError::BufferLengthMismatch);
            }
            ch += 1;
        }

        let mut in_frame = [0.0_f32; MAX_CHANNELS];
        let mut out_frame = [0.0_f32; MAX_CHANNELS];
        let mut frame = 0;
        while frame < frames {
            ch = 0;
            while ch < channels {
                in_frame[ch] = inputs[ch][frame];
                ch += 1;
            }
            self.process_frame(&in_frame[..channels], &mut out_frame[..channels])?;
            ch = 0;
            while ch < channels {
                outputs[ch][frame] = out_frame[ch];
                ch += 1;
            }
            frame += 1;
        }
        Ok(())
    }

    fn update_gain_stage(
        &mut self,
        ch: usize,
        target_gain: f32,
        active_release_ms: &mut f32,
    ) -> f32 {
        if target_gain <= self.current_gain[ch] {
            self.current_gain[ch] = target_gain;
            self.fast_gain[ch] = target_gain;
            self.slow_gain[ch] = target_gain;
            self.hold_counters[ch] = self.hold_samples;
            *active_release_ms = self.config.release_ms;
            return target_gain;
        }

        if self.hold_counters[ch] > 0 {
            self.hold_counters[ch] -= 1;
            *active_release_ms = self.config.release_ms;
            return self.current_gain[ch];
        }

        let adaptive_ms = match self.config.release_mode {
            ReleaseMode::Fixed => self.config.release_ms,
            ReleaseMode::ProgramDependent => {
                let scale = 1.0 + self.config.auto_release_blend * (2.5 * self.program_env[ch]);
                clamp_f32(
                    self.config.release_ms * scale,
                    MIN_RELEASE_MS,
                    MAX_RELEASE_MS,
                )
            }
            ReleaseMode::DualStage => {
                let fast_ms = clamp_f32(
                    self.config.release_ms * 0.35,
                    MIN_RELEASE_MS,
                    MAX_RELEASE_MS,
                );
                let slow_ms = clamp_f32(
                    self.config.release_ms * (1.2 + self.program_env[ch] * 2.0),
                    MIN_RELEASE_MS,
                    MAX_RELEASE_MS,
                );
                let fast_coeff = exp_neg_alpha(fast_ms, self.config.sample_rate_hz);
                let slow_coeff = exp_neg_alpha(slow_ms, self.config.sample_rate_hz);
                self.fast_gain[ch] =
                    fast_coeff * self.fast_gain[ch] + (1.0 - fast_coeff) * target_gain;
                self.slow_gain[ch] =
                    slow_coeff * self.slow_gain[ch] + (1.0 - slow_coeff) * target_gain;
                let blend = self.config.auto_release_blend;
                let combined = (1.0 - blend) * self.fast_gain[ch] + blend * self.slow_gain[ch];
                self.current_gain[ch] = clamp_f32(combined, FLOOR_LINEAR, target_gain);
                *active_release_ms = (1.0 - blend) * fast_ms + blend * slow_ms;
                return self.current_gain[ch];
            }
        };

        let coeff = exp_neg_alpha(adaptive_ms, self.config.sample_rate_hz);
        let next_gain = coeff * self.current_gain[ch] + (1.0 - coeff) * target_gain;
        self.current_gain[ch] = clamp_f32(next_gain, FLOOR_LINEAR, target_gain);
        self.fast_gain[ch] = self.current_gain[ch];
        self.slow_gain[ch] = self.current_gain[ch];
        *active_release_ms = adaptive_ms;
        self.current_gain[ch]
    }
}

fn ms_to_samples(ms: f32, sample_rate_hz: f32) -> usize {
    let raw = ms * 0.001 * sample_rate_hz;
    if !raw.is_finite() || raw <= 0.0 {
        0
    } else {
        (raw + 0.5) as usize
    }
}

fn exp_neg_alpha(ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = ms * 0.001 * sample_rate_hz;
    if !samples.is_finite() || samples <= 0.0 {
        return 0.0;
    }
    exp_f32(-1.0 / samples)
}

fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= FLOOR_DB {
        return 0.0;
    }
    exp_f32(db * LN_10_OVER_20)
}

fn linear_to_db(lin: f32) -> f32 {
    if !lin.is_finite() || lin <= FLOOR_LINEAR {
        return FLOOR_DB;
    }
    TWENTY_OVER_LN_10 * ln_f32(lin)
}

fn exp_f32(x: f32) -> f32 {
    if x < -87.0 {
        return 0.0;
    }
    if x > 88.0 {
        return f32::MAX;
    }
    let k_f = x * INV_LN_2;
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i32
    } else {
        (k_f - 0.5) as i32
    };
    let r = x - (k as f32) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let poly = 1.0 + r + r2 * 0.5 + r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0) + r5 * (1.0 / 120.0);
    scale_pow2(poly, k)
}

fn ln_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return FLOOR_DB;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127;
    let mant_bits = (bits & 0x007F_FFFF) | 0x3F80_0000;
    let m = f32::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let ln_m = 2.0 * y * (1.0 + y2 * (1.0 / 3.0 + y2 * (1.0 / 5.0 + y2 * (1.0 / 7.0))));
    ln_m + (exp as f32) * LN_2
}

fn scale_pow2(value: f32, exp: i32) -> f32 {
    let clamped = if exp < -126 {
        -126
    } else if exp > 127 {
        127
    } else {
        exp
    };
    let factor_bits = ((clamped + 127) as u32) << 23;
    value * f32::from_bits(factor_bits)
}

fn sanitize_sample(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    max_f32(lo, min_f32(x, hi))
}

#[cfg(test)]
mod tests;
