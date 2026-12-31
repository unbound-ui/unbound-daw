use core::f64::consts::FRAC_PI_2;
use core::f64::consts::PI;
use core::fmt;

pub const SUPPORTED_SAMPLE_RATES_HZ: [u32; 3] = [44_100, 48_000, 96_000];
pub const MIN_BUFFER_FRAMES: usize = 32;
pub const MAX_BUFFER_FRAMES: usize = 2048;
pub const MAX_CHANNELS: usize = 8;
pub const DEFAULT_FADE_OUT_MS: f64 = 5.0;
pub const DEFAULT_HOLD_MUTE_MS: f64 = 10.0;
pub const DEFAULT_FADE_IN_MS: f64 = 8.0;
pub const DEFAULT_MAX_PEAK: f64 = 0.99;
pub const DEFAULT_MAX_SLEW_PER_SAMPLE: f64 = 0.5;
pub const DENORMAL_FLOOR: f64 = 1.0e-30;
pub const MIN_TRANSITION_FRAMES: usize = 1;
pub const MAX_TRANSITION_FRAMES: usize = 96_000;
pub const SNAPSHOT_RING_FRAMES: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceSwitchError {
    UnsupportedSampleRate(u32),
    InvalidBufferFrames(usize),
    InvalidChannelCount(usize),
    InvalidFadeDuration,
    InvalidPeakCeiling,
    InvalidMaxSlew,
    BufferLengthMismatch { expected: usize, actual: usize },
    EmptyDeviceToken,
}

impl fmt::Display for DeviceSwitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSampleRate(rate) => write!(
                f,
                "不支持的采样率：{rate} Hz，仅支持 44100、48000 或 96000 Hz"
            ),
            Self::InvalidBufferFrames(frames) => {
                write!(f, "无效的缓冲帧数：{frames}，有效范围为 32 到 2048 帧")
            }
            Self::InvalidChannelCount(channels) => {
                write!(f, "无效的声道数：{channels}，有效范围为 1 到 8 声道")
            }
            Self::InvalidFadeDuration => {
                write!(
                    f,
                    "过渡淡化时长参数无效，必须为有限非负数且不超过 1000.0 ms"
                )
            }
            Self::InvalidPeakCeiling => {
                write!(f, "过渡峰值上限无效，必须位于 (0.0, 1.0] 区间内")
            }
            Self::InvalidMaxSlew => {
                write!(f, "最大压摆率无效，必须为有限正数且不超过 2.0")
            }
            Self::BufferLengthMismatch { expected, actual } => {
                write!(f, "缓冲长度不匹配：期望 {expected}，实际 {actual}")
            }
            Self::EmptyDeviceToken => write!(f, "设备标识不能为空"),
        }
    }
}

impl std::error::Error for DeviceSwitchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioStreamFormat {
    pub sample_rate_hz: u32,
    pub buffer_frames: usize,
    pub channels: usize,
}

impl AudioStreamFormat {
    pub fn new(
        sample_rate_hz: u32,
        buffer_frames: usize,
        channels: usize,
    ) -> Result<Self, DeviceSwitchError> {
        let format = Self {
            sample_rate_hz,
            buffer_frames,
            channels,
        };
        format.validate()?;
        Ok(format)
    }

    pub fn validate(&self) -> Result<(), DeviceSwitchError> {
        if !SUPPORTED_SAMPLE_RATES_HZ.contains(&self.sample_rate_hz) {
            return Err(DeviceSwitchError::UnsupportedSampleRate(
                self.sample_rate_hz,
            ));
        }
        if self.buffer_frames < MIN_BUFFER_FRAMES || self.buffer_frames > MAX_BUFFER_FRAMES {
            return Err(DeviceSwitchError::InvalidBufferFrames(self.buffer_frames));
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(DeviceSwitchError::InvalidChannelCount(self.channels));
        }
        Ok(())
    }

    pub fn ms_to_frames(&self, duration_ms: f64) -> usize {
        if !duration_ms.is_finite() || duration_ms <= 0.0 {
            return 0;
        }
        let raw = (self.sample_rate_hz as f64) * (duration_ms * 0.001);
        let rounded = raw.round();
        if rounded <= 0.0 {
            return 0;
        }
        if rounded >= MAX_TRANSITION_FRAMES as f64 {
            return MAX_TRANSITION_FRAMES;
        }
        rounded as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    RaisedCosine,
}

impl FadeCurve {
    pub fn gain_out(self, progress: f64) -> f64 {
        let t = clamp_unit(progress);
        match self {
            Self::Linear => 1.0 - t,
            Self::EqualPower => (t * FRAC_PI_2).cos().max(0.0),
            Self::RaisedCosine => 0.5 * (1.0 + (PI * t).cos()),
        }
    }

    pub fn gain_in(self, progress: f64) -> f64 {
        let t = clamp_unit(progress);
        match self {
            Self::Linear => t,
            Self::EqualPower => (t * FRAC_PI_2).sin().max(0.0),
            Self::RaisedCosine => 0.5 * (1.0 - (PI * t).cos()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchReason {
    HotPlugDisconnect,
    HotPlugReconnect,
    BufferResize,
    SampleRateChange,
    ManualMute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchPhase {
    Steady,
    FadingOut,
    MutedHold,
    Crossfading,
    FadingIn,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeviceSwitchConfig {
    pub fade_out_ms: f64,
    pub hold_mute_ms: f64,
    pub fade_in_ms: f64,
    pub curve: FadeCurve,
    pub max_peak: f64,
    pub max_slew_per_sample: f64,
    pub enable_slew_limit: bool,
}

impl Default for DeviceSwitchConfig {
    fn default() -> Self {
        Self {
            fade_out_ms: DEFAULT_FADE_OUT_MS,
            hold_mute_ms: DEFAULT_HOLD_MUTE_MS,
            fade_in_ms: DEFAULT_FADE_IN_MS,
            curve: FadeCurve::RaisedCosine,
            max_peak: DEFAULT_MAX_PEAK,
            max_slew_per_sample: DEFAULT_MAX_SLEW_PER_SAMPLE,
            enable_slew_limit: true,
        }
    }
}

impl DeviceSwitchConfig {
    pub fn validate(&self) -> Result<(), DeviceSwitchError> {
        let valid_duration = |v: f64| v.is_finite() && (0.0..=1000.0).contains(&v);
        if !valid_duration(self.fade_out_ms)
            || !valid_duration(self.hold_mute_ms)
            || !valid_duration(self.fade_in_ms)
        {
            return Err(DeviceSwitchError::InvalidFadeDuration);
        }
        if !self.max_peak.is_finite() || self.max_peak <= 0.0 || self.max_peak > 1.0 {
            return Err(DeviceSwitchError::InvalidPeakCeiling);
        }
        if !self.max_slew_per_sample.is_finite()
            || self.max_slew_per_sample <= 0.0
            || self.max_slew_per_sample > 2.0
        {
            return Err(DeviceSwitchError::InvalidMaxSlew);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DeviceSwitchTelemetry {
    pub sanitized_non_finite_count: u64,
    pub flushed_denormal_count: u64,
    pub peak_clamped_count: u64,
    pub slew_limited_count: u64,
    pub switch_count: u64,
    pub reconfigure_count: u64,
    pub observed_transition_peak: f64,
    pub observed_max_step_delta: f64,
    pub processed_frames: u64,
    pub last_switch_reason: Option<SwitchReason>,
}

pub fn sanitize_f64(sample: f64, telemetry: &mut DeviceSwitchTelemetry) -> f64 {
    if !sample.is_finite() {
        telemetry.sanitized_non_finite_count =
            telemetry.sanitized_non_finite_count.saturating_add(1);
        return 0.0;
    }
    if sample != 0.0 && sample.abs() < DENORMAL_FLOOR {
        telemetry.flushed_denormal_count = telemetry.flushed_denormal_count.saturating_add(1);
        return 0.0;
    }
    sample
}

pub fn sanitize_f32(sample: f32, telemetry: &mut DeviceSwitchTelemetry) -> f32 {
    if !sample.is_finite() {
        telemetry.sanitized_non_finite_count =
            telemetry.sanitized_non_finite_count.saturating_add(1);
        return 0.0;
    }
    let abs_val = sample.abs() as f64;
    if sample != 0.0 && abs_val < DENORMAL_FLOOR {
        telemetry.flushed_denormal_count = telemetry.flushed_denormal_count.saturating_add(1);
        return 0.0;
    }
    sample
}

pub fn apply_peak_ceiling(
    sample: f64,
    max_peak: f64,
    telemetry: &mut DeviceSwitchTelemetry,
) -> f64 {
    if sample > max_peak {
        telemetry.peak_clamped_count = telemetry.peak_clamped_count.saturating_add(1);
        max_peak
    } else if sample < -max_peak {
        telemetry.peak_clamped_count = telemetry.peak_clamped_count.saturating_add(1);
        -max_peak
    } else {
        sample
    }
}

fn clamp_unit(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        0.0
    } else if value >= 1.0 {
        1.0
    } else {
        value
    }
}

fn fnv1a_hash(token: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in token.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[derive(Debug, Clone)]
pub struct DeviceSwitchDsp {
    format: AudioStreamFormat,
    pending_format: Option<AudioStreamFormat>,
    config: DeviceSwitchConfig,
    phase: SwitchPhase,
    phase_frame: usize,
    phase_total_frames: usize,
    active_reason: Option<SwitchReason>,
    device_id_hash: u64,
    last_gain: f64,
    last_out: [f64; MAX_CHANNELS],
    tail_capture: [[f64; SNAPSHOT_RING_FRAMES]; MAX_CHANNELS],
    tail_write_pos: usize,
    tail_read_pos: usize,
    tail_valid_frames: usize,
    telemetry: DeviceSwitchTelemetry,
}

impl DeviceSwitchDsp {
    pub fn new(
        format: AudioStreamFormat,
        config: DeviceSwitchConfig,
        device_token: &str,
    ) -> Result<Self, DeviceSwitchError> {
        format.validate()?;
        config.validate()?;
        if device_token.trim().is_empty() {
            return Err(DeviceSwitchError::EmptyDeviceToken);
        }
        Ok(Self {
            format,
            pending_format: None,
            config,
            phase: SwitchPhase::Steady,
            phase_frame: 0,
            phase_total_frames: 0,
            active_reason: None,
            device_id_hash: fnv1a_hash(device_token),
            last_gain: 1.0,
            last_out: [0.0; MAX_CHANNELS],
            tail_capture: [[0.0; SNAPSHOT_RING_FRAMES]; MAX_CHANNELS],
            tail_write_pos: 0,
            tail_read_pos: 0,
            tail_valid_frames: 0,
            telemetry: DeviceSwitchTelemetry::default(),
        })
    }

    pub fn format(&self) -> AudioStreamFormat {
        self.format
    }

    pub fn phase(&self) -> SwitchPhase {
        self.phase
    }

    pub fn telemetry(&self) -> DeviceSwitchTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = DeviceSwitchTelemetry::default();
    }

    pub fn device_id_hash(&self) -> u64 {
        self.device_id_hash
    }

    pub fn current_gain(&self) -> f64 {
        self.last_gain
    }

    pub fn is_transitioning(&self) -> bool {
        self.phase != SwitchPhase::Steady
    }

    pub fn trigger_hot_plug_disconnect(
        &mut self,
        next_device_token: &str,
    ) -> Result<(), DeviceSwitchError> {
        if next_device_token.trim().is_empty() {
            return Err(DeviceSwitchError::EmptyDeviceToken);
        }
        self.device_id_hash = fnv1a_hash(next_device_token);
        self.enter_fade_out(SwitchReason::HotPlugDisconnect);
        Ok(())
    }

    pub fn trigger_hot_plug_reconnect(
        &mut self,
        device_token: &str,
    ) -> Result<(), DeviceSwitchError> {
        if device_token.trim().is_empty() {
            return Err(DeviceSwitchError::EmptyDeviceToken);
        }
        self.device_id_hash = fnv1a_hash(device_token);
        let fade_in_frames = self
            .format
            .ms_to_frames(self.config.fade_in_ms)
            .max(MIN_TRANSITION_FRAMES);
        self.record_switch(SwitchReason::HotPlugReconnect);
        if self.tail_valid_frames > 0 && self.phase == SwitchPhase::Steady {
            let xfade_frames = fade_in_frames.min(self.tail_valid_frames);
            self.phase = SwitchPhase::Crossfading;
            self.phase_frame = 0;
            self.phase_total_frames = xfade_frames;
        } else {
            self.phase = SwitchPhase::FadingIn;
            self.phase_frame = 0;
            self.phase_total_frames = fade_in_frames;
        }
        Ok(())
    }

    pub fn request_reconfigure(
        &mut self,
        next_format: AudioStreamFormat,
    ) -> Result<(), DeviceSwitchError> {
        next_format.validate()?;
        let reason = if next_format.sample_rate_hz != self.format.sample_rate_hz {
            SwitchReason::SampleRateChange
        } else {
            SwitchReason::BufferResize
        };
        self.pending_format = Some(next_format);
        self.enter_fade_out(reason);
        Ok(())
    }

    pub fn trigger_manual_mute(&mut self, muted: bool) {
        if muted {
            self.enter_fade_out(SwitchReason::ManualMute);
        } else {
            let fade_in_frames = self
                .format
                .ms_to_frames(self.config.fade_in_ms)
                .max(MIN_TRANSITION_FRAMES);
            self.record_switch(SwitchReason::ManualMute);
            self.phase = SwitchPhase::FadingIn;
            self.phase_frame = 0;
            self.phase_total_frames = fade_in_frames;
        }
    }

    pub fn apply_pending_reconfigure(&mut self) -> bool {
        let Some(next) = self.pending_format.take() else {
            return false;
        };
        let old_channels = self.format.channels;
        self.format = next;
        if next.channels < old_channels {
            for ch in next.channels..MAX_CHANNELS {
                self.last_out[ch] = 0.0;
            }
        }
        self.tail_valid_frames = 0;
        self.tail_read_pos = 0;
        self.tail_write_pos = 0;
        self.telemetry.reconfigure_count = self.telemetry.reconfigure_count.saturating_add(1);
        let fade_in_frames = self
            .format
            .ms_to_frames(self.config.fade_in_ms)
            .max(MIN_TRANSITION_FRAMES);
        self.phase = SwitchPhase::FadingIn;
        self.phase_frame = 0;
        self.phase_total_frames = fade_in_frames;
        true
    }

    pub fn process_interleaved_f64(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<usize, DeviceSwitchError> {
        let channels = self.format.channels;
        if input.len() != output.len() {
            return Err(DeviceSwitchError::BufferLengthMismatch {
                expected: input.len(),
                actual: output.len(),
            });
        }
        if !input.len().is_multiple_of(channels) {
            return Err(DeviceSwitchError::BufferLengthMismatch {
                expected: input.len() + (channels - (input.len() % channels)),
                actual: input.len(),
            });
        }
        let frames = input.len() / channels;
        for frame_idx in 0..frames {
            let start = frame_idx * channels;
            let end = start + channels;
            self.step_frame_f64(&input[start..end], &mut output[start..end])?;
        }
        Ok(frames)
    }

    pub fn process_interleaved_f32(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<usize, DeviceSwitchError> {
        let channels = self.format.channels;
        if input.len() != output.len() {
            return Err(DeviceSwitchError::BufferLengthMismatch {
                expected: input.len(),
                actual: output.len(),
            });
        }
        if !input.len().is_multiple_of(channels) {
            return Err(DeviceSwitchError::BufferLengthMismatch {
                expected: input.len() + (channels - (input.len() % channels)),
                actual: input.len(),
            });
        }
        let frames = input.len() / channels;
        for frame_idx in 0..frames {
            let start = frame_idx * channels;
            let mut in_frame = [0.0_f64; MAX_CHANNELS];
            let mut out_frame = [0.0_f64; MAX_CHANNELS];
            for ch in 0..channels {
                in_frame[ch] = sanitize_f32(input[start + ch], &mut self.telemetry) as f64;
            }
            self.step_frame_f64(&in_frame[..channels], &mut out_frame[..channels])?;
            for ch in 0..channels {
                output[start + ch] = out_frame[ch] as f32;
            }
        }
        Ok(frames)
    }

    pub fn process_in_place_f64(&mut self, buffer: &mut [f64]) -> Result<usize, DeviceSwitchError> {
        let channels = self.format.channels;
        if !buffer.len().is_multiple_of(channels) {
            return Err(DeviceSwitchError::BufferLengthMismatch {
                expected: buffer.len() + (channels - (buffer.len() % channels)),
                actual: buffer.len(),
            });
        }
        let frames = buffer.len() / channels;
        for frame_idx in 0..frames {
            let start = frame_idx * channels;
            let mut in_frame = [0.0_f64; MAX_CHANNELS];
            let mut out_frame = [0.0_f64; MAX_CHANNELS];
            for ch in 0..channels {
                in_frame[ch] = buffer[start + ch];
            }
            self.step_frame_f64(&in_frame[..channels], &mut out_frame[..channels])?;
            for ch in 0..channels {
                buffer[start + ch] = out_frame[ch];
            }
        }
        Ok(frames)
    }

    pub fn process_crossfade_pair_f64(
        &mut self,
        outgoing: &[f64],
        incoming: &[f64],
        output: &mut [f64],
    ) -> Result<usize, DeviceSwitchError> {
        let channels = self.format.channels;
        if outgoing.len() != output.len() || incoming.len() != output.len() {
            return Err(DeviceSwitchError::BufferLengthMismatch {
                expected: outgoing.len(),
                actual: output.len(),
            });
        }
        if !output.len().is_multiple_of(channels) {
            return Err(DeviceSwitchError::BufferLengthMismatch {
                expected: output.len() + (channels - (output.len() % channels)),
                actual: output.len(),
            });
        }
        let frames = output.len() / channels;
        if frames == 0 {
            return Ok(0);
        }
        self.record_switch(SwitchReason::HotPlugReconnect);
        let denom = frames as f64;
        for frame_idx in 0..frames {
            let progress = ((frame_idx + 1) as f64) / denom;
            let g_out = self.config.curve.gain_out(progress);
            let g_in = self.config.curve.gain_in(progress);
            let start = frame_idx * channels;
            for ch in 0..channels {
                let s_out = sanitize_f64(outgoing[start + ch], &mut self.telemetry);
                let s_in = sanitize_f64(incoming[start + ch], &mut self.telemetry);
                let mixed = s_out * g_out + s_in * g_in;
                let final_sample = self.shape_sample(ch, mixed, true);
                output[start + ch] = final_sample;
                self.last_out[ch] = final_sample;
            }
            self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        }
        self.last_gain = 1.0;
        self.phase = SwitchPhase::Steady;
        self.phase_frame = 0;
        self.phase_total_frames = 0;
        Ok(frames)
    }

    pub fn step_frame_f64(
        &mut self,
        input_frame: &[f64],
        output_frame: &mut [f64],
    ) -> Result<(), DeviceSwitchError> {
        let channels = self.format.channels;
        if input_frame.len() != channels {
            return Err(DeviceSwitchError::BufferLengthMismatch {
                expected: channels,
                actual: input_frame.len(),
            });
        }
        if output_frame.len() != channels {
            return Err(DeviceSwitchError::BufferLengthMismatch {
                expected: channels,
                actual: output_frame.len(),
            });
        }
        let (gain, tail_mix, in_transition) = self.next_envelope_state();
        self.last_gain = gain;
        let tail_idx = if tail_mix > 0.0 && self.tail_valid_frames > 0 {
            let idx = self.tail_read_pos;
            self.tail_read_pos += 1;
            if self.tail_read_pos >= SNAPSHOT_RING_FRAMES {
                self.tail_read_pos = 0;
            }
            self.tail_valid_frames -= 1;
            Some(idx)
        } else {
            None
        };
        let capture_pos = self.tail_write_pos;
        for ch in 0..channels {
            let clean_in = sanitize_f64(input_frame[ch], &mut self.telemetry);
            self.tail_capture[ch][capture_pos] = clean_in;
            let raw = match tail_idx {
                Some(idx) => {
                    let tail = sanitize_f64(self.tail_capture[ch][idx], &mut self.telemetry);
                    tail * tail_mix + clean_in * gain
                }
                None => clean_in * gain,
            };
            let shaped = self.shape_sample(ch, raw, in_transition);
            output_frame[ch] = shaped;
            self.last_out[ch] = shaped;
        }
        self.tail_write_pos += 1;
        if self.tail_write_pos >= SNAPSHOT_RING_FRAMES {
            self.tail_write_pos = 0;
        }
        if self.phase == SwitchPhase::Steady && self.tail_valid_frames < SNAPSHOT_RING_FRAMES {
            self.tail_valid_frames += 1;
            if self.tail_valid_frames == SNAPSHOT_RING_FRAMES {
                self.tail_read_pos = self.tail_write_pos;
            }
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        Ok(())
    }

    fn enter_fade_out(&mut self, reason: SwitchReason) {
        let fade_out_frames = self
            .format
            .ms_to_frames(self.config.fade_out_ms)
            .max(MIN_TRANSITION_FRAMES);
        self.record_switch(reason);
        self.phase = SwitchPhase::FadingOut;
        self.phase_frame = 0;
        self.phase_total_frames = fade_out_frames;
    }

    fn record_switch(&mut self, reason: SwitchReason) {
        self.active_reason = Some(reason);
        self.telemetry.last_switch_reason = Some(reason);
        self.telemetry.switch_count = self.telemetry.switch_count.saturating_add(1);
    }

    fn next_envelope_state(&mut self) -> (f64, f64, bool) {
        match self.phase {
            SwitchPhase::Steady => (1.0, 0.0, false),
            SwitchPhase::FadingOut => {
                let total = self.phase_total_frames.max(MIN_TRANSITION_FRAMES);
                self.phase_frame += 1;
                let progress = (self.phase_frame as f64) / (total as f64);
                let gain = self.config.curve.gain_out(progress);
                if self.phase_frame >= total {
                    let hold_frames = self.format.ms_to_frames(self.config.hold_mute_ms);
                    self.phase = SwitchPhase::MutedHold;
                    self.phase_frame = 0;
                    self.phase_total_frames = hold_frames;
                }
                (gain, 0.0, true)
            }
            SwitchPhase::MutedHold => {
                if self.pending_format.is_some() && self.phase_frame >= self.phase_total_frames {
                    let _ = self.apply_pending_reconfigure();
                } else {
                    self.phase_frame = self.phase_frame.saturating_add(1);
                }
                (0.0, 0.0, true)
            }
            SwitchPhase::Crossfading => {
                let total = self.phase_total_frames.max(MIN_TRANSITION_FRAMES);
                self.phase_frame += 1;
                let progress = (self.phase_frame as f64) / (total as f64);
                let gain_in = self.config.curve.gain_in(progress);
                let gain_out = self.config.curve.gain_out(progress);
                if self.phase_frame >= total {
                    self.phase = SwitchPhase::Steady;
                    self.phase_frame = 0;
                    self.phase_total_frames = 0;
                }
                (gain_in, gain_out, true)
            }
            SwitchPhase::FadingIn => {
                let total = self.phase_total_frames.max(MIN_TRANSITION_FRAMES);
                self.phase_frame += 1;
                let progress = (self.phase_frame as f64) / (total as f64);
                let gain = self.config.curve.gain_in(progress);
                if self.phase_frame >= total {
                    self.phase = SwitchPhase::Steady;
                    self.phase_frame = 0;
                    self.phase_total_frames = 0;
                }
                (gain, 0.0, true)
            }
        }
    }

    fn shape_sample(&mut self, channel: usize, raw: f64, in_transition: bool) -> f64 {
        let cleaned = sanitize_f64(raw, &mut self.telemetry);
        let limited = if in_transition && self.config.enable_slew_limit {
            let prev = self.last_out[channel];
            let delta = cleaned - prev;
            let limit = self.config.max_slew_per_sample;
            if delta > limit {
                self.telemetry.slew_limited_count =
                    self.telemetry.slew_limited_count.saturating_add(1);
                prev + limit
            } else if delta < -limit {
                self.telemetry.slew_limited_count =
                    self.telemetry.slew_limited_count.saturating_add(1);
                prev - limit
            } else {
                cleaned
            }
        } else {
            cleaned
        };
        let clamped = if in_transition {
            apply_peak_ceiling(limited, self.config.max_peak, &mut self.telemetry)
        } else {
            limited
        };
        let final_val = sanitize_f64(clamped, &mut self.telemetry);
        if in_transition {
            let abs_peak = final_val.abs();
            if abs_peak > self.telemetry.observed_transition_peak {
                self.telemetry.observed_transition_peak = abs_peak;
            }
            let step_delta = (final_val - self.last_out[channel]).abs();
            if step_delta > self.telemetry.observed_max_step_delta {
                self.telemetry.observed_max_step_delta = step_delta;
            }
        }
        final_val
    }
}

#[cfg(test)]
mod tests;
