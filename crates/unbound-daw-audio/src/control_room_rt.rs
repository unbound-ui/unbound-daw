use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::nodes::control_room_monitor::{
    ControlRoomMonitorProcessor, ControlRoomMonitorTelemetrySnapshot,
};

pub struct ControlRoomRtProcessor {
    processor: ControlRoomMonitorProcessor,
    telemetry_tx: Input<ControlRoomMonitorTelemetrySnapshot>,
    published_frames: u64,
}

impl ControlRoomRtProcessor {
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
        self.telemetry_tx.write(self.processor.telemetry_snapshot());
        self.published_frames = self.published_frames.saturating_add(1);
    }

    pub fn reset(&mut self) {
        self.processor.reset();
        self.telemetry_tx.write(self.processor.telemetry_snapshot());
    }

    #[must_use]
    pub const fn published_frames(&self) -> u64 {
        self.published_frames
    }

    #[must_use]
    pub const fn processor(&self) -> &ControlRoomMonitorProcessor {
        &self.processor
    }

    pub fn processor_mut(&mut self) -> &mut ControlRoomMonitorProcessor {
        &mut self.processor
    }
}

pub struct ControlRoomUiTelemetryConsumer {
    telemetry_rx: Output<ControlRoomMonitorTelemetrySnapshot>,
}

impl ControlRoomUiTelemetryConsumer {
    pub fn pull_latest(&mut self) -> ControlRoomMonitorTelemetrySnapshot {
        *self.telemetry_rx.read()
    }
}

#[must_use]
pub fn create_control_room_rt_channel(
    processor: ControlRoomMonitorProcessor,
) -> (ControlRoomRtProcessor, ControlRoomUiTelemetryConsumer) {
    let initial = processor.telemetry_snapshot();
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        ControlRoomRtProcessor {
            processor,
            telemetry_tx,
            published_frames: 0,
        },
        ControlRoomUiTelemetryConsumer { telemetry_rx },
    )
}
