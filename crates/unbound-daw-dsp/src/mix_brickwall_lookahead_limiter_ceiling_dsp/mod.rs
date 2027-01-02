#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_CHANNELS: usize = 2;
const MAX_LOOKAHEAD_SAMPLES: usize = 1024;
const PEAK_QUEUE_CAP: usize = MAX_LOOKAHEAD_SAMPLES + 2;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_CEILING_DB: f32 = -24.0;
const MAX_CEILING_DB: f32 = 0.0;
const MIN_DRIVE_DB: f32 = -12.0;
const MAX_DRIVE_DB: f32 = 24.0;
const MIN_RELEASE_MS: f32 = 1.0;
const MAX_RELEASE_MS: f32 = 2_000.0;
const DB_PER_OCTAVE: f32 = 6.020_599_9;
const LOG2_E: f32 = 1.442_695_0;
const EPS_GAIN: f32 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimiterError {
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidLookaheadSamples,
    InvalidCeilingDb,
    InvalidDriveDb,
    InvalidReleaseMs,
    InvalidAdaptiveStrength,
    BufferTooShort,
    NonFiniteInput,
}

impl LimiterError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 384000 Hz 之间且为有限值",
            Self::InvalidChannelCount => "声道数无效，仅支持 1 或 2 声道",
            Self::InvalidLookaheadSamples => "前瞻采样数无效，不能超过最大支持窗口 1024",
            Self::InvalidCeilingDb => "天花板电平无效，必须在 -24.0 dB 到 0.0 dB 之间且为有限值",
            Self::InvalidDriveDb => "输入驱动增益无效，必须在 -12.0 dB 到 24.0 dB 之间且为有限值",
            Self::InvalidReleaseMs => {
                "释放时间无效，必须在 1.0 ms 到 2000.0 ms 之间且快速释放不得大于基础释放"
            }
            Self::InvalidAdaptiveStrength => "自适应释放强度无效，必须在 0.0 到 1.0 之间且为有限值",
            Self::BufferTooShort => "音频缓冲区长度不足或与声道数不匹配",
            Self::NonFiniteInput => "检测到非有限输入采样值（NaN 或 Inf）",
        }
    }
}

impl fmt::Display for LimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterConfig {
    pub sample_rate: f32,
    pub channels: usize,
    pub lookahead_samples: usize,
    pub ceiling_db: f32,
    pub drive_db: f32,
    pub base_release_ms: f32,
    pub fast_release_ms: f32,
    pub adaptive_strength: f32,
    pub link_channels: bool,
    pub hard_clamp: bool,
}

impl Default for LimiterConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            channels: 2,
            lookahead_samples: 64,
            ceiling_db: -1.0,
            drive_db: 0.0,
            base_release_ms: 120.0,
            fast_release_ms: 18.0,
            adaptive_strength: 0.65,
            link_channels: true,
            hard_clamp: true,
        }
    }
}

impl LimiterConfig {
    pub fn validate(&self) -> Result<(), LimiterError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(LimiterError::InvalidSampleRate);
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(LimiterError::InvalidChannelCount);
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(LimiterError::InvalidLookaheadSamples);
        }
        validate_ceiling_db(self.ceiling_db)?;
        validate_drive_db(self.drive_db)?;
        validate_release_pair(self.base_release_ms, self.fast_release_ms)?;
        validate_adaptive_strength(self.adaptive_strength)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterMetrics {
    pub frames_processed: u64,
    pub input_peak: f32,
    pub output_peak: f32,
    pub max_gain_reduction_db: f32,
    pub current_gain_reduction_db: f32,
    pub current_envelope: f32,
    pub effective_release_ms: f32,
    pub clamp_events: u64,
    pub last_adaptive_factor: f32,
}

impl Default for LimiterMetrics {
    fn default() -> Self {
        Self {
            frames_processed: 0,
            input_peak: 0.0,
            output_peak: 0.0,
            max_gain_reduction_db: 0.0,
            current_gain_reduction_db: 0.0,
            current_envelope: 0.0,
            effective_release_ms: 0.0,
            clamp_events: 0,
            last_adaptive_factor: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
struct PeakEntry {
    index: u64,
    value: f32,
}

impl PeakEntry {
    fn zero() -> Self {
        Self {
            index: 0,
            value: 0.0,
        }
    }
}

struct SlidingPeakWindow {
    entries: [PeakEntry; PEAK_QUEUE_CAP],
    head: usize,
    tail: usize,
    len: usize,
}

impl SlidingPeakWindow {
    fn new() -> Self {
        Self {
            entries: [PeakEntry::zero(); PEAK_QUEUE_CAP],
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
        let min_index = index.saturating_add(1).saturating_sub(window_len as u64);
        while self.len > 0 && self.entries[self.head].index < min_index {
            self.head = (self.head + 1) % PEAK_QUEUE_CAP;
            self.len -= 1;
        }
        while self.len > 0 {
            let back = (self.tail + PEAK_QUEUE_CAP - 1) % PEAK_QUEUE_CAP;
            if self.entries[back].value <= value {
                self.tail = back;
                self.len -= 1;
            } else {
                break;
            }
        }
        if self.len < PEAK_QUEUE_CAP {
            self.entries[self.tail] = PeakEntry { index, value };
            self.tail = (self.tail + 1) % PEAK_QUEUE_CAP;
            self.len += 1;
        }
    }

    fn current_max(&self) -> f32 {
        if self.len == 0 {
            0.0
        } else {
            self.entries[self.head].value
        }
    }
}

pub struct BrickwallLookaheadLimiter {
    config: LimiterConfig,
    ceiling_linear: f32,
    drive_linear: f32,
    delay_line: [[f32; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS],
    delay_pos: usize,
    peak_windows: [SlidingPeakWindow; MAX_CHANNELS],
    envelope: [f32; MAX_CHANNELS],
    current_gain: [f32; MAX_CHANNELS],
    sample_counter: u64,
    metrics: LimiterMetrics,
}

impl BrickwallLookaheadLimiter {
    pub fn new(config: LimiterConfig) -> Result<Self, LimiterError> {
        config.validate()?;
        let ceiling_linear = db_to_linear(config.ceiling_db);
        let drive_linear = db_to_linear(config.drive_db);
        let metrics = LimiterMetrics {
            effective_release_ms: config.base_release_ms,
            current_envelope: ceiling_linear,
            ..LimiterMetrics::default()
        };
        Ok(Self {
            config,
            ceiling_linear,
            drive_linear,
            delay_line: [[0.0; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS],
            delay_pos: 0,
            peak_windows: [SlidingPeakWindow::new(), SlidingPeakWindow::new()],
            envelope: [ceiling_linear; MAX_CHANNELS],
            current_gain: [1.0; MAX_CHANNELS],
            sample_counter: 0,
            metrics,
        })
    }

    pub fn config(&self) -> LimiterConfig {
        self.config
    }

    pub fn ceiling_linear(&self) -> f32 {
        self.ceiling_linear
    }

    pub fn drive_linear(&self) -> f32 {
        self.drive_linear
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    pub fn metrics(&self) -> LimiterMetrics {
        self.metrics
    }

    pub fn reset(&mut self) {
        self.delay_line = [[0.0; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS];
        self.delay_pos = 0;
        self.peak_windows[0].reset();
        self.peak_windows[1].reset();
        self.envelope = [self.ceiling_linear; MAX_CHANNELS];
        self.current_gain = [1.0; MAX_CHANNELS];
        self.sample_counter = 0;
        self.metrics = LimiterMetrics {
            effective_release_ms: self.config.base_release_ms,
            current_envelope: self.ceiling_linear,
            ..LimiterMetrics::default()
        };
    }

    pub fn set_ceiling_db(&mut self, ceiling_db: f32) -> Result<(), LimiterError> {
        validate_ceiling_db(ceiling_db)?;
        self.config.ceiling_db = ceiling_db;
        self.ceiling_linear = db_to_linear(ceiling_db);
        for ch in 0..MAX_CHANNELS {
            if self.envelope[ch] < self.ceiling_linear {
                self.envelope[ch] = self.ceiling_linear;
            }
        }
        Ok(())
    }

    pub fn set_drive_db(&mut self, drive_db: f32) -> Result<(), LimiterError> {
        validate_drive_db(drive_db)?;
        self.config.drive_db = drive_db;
        self.drive_linear = db_to_linear(drive_db);
        Ok(())
    }

    pub fn set_release_ms(
        &mut self,
        base_release_ms: f32,
        fast_release_ms: f32,
    ) -> Result<(), LimiterError> {
        validate_release_pair(base_release_ms, fast_release_ms)?;
        self.config.base_release_ms = base_release_ms;
        self.config.fast_release_ms = fast_release_ms;
        Ok(())
    }

    pub fn set_adaptive_strength(&mut self, strength: f32) -> Result<(), LimiterError> {
        validate_adaptive_strength(strength)?;
        self.config.adaptive_strength = strength;
        Ok(())
    }

    pub fn process_frame(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), LimiterError> {
        let channels = self.config.channels;
        if input.len() < channels || output.len() < channels {
            return Err(LimiterError::BufferTooShort);
        }

        let mut driven = [0.0_f32; MAX_CHANNELS];
        let mut frame_peak = 0.0_f32;
        for ch in 0..channels {
            let sample = input[ch];
            if !sample.is_finite() {
                return Err(LimiterError::NonFiniteInput);
            }
            let boosted = sample * self.drive_linear;
            if !boosted.is_finite() {
                return Err(LimiterError::NonFiniteInput);
            }
            driven[ch] = boosted;
            let mag = boosted.abs();
            if mag > frame_peak {
                frame_peak = mag;
            }
        }

        if frame_peak > self.metrics.input_peak {
            self.metrics.input_peak = frame_peak;
        }

        let mut delayed = [0.0_f32; MAX_CHANNELS];
        let lookahead = self.config.lookahead_samples;
        if lookahead == 0 {
            delayed = driven;
        } else {
            let pos = self.delay_pos;
            for ch in 0..channels {
                delayed[ch] = self.delay_line[ch][pos];
                self.delay_line[ch][pos] = driven[ch];
            }
            self.delay_pos = (pos + 1) % lookahead;
        }

        let window_len = lookahead + 1;
        let idx = self.sample_counter;
        let mut max_gr_db = 0.0_f32;
        let mut last_env = self.ceiling_linear;
        let mut last_release_ms = self.config.base_release_ms;
        let mut last_adaptive = 0.0_f32;

        if self.config.link_channels || channels == 1 {
            self.peak_windows[0].push(idx, frame_peak, window_len);
            let win_peak = self.peak_windows[0].current_max();
            let (gain, env, rel_ms, adaptive) = self.update_envelope(0, win_peak);
            for ch in 0..channels {
                self.current_gain[ch] = gain;
            }
            let gr_db = gain_to_reduction_db(gain);
            max_gr_db = gr_db;
            last_env = env;
            last_release_ms = rel_ms;
            last_adaptive = adaptive;
        } else {
            for ch in 0..channels {
                let mag = driven[ch].abs();
                self.peak_windows[ch].push(idx, mag, window_len);
                let win_peak = self.peak_windows[ch].current_max();
                let (gain, env, rel_ms, adaptive) = self.update_envelope(ch, win_peak);
                self.current_gain[ch] = gain;
                let gr_db = gain_to_reduction_db(gain);
                if gr_db > max_gr_db {
                    max_gr_db = gr_db;
                    last_env = env;
                    last_release_ms = rel_ms;
                    last_adaptive = adaptive;
                }
            }
        }

        for ch in 0..channels {
            let mut out_sample = delayed[ch] * self.current_gain[ch];
            if self.config.hard_clamp {
                if out_sample > self.ceiling_linear {
                    out_sample = self.ceiling_linear;
                    self.metrics.clamp_events = self.metrics.clamp_events.saturating_add(1);
                } else if out_sample < -self.ceiling_linear {
                    out_sample = -self.ceiling_linear;
                    self.metrics.clamp_events = self.metrics.clamp_events.saturating_add(1);
                }
            }
            output[ch] = out_sample;
            let out_mag = out_sample.abs();
            if out_mag > self.metrics.output_peak {
                self.metrics.output_peak = out_mag;
            }
        }

        self.sample_counter = self.sample_counter.saturating_add(1);
        self.metrics.frames_processed = self.metrics.frames_processed.saturating_add(1);
        self.metrics.current_gain_reduction_db = max_gr_db;
        if max_gr_db > self.metrics.max_gain_reduction_db {
            self.metrics.max_gain_reduction_db = max_gr_db;
        }
        self.metrics.current_envelope = last_env;
        self.metrics.effective_release_ms = last_release_ms;
        self.metrics.last_adaptive_factor = last_adaptive;

        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<usize, LimiterError> {
        let channels = self.config.channels;
        if input.len() != output.len() || input.len() % channels != 0 {
            return Err(LimiterError::BufferTooShort);
        }
        let frames = input.len() / channels;
        for frame in 0..frames {
            let offset = frame * channels;
            self.process_frame(
                &input[offset..offset + channels],
                &mut output[offset..offset + channels],
            )?;
        }
        Ok(frames)
    }

    pub fn process_in_place_interleaved(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<usize, LimiterError> {
        let channels = self.config.channels;
        if buffer.len() % channels != 0 {
            return Err(LimiterError::BufferTooShort);
        }
        let frames = buffer.len() / channels;
        let mut temp_in = [0.0_f32; MAX_CHANNELS];
        let mut temp_out = [0.0_f32; MAX_CHANNELS];
        for frame in 0..frames {
            let offset = frame * channels;
            for ch in 0..channels {
                temp_in[ch] = buffer[offset + ch];
            }
            self.process_frame(&temp_in[..channels], &mut temp_out[..channels])?;
            for ch in 0..channels {
                buffer[offset + ch] = temp_out[ch];
            }
        }
        Ok(frames)
    }

    pub fn flush_tail(&mut self, output: &mut [f32]) -> Result<usize, LimiterError> {
        let channels = self.config.channels;
        let needed = self.config.lookahead_samples * channels;
        if output.len() < needed {
            return Err(LimiterError::BufferTooShort);
        }
        let silence = [0.0_f32; MAX_CHANNELS];
        for frame in 0..self.config.lookahead_samples {
            let offset = frame * channels;
            self.process_frame(&silence[..channels], &mut output[offset..offset + channels])?;
        }
        Ok(self.config.lookahead_samples)
    }

    fn update_envelope(&mut self, idx: usize, win_peak: f32) -> (f32, f32, f32, f32) {
        let ceiling = self.ceiling_linear;
        let target = win_peak.max(ceiling);
        let prev_env = self.envelope[idx];

        let (next_env, effective_ms, adaptive_factor) = if target >= prev_env {
            (target, self.config.base_release_ms, 0.0)
        } else {
            let excess = (prev_env - ceiling).max(0.0);
            let ratio = (excess / prev_env.max(1.0e-6)).clamp(0.0, 1.0);
            let adaptive = (ratio * self.config.adaptive_strength).clamp(0.0, 1.0);
            let rel_ms = self.config.base_release_ms
                + (self.config.fast_release_ms - self.config.base_release_ms) * adaptive;
            let coeff = exp_decay_coeff(rel_ms, self.config.sample_rate);
            let decayed = target + (prev_env - target) * coeff;
            (decayed.max(target), rel_ms, adaptive)
        };

        self.envelope[idx] = next_env;
        let gain = if next_env > ceiling {
            (ceiling / next_env).clamp(0.0, 1.0)
        } else {
            1.0
        };
        (gain, next_env, effective_ms, adaptive_factor)
    }
}

fn validate_ceiling_db(ceiling_db: f32) -> Result<(), LimiterError> {
    if !ceiling_db.is_finite() || ceiling_db < MIN_CEILING_DB || ceiling_db > MAX_CEILING_DB {
        return Err(LimiterError::InvalidCeilingDb);
    }
    Ok(())
}

fn validate_drive_db(drive_db: f32) -> Result<(), LimiterError> {
    if !drive_db.is_finite() || drive_db < MIN_DRIVE_DB || drive_db > MAX_DRIVE_DB {
        return Err(LimiterError::InvalidDriveDb);
    }
    Ok(())
}

fn validate_release_pair(base_release_ms: f32, fast_release_ms: f32) -> Result<(), LimiterError> {
    if !base_release_ms.is_finite()
        || !fast_release_ms.is_finite()
        || base_release_ms < MIN_RELEASE_MS
        || base_release_ms > MAX_RELEASE_MS
        || fast_release_ms < MIN_RELEASE_MS
        || fast_release_ms > MAX_RELEASE_MS
        || fast_release_ms > base_release_ms
    {
        return Err(LimiterError::InvalidReleaseMs);
    }
    Ok(())
}

fn validate_adaptive_strength(strength: f32) -> Result<(), LimiterError> {
    if !strength.is_finite() || !(0.0..=1.0).contains(&strength) {
        return Err(LimiterError::InvalidAdaptiveStrength);
    }
    Ok(())
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= -120.0 {
        return 0.0;
    }
    if db == 0.0 {
        return 1.0;
    }
    exp2_approx(db / DB_PER_OCTAVE)
}

pub fn linear_to_db(gain: f32) -> f32 {
    if !gain.is_finite() || gain <= EPS_GAIN {
        return -240.0;
    }
    log2_approx(gain) * DB_PER_OCTAVE
}

fn gain_to_reduction_db(gain: f32) -> f32 {
    if gain >= 1.0 {
        0.0
    } else {
        -linear_to_db(gain)
    }
}

fn exp_decay_coeff(release_ms: f32, sample_rate: f32) -> f32 {
    let tau_samples = (release_ms * 0.001 * sample_rate).max(1.0);
    let exponent = -LOG2_E / tau_samples;
    exp2_approx(exponent).clamp(0.0, 0.999_999)
}

fn exp2_approx(x: f32) -> f32 {
    if x <= -126.0 {
        return 0.0;
    }
    if x >= 126.0 {
        return f32::from_bits(0x7f00_0000);
    }
    let xi = floor_f32(x);
    let frac = x - xi;
    let p = 1.0
        + frac
            * (0.693_147_2
                + frac
                    * (0.240_226_5
                        + frac * (0.055_504_1 + frac * (0.009_618_1 + frac * 0.001_333_4))));
    let exp_bits = ((xi as i32) + 127) << 23;
    let scale = f32::from_bits(exp_bits as u32);
    scale * p
}

fn log2_approx(x: f32) -> f32 {
    let bits = x.to_bits();
    let exp = (((bits >> 23) & 0xff) as i32) - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let m = f32::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let ln_m = 2.0 * t * (1.0 + t2 * (0.333_333_3 + t2 * (0.2 + t2 * 0.142_857_1)));
    (exp as f32) + ln_m * LOG2_E
}

fn floor_f32(x: f32) -> f32 {
    let trunc = x as i32;
    let trunc_f = trunc as f32;
    if trunc_f > x { trunc_f - 1.0 } else { trunc_f }
}

#[cfg(test)]
mod tests;
