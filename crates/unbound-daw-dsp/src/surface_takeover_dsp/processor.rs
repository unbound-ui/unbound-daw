use crate::BLOCK_FRAMES;
use crate::surface_takeover_dsp::feedback::MotorFeedbackController;
use crate::surface_takeover_dsp::smoother_14bit::HighResSmoother;
use crate::surface_takeover_dsp::takeover::TakeoverEngine;
use crate::surface_takeover_dsp::types::{
    DEFAULT_SAMPLE_RATE_HZ, EVENT_RING_CAPACITY, HardwareInputEvent, HardwareInputKind,
    MAX_SURFACE_CHANNELS, MotorFeedbackFrame, SurfaceChannelConfig, TakeoverMode,
    TakeoverTelemetry, u7_to_unit, u14_to_unit,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FixedEventRing<const N: usize> {
    slots: [Option<HardwareInputEvent>; N],
    head: usize,
    len: usize,
}

impl<const N: usize> Default for FixedEventRing<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> FixedEventRing<N> {
    pub const fn new() -> Self {
        Self {
            slots: [None; N],
            head: 0,
            len: 0,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn is_full(&self) -> bool {
        self.len >= N
    }

    pub const fn capacity(&self) -> usize {
        N
    }

    pub fn clear(&mut self) {
        self.slots = [None; N];
        self.head = 0;
        self.len = 0;
    }

    pub fn push(&mut self, event: HardwareInputEvent) -> bool {
        if N == 0 || self.len >= N {
            return false;
        }
        let tail = (self.head + self.len) % N;
        self.slots[tail] = Some(event);
        self.len += 1;
        true
    }

    pub fn pop(&mut self) -> Option<HardwareInputEvent> {
        if N == 0 || self.len == 0 {
            return None;
        }
        let item = self.slots[self.head].take();
        self.head = (self.head + 1) % N;
        self.len -= 1;
        item
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceTakeoverChannel {
    channel: u8,
    takeover: TakeoverEngine,
    smoother: HighResSmoother,
    feedback: MotorFeedbackController,
    pending_events: FixedEventRing<EVENT_RING_CAPACITY>,
    sample_counter: u64,
}

impl SurfaceTakeoverChannel {
    pub fn new(channel: u8, config: SurfaceChannelConfig, sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 1_000.0 {
            sample_rate_hz
        } else {
            DEFAULT_SAMPLE_RATE_HZ
        };
        Self {
            channel,
            takeover: TakeoverEngine::new(config.takeover, config.initial_value),
            smoother: HighResSmoother::new(config.smoother, sr, config.initial_value),
            feedback: MotorFeedbackController::new(
                channel,
                config.feedback,
                sr,
                config.initial_value,
            ),
            pending_events: FixedEventRing::new(),
            sample_counter: 0,
        }
    }

    pub fn reset(&mut self, initial_value: f64) {
        self.takeover.reset(initial_value);
        self.smoother.reset(initial_value);
        self.feedback.reset(initial_value);
        self.pending_events.clear();
        self.sample_counter = 0;
    }

    pub fn set_takeover_mode(&mut self, mode: TakeoverMode) {
        self.takeover.set_mode(mode);
    }

    pub fn enqueue_event(&mut self, event: HardwareInputEvent) -> bool {
        self.pending_events.push(event)
    }

    pub fn apply_event_now(&mut self, kind: HardwareInputKind) {
        match kind {
            HardwareInputKind::AbsoluteNormalized(val) => {
                let target = self.takeover.apply_hardware_absolute(val);
                if let Some(hw) = self.takeover.last_hardware_value() {
                    self.feedback.notify_hardware_move(hw, self.sample_counter);
                }
                if self.takeover.is_locked()
                    || self.takeover.config().mode == TakeoverMode::ValueScaling
                {
                    self.smoother.push_target(target);
                }
            }
            HardwareInputKind::Absolute14Bit(raw) => {
                let norm = u14_to_unit(raw);
                let target = self.takeover.apply_hardware_absolute(norm);
                if let Some(hw) = self.takeover.last_hardware_value() {
                    self.feedback.notify_hardware_move(hw, self.sample_counter);
                }
                if self.takeover.is_locked()
                    || self.takeover.config().mode == TakeoverMode::ValueScaling
                {
                    self.smoother.push_target(target);
                }
            }
            HardwareInputKind::Absolute7Bit(raw) => {
                let norm = u7_to_unit(raw);
                let target = self.takeover.apply_hardware_absolute(norm);
                if let Some(hw) = self.takeover.last_hardware_value() {
                    self.feedback.notify_hardware_move(hw, self.sample_counter);
                }
                if self.takeover.is_locked()
                    || self.takeover.config().mode == TakeoverMode::ValueScaling
                {
                    self.smoother.push_target(target);
                }
            }
            HardwareInputKind::RelativeRawByte(byte) => {
                let target = self.takeover.apply_relative_byte(byte);
                self.feedback
                    .notify_hardware_move(target, self.sample_counter);
                self.smoother.push_target(target);
            }
            HardwareInputKind::TouchChanged(touched) => {
                self.feedback.set_touched(touched, self.sample_counter);
            }
            HardwareInputKind::HostTargetChanged(host_target) => {
                self.takeover.set_software_target(host_target);
                self.smoother
                    .set_target_direct(self.takeover.software_value());
            }
        }
    }

    pub fn process_block(
        &mut self,
        events: &[HardwareInputEvent],
        out_values: &mut [f64; BLOCK_FRAMES],
        out_feedback: &mut [Option<MotorFeedbackFrame>; BLOCK_FRAMES],
    ) -> usize {
        self.process_frames(
            events,
            out_values.as_mut_slice(),
            out_feedback.as_mut_slice(),
        )
    }

    pub fn process_frames(
        &mut self,
        events: &[HardwareInputEvent],
        out_values: &mut [f64],
        out_feedback: &mut [Option<MotorFeedbackFrame>],
    ) -> usize {
        let frames = out_values.len().min(out_feedback.len());
        let mut staged = [None; EVENT_RING_CAPACITY];
        let mut staged_count = 0_usize;
        while let Some(ev) = self.pending_events.pop() {
            if staged_count < EVENT_RING_CAPACITY {
                staged[staged_count] = Some(ev);
                staged_count += 1;
            }
        }

        let mut emitted = 0_usize;
        let mut i = 0_usize;
        while i < frames {
            let mut s = 0_usize;
            while s < staged_count {
                if let Some(ev) = staged[s]
                    && ev.sample_offset == i
                {
                    self.apply_event_now(ev.kind);
                }
                s += 1;
            }

            let mut e = 0_usize;
            while e < events.len() {
                if events[e].sample_offset == i {
                    self.apply_event_now(events[e].kind);
                }
                e += 1;
            }

            let smoothed = self.smoother.next_sample();
            out_values[i] = smoothed;

            let fb = self
                .feedback
                .poll_sample(self.takeover.software_value(), self.sample_counter);
            if fb.is_some() {
                emitted += 1;
            }
            out_feedback[i] = fb;

            self.sample_counter = self.sample_counter.saturating_add(1);
            i += 1;
        }
        emitted
    }

    pub fn telemetry(&self) -> TakeoverTelemetry {
        TakeoverTelemetry {
            channel: self.channel,
            status: self.takeover.status(),
            hardware_value: self
                .takeover
                .last_hardware_value()
                .unwrap_or(self.takeover.software_value()),
            software_target: self.takeover.software_value(),
            smoothed_output: self.smoother.current(),
            is_touched: self.feedback.is_touched(),
            jitter_suppressed_count: self.smoother.jitter_suppressed_count(),
            feedback_sent_count: self.feedback.feedback_sent_count(),
            feedback_suppressed_count: self.feedback.feedback_suppressed_count(),
            last_suppress_reason: self.feedback.last_suppress_reason(),
        }
    }

    pub const fn sample_counter(&self) -> u64 {
        self.sample_counter
    }

    pub const fn takeover(&self) -> &TakeoverEngine {
        &self.takeover
    }

    pub const fn smoother(&self) -> &HighResSmoother {
        &self.smoother
    }

    pub const fn feedback(&self) -> &MotorFeedbackController {
        &self.feedback
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceTakeoverBank {
    channels: [SurfaceTakeoverChannel; MAX_SURFACE_CHANNELS],
    active_channels: usize,
}

impl SurfaceTakeoverBank {
    pub fn new(active_channels: usize, config: SurfaceChannelConfig, sample_rate_hz: f64) -> Self {
        let clamped = active_channels.clamp(1, MAX_SURFACE_CHANNELS);
        let channels = core::array::from_fn(|idx| {
            SurfaceTakeoverChannel::new(idx as u8, config, sample_rate_hz)
        });
        Self {
            channels,
            active_channels: clamped,
        }
    }

    pub const fn active_channels(&self) -> usize {
        self.active_channels
    }

    pub fn channel(&self, index: usize) -> Option<&SurfaceTakeoverChannel> {
        if index < self.active_channels {
            Some(&self.channels[index])
        } else {
            None
        }
    }

    pub fn channel_mut(&mut self, index: usize) -> Option<&mut SurfaceTakeoverChannel> {
        if index < self.active_channels {
            Some(&mut self.channels[index])
        } else {
            None
        }
    }

    pub fn process_block_channel(
        &mut self,
        index: usize,
        events: &[HardwareInputEvent],
        out_values: &mut [f64; BLOCK_FRAMES],
        out_feedback: &mut [Option<MotorFeedbackFrame>; BLOCK_FRAMES],
    ) -> usize {
        if index >= self.active_channels {
            out_values.fill(0.0);
            out_feedback.fill(None);
            return 0;
        }
        self.channels[index].process_block(events, out_values, out_feedback)
    }

    pub fn telemetry_snapshot(&self) -> [TakeoverTelemetry; MAX_SURFACE_CHANNELS] {
        core::array::from_fn(|idx| self.channels[idx].telemetry())
    }
}

pub fn render_channel_offline_reference(
    channel_id: u8,
    config: SurfaceChannelConfig,
    sample_rate_hz: f64,
    total_frames: usize,
    events: &[HardwareInputEvent],
    out_values: &mut [f64],
    out_feedback: &mut [Option<MotorFeedbackFrame>],
) -> usize {
    let mut channel = SurfaceTakeoverChannel::new(channel_id, config, sample_rate_hz);
    let len = total_frames.min(out_values.len()).min(out_feedback.len());
    channel.process_frames(events, &mut out_values[..len], &mut out_feedback[..len])
}
