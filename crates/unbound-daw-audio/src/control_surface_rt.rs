use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::nodes::control_surface_takeover::{
    CONTROL_SURFACE_ACTIVE_CHANNELS, ControlSurfaceTakeoverProcessor,
};
use unbound_daw_dsp::surface_takeover_dsp::{
    HardwareInputEvent, MAX_SURFACE_CHANNELS, MotorFeedbackFrame, TakeoverTelemetry,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlSurfaceRtSnapshot {
    pub channels: [TakeoverTelemetry; MAX_SURFACE_CHANNELS],
    pub last_feedback: [Option<MotorFeedbackFrame>; MAX_SURFACE_CHANNELS],
    pub active_channels: usize,
    pub total_feedback_emitted: u64,
    pub published_frames: u64,
}

impl Default for ControlSurfaceRtSnapshot {
    fn default() -> Self {
        Self {
            channels: [TakeoverTelemetry::default(); MAX_SURFACE_CHANNELS],
            last_feedback: [None; MAX_SURFACE_CHANNELS],
            active_channels: CONTROL_SURFACE_ACTIVE_CHANNELS,
            total_feedback_emitted: 0,
            published_frames: 0,
        }
    }
}

pub struct ControlSurfaceRtProcessor {
    processor: ControlSurfaceTakeoverProcessor,
    telemetry_tx: Input<ControlSurfaceRtSnapshot>,
    published_frames: u64,
}

impl ControlSurfaceRtProcessor {
    fn snapshot_now(&self) -> ControlSurfaceRtSnapshot {
        ControlSurfaceRtSnapshot {
            channels: self.processor.telemetry_snapshot(),
            last_feedback: *self.processor.last_feedback_frames(),
            active_channels: CONTROL_SURFACE_ACTIVE_CHANNELS,
            total_feedback_emitted: self.processor.total_feedback_emitted(),
            published_frames: self.published_frames,
        }
    }

    pub fn enqueue_hardware_event(&mut self, channel: usize, event: HardwareInputEvent) -> bool {
        self.processor.enqueue_hardware_event(channel, event)
    }

    pub fn process_rt_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let frames = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        self.processor
            .process_range_f32(in_l, in_r, out_l, out_r, 0, frames);
        self.published_frames = self.published_frames.saturating_add(1);
        self.telemetry_tx.write(self.snapshot_now());
    }

    pub fn reset(&mut self) {
        self.processor.reset();
        self.published_frames = 0;
        self.telemetry_tx.write(self.snapshot_now());
    }

    #[must_use]
    pub const fn published_frames(&self) -> u64 {
        self.published_frames
    }

    #[must_use]
    pub const fn processor(&self) -> &ControlSurfaceTakeoverProcessor {
        &self.processor
    }

    pub fn processor_mut(&mut self) -> &mut ControlSurfaceTakeoverProcessor {
        &mut self.processor
    }
}

pub struct ControlSurfaceUiTelemetryConsumer {
    telemetry_rx: Output<ControlSurfaceRtSnapshot>,
}

impl ControlSurfaceUiTelemetryConsumer {
    pub fn pull_latest(&mut self) -> ControlSurfaceRtSnapshot {
        *self.telemetry_rx.read()
    }
}

#[must_use]
pub fn create_control_surface_rt_channel(
    processor: ControlSurfaceTakeoverProcessor,
) -> (ControlSurfaceRtProcessor, ControlSurfaceUiTelemetryConsumer) {
    let initial = ControlSurfaceRtSnapshot {
        channels: processor.telemetry_snapshot(),
        last_feedback: *processor.last_feedback_frames(),
        active_channels: CONTROL_SURFACE_ACTIVE_CHANNELS,
        total_feedback_emitted: processor.total_feedback_emitted(),
        published_frames: 0,
    };
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        ControlSurfaceRtProcessor {
            processor,
            telemetry_tx,
            published_frames: 0,
        },
        ControlSurfaceUiTelemetryConsumer { telemetry_rx },
    )
}
