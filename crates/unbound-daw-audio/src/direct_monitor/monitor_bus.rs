use std::f32::consts::FRAC_PI_2;

use rtrb::{Consumer, Producer, RingBuffer};
use thiserror::Error;

use crate::direct_monitor::low_latency_policy::BufferTier;

pub const MAX_MONITOR_CHANNELS: usize = 64;
pub const DEFAULT_MONITOR_SMOOTH_MS: f32 = 5.0;
pub const MIN_MONITOR_RING_FRAMES: usize = 256;
pub const MAX_MONITOR_GAIN: f32 = 2.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-18;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MonitorBusError {
    #[error("invalid sample rate: {0} Hz")]
    InvalidSampleRate(u32),
    #[error("invalid monitor ring capacity: {0} frames")]
    InvalidRingCapacity(usize),
    #[error("monitor track slot {0} out of bounds (max {1})")]
    TrackSlotOutOfBounds(usize, usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectMonitorMode {
    Off,
    DirectZeroLatency,
    LowLatencySafe,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoSample {
    pub left: f32,
    pub right: f32,
}

impl StereoSample {
    pub const ZERO: Self = Self {
        left: 0.0,
        right: 0.0,
    };

    #[inline]
    pub fn sanitized(left: f32, right: f32) -> Self {
        Self {
            left: sanitize_sample(left),
            right: sanitize_sample(right),
        }
    }
}

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        sample.clamp(-1.0, 1.0)
    }
}

#[inline]
fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
fn equal_power_pan_gains(pan: f32) -> (f32, f32) {
    let clamped = pan.clamp(-1.0, 1.0);
    let angle = (clamped + 1.0) * 0.5 * FRAC_PI_2;
    (angle.cos(), angle.sin())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorTrackChannel {
    armed: bool,
    mode: DirectMonitorMode,
    current_gain: f32,
    target_gain: f32,
    current_pan: f32,
    target_pan: f32,
    safe_wet_trim: f32,
}

impl MonitorTrackChannel {
    pub const fn new() -> Self {
        Self {
            armed: false,
            mode: DirectMonitorMode::Off,
            current_gain: 0.0,
            target_gain: 0.0,
            current_pan: 0.0,
            target_pan: 0.0,
            safe_wet_trim: 1.0,
        }
    }

    pub fn set_armed(&mut self, armed: bool) {
        self.armed = armed;
    }

    pub const fn is_armed(self) -> bool {
        self.armed
    }

    pub fn set_mode(&mut self, mode: DirectMonitorMode) {
        self.mode = mode;
    }

    pub const fn mode(self) -> DirectMonitorMode {
        self.mode
    }

    pub fn set_target_gain(&mut self, gain: f32) {
        if gain.is_finite() {
            self.target_gain = gain.clamp(0.0, MAX_MONITOR_GAIN);
        }
    }

    pub fn set_target_gain_db(&mut self, gain_db: f32) {
        if !gain_db.is_finite() || gain_db <= -120.0 {
            self.target_gain = 0.0;
        } else {
            let linear = 10.0_f32.powf(gain_db / 20.0);
            self.target_gain = linear.clamp(0.0, MAX_MONITOR_GAIN);
        }
    }

    pub fn set_target_pan(&mut self, pan: f32) {
        if pan.is_finite() {
            self.target_pan = pan.clamp(-1.0, 1.0);
        }
    }

    pub fn set_safe_wet_trim(&mut self, trim: f32) {
        if trim.is_finite() {
            self.safe_wet_trim = trim.clamp(0.0, 1.0);
        }
    }

    pub fn snap_parameters(&mut self) {
        let effective_gain = self.effective_target_gain();
        self.current_gain = effective_gain;
        self.current_pan = self.target_pan;
    }

    pub const fn current_gain(self) -> f32 {
        self.current_gain
    }

    pub const fn current_pan(self) -> f32 {
        self.current_pan
    }

    #[inline]
    fn effective_target_gain(self) -> f32 {
        if !self.armed {
            return 0.0;
        }
        match self.mode {
            DirectMonitorMode::Off => 0.0,
            DirectMonitorMode::DirectZeroLatency => self.target_gain,
            DirectMonitorMode::LowLatencySafe => self.target_gain * self.safe_wet_trim,
        }
    }

    #[inline]
    fn step_gains(&mut self, smooth_alpha: f32) -> (f32, f32) {
        let desired_gain = self.effective_target_gain();
        self.current_gain =
            flush_denormal(self.current_gain + (desired_gain - self.current_gain) * smooth_alpha);
        self.current_pan =
            flush_denormal(self.current_pan + (self.target_pan - self.current_pan) * smooth_alpha);
        let (pan_l, pan_r) = equal_power_pan_gains(self.current_pan);
        (self.current_gain * pan_l, self.current_gain * pan_r)
    }
}

impl Default for MonitorTrackChannel {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MonitorPushStats {
    pub frames_pushed: usize,
    pub frames_dropped: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MonitorMixStats {
    pub frames_mixed: usize,
    pub ring_available_before: usize,
    pub ring_underruns: usize,
    pub ring_dropped_excess: usize,
    pub measured_loopback_frames: usize,
    pub max_sample_delta: f32,
}

pub struct DirectMonitorInputProducer {
    producer: Producer<StereoSample>,
    dropped_frames_total: u64,
}

impl DirectMonitorInputProducer {
    pub fn push_planar_stereo(&mut self, left: &[f32], right: &[f32]) -> MonitorPushStats {
        let frames = left.len().min(right.len());
        let mut pushed = 0usize;
        let mut dropped = 0usize;
        for i in 0..frames {
            let sample = StereoSample::sanitized(left[i], right[i]);
            if self.producer.push(sample).is_ok() {
                pushed += 1;
            } else {
                dropped += 1;
            }
        }
        self.dropped_frames_total = self.dropped_frames_total.saturating_add(dropped as u64);
        MonitorPushStats {
            frames_pushed: pushed,
            frames_dropped: dropped,
        }
    }

    pub fn push_interleaved_stereo(&mut self, interleaved: &[f32]) -> MonitorPushStats {
        let frames = interleaved.len() / 2;
        let mut pushed = 0usize;
        let mut dropped = 0usize;
        for i in 0..frames {
            let idx = i * 2;
            let sample = StereoSample::sanitized(interleaved[idx], interleaved[idx + 1]);
            if self.producer.push(sample).is_ok() {
                pushed += 1;
            } else {
                dropped += 1;
            }
        }
        self.dropped_frames_total = self.dropped_frames_total.saturating_add(dropped as u64);
        MonitorPushStats {
            frames_pushed: pushed,
            frames_dropped: dropped,
        }
    }

    pub fn available_slots(&self) -> usize {
        self.producer.slots()
    }

    pub const fn dropped_frames_total(&self) -> u64 {
        self.dropped_frames_total
    }
}

pub struct DirectMonitorBus {
    consumer: Consumer<StereoSample>,
    sample_rate_hz: u32,
    active_buffer_frames: usize,
    smooth_alpha: f32,
    global_mode: DirectMonitorMode,
    channels: [MonitorTrackChannel; MAX_MONITOR_CHANNELS],
    active_channel_count: usize,
    last_out_left: f32,
    last_out_right: f32,
    total_underruns: u64,
    total_dropped_excess: u64,
}

impl DirectMonitorBus {
    pub fn set_global_mode(&mut self, mode: DirectMonitorMode) {
        self.global_mode = mode;
    }

    pub const fn global_mode(&self) -> DirectMonitorMode {
        self.global_mode
    }

    pub fn set_active_buffer_tier(&mut self, tier: BufferTier) {
        self.active_buffer_frames = tier.frames_usize();
    }

    pub const fn active_buffer_frames(&self) -> usize {
        self.active_buffer_frames
    }

    pub const fn max_loopback_frames(&self) -> usize {
        self.active_buffer_frames.saturating_mul(2)
    }

    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn channel_mut(
        &mut self,
        slot: usize,
    ) -> Result<&mut MonitorTrackChannel, MonitorBusError> {
        if slot >= MAX_MONITOR_CHANNELS {
            return Err(MonitorBusError::TrackSlotOutOfBounds(
                slot,
                MAX_MONITOR_CHANNELS,
            ));
        }
        if slot + 1 > self.active_channel_count {
            self.active_channel_count = slot + 1;
        }
        Ok(&mut self.channels[slot])
    }

    pub fn channel(&self, slot: usize) -> Option<&MonitorTrackChannel> {
        self.channels.get(slot)
    }

    pub fn set_smoothing_ms(&mut self, smooth_ms: f32) {
        self.smooth_alpha = compute_smooth_alpha(self.sample_rate_hz, smooth_ms);
    }

    pub fn available_input_frames(&self) -> usize {
        self.consumer.slots()
    }

    pub const fn total_underruns(&self) -> u64 {
        self.total_underruns
    }

    pub const fn total_dropped_excess(&self) -> u64 {
        self.total_dropped_excess
    }

    pub fn mix_into_output(
        &mut self,
        daw_left: &mut [f32],
        daw_right: &mut [f32],
        frames: usize,
    ) -> MonitorMixStats {
        let count = frames.min(daw_left.len()).min(daw_right.len());
        let ring_available_before = self.consumer.slots();
        let max_allowed = self.max_loopback_frames().max(count);
        let mut ring_dropped_excess = 0usize;

        if ring_available_before > max_allowed {
            let excess = ring_available_before - max_allowed;
            for _ in 0..excess {
                if self.consumer.pop().is_ok() {
                    ring_dropped_excess += 1;
                } else {
                    break;
                }
            }
            self.total_dropped_excess = self
                .total_dropped_excess
                .saturating_add(ring_dropped_excess as u64);
        }

        let measured_loopback_frames = self.consumer.slots();
        let mut ring_underruns = 0usize;
        let mut max_sample_delta = 0.0_f32;
        let active_slots = self.active_channel_count.min(MAX_MONITOR_CHANNELS);
        let global_enabled = self.global_mode != DirectMonitorMode::Off;

        for i in 0..count {
            let input_sample = match self.consumer.pop() {
                Ok(sample) => sample,
                Err(_) => {
                    ring_underruns += 1;
                    StereoSample::ZERO
                }
            };

            let mut sum_gain_l = 0.0_f32;
            let mut sum_gain_r = 0.0_f32;
            if global_enabled {
                for ch in &mut self.channels[..active_slots] {
                    let (gl, gr) = ch.step_gains(self.smooth_alpha);
                    sum_gain_l += gl;
                    sum_gain_r += gr;
                }
            } else {
                for ch in &mut self.channels[..active_slots] {
                    let prev_mode = ch.mode;
                    ch.mode = DirectMonitorMode::Off;
                    let (gl, gr) = ch.step_gains(self.smooth_alpha);
                    ch.mode = prev_mode;
                    sum_gain_l += gl;
                    sum_gain_r += gr;
                }
            }

            let base_l = sanitize_sample(daw_left[i]);
            let base_r = sanitize_sample(daw_right[i]);
            let out_l = sanitize_sample(base_l + input_sample.left * sum_gain_l);
            let out_r = sanitize_sample(base_r + input_sample.right * sum_gain_r);

            let delta_l = (out_l - self.last_out_left).abs();
            let delta_r = (out_r - self.last_out_right).abs();
            max_sample_delta = max_sample_delta.max(delta_l).max(delta_r);
            self.last_out_left = out_l;
            self.last_out_right = out_r;

            daw_left[i] = out_l;
            daw_right[i] = out_r;
        }

        self.total_underruns = self.total_underruns.saturating_add(ring_underruns as u64);

        MonitorMixStats {
            frames_mixed: count,
            ring_available_before,
            ring_underruns,
            ring_dropped_excess,
            measured_loopback_frames,
            max_sample_delta,
        }
    }
}

fn compute_smooth_alpha(sample_rate_hz: u32, smooth_ms: f32) -> f32 {
    if !smooth_ms.is_finite() || smooth_ms <= 0.0 || sample_rate_hz == 0 {
        return 1.0;
    }
    let tau_samples = (smooth_ms * 0.001) * (sample_rate_hz as f32);
    if tau_samples <= 1.0 {
        1.0
    } else {
        1.0 - (-1.0_f32 / tau_samples).exp()
    }
}

pub fn create_direct_monitor_pair(
    sample_rate_hz: u32,
    tier: BufferTier,
    ring_capacity_frames: usize,
) -> Result<(DirectMonitorInputProducer, DirectMonitorBus), MonitorBusError> {
    if sample_rate_hz == 0 {
        return Err(MonitorBusError::InvalidSampleRate(sample_rate_hz));
    }
    let min_required = (tier.frames_usize().saturating_mul(4)).max(MIN_MONITOR_RING_FRAMES);
    if ring_capacity_frames < min_required {
        return Err(MonitorBusError::InvalidRingCapacity(ring_capacity_frames));
    }
    let (producer, consumer) = RingBuffer::<StereoSample>::new(ring_capacity_frames);
    let input = DirectMonitorInputProducer {
        producer,
        dropped_frames_total: 0,
    };
    let bus = DirectMonitorBus {
        consumer,
        sample_rate_hz,
        active_buffer_frames: tier.frames_usize(),
        smooth_alpha: compute_smooth_alpha(sample_rate_hz, DEFAULT_MONITOR_SMOOTH_MS),
        global_mode: DirectMonitorMode::DirectZeroLatency,
        channels: [MonitorTrackChannel::new(); MAX_MONITOR_CHANNELS],
        active_channel_count: 0,
        last_out_left: 0.0,
        last_out_right: 0.0,
        total_underruns: 0,
        total_dropped_excess: 0,
    };
    Ok((input, bus))
}
