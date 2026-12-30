use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::nodes::spatial_studio_adapter::{
    SpatialStudioNode, SpatialStudioTelemetrySnapshot,
};

pub struct SpatialStudioRtProcessor {
    processor: Box<SpatialStudioNode>,
    telemetry_tx: Input<SpatialStudioTelemetrySnapshot>,
    published_frames: u64,
}

impl SpatialStudioRtProcessor {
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
        self.telemetry_tx.write(self.processor.last_telemetry());
        self.published_frames = self.published_frames.saturating_add(1);
    }

    pub fn reset(&mut self) {
        self.processor.reset();
        self.telemetry_tx.write(self.processor.last_telemetry());
    }

    #[must_use]
    pub const fn published_frames(&self) -> u64 {
        self.published_frames
    }

    #[must_use]
    pub fn processor(&self) -> &SpatialStudioNode {
        &self.processor
    }

    pub fn processor_mut(&mut self) -> &mut SpatialStudioNode {
        &mut self.processor
    }
}

pub struct SpatialStudioUiTelemetryConsumer {
    telemetry_rx: Output<SpatialStudioTelemetrySnapshot>,
}

impl SpatialStudioUiTelemetryConsumer {
    pub fn pull_latest(&mut self) -> SpatialStudioTelemetrySnapshot {
        *self.telemetry_rx.read()
    }
}

#[must_use]
pub fn create_spatial_studio_rt_channel(
    processor: Box<SpatialStudioNode>,
) -> (SpatialStudioRtProcessor, SpatialStudioUiTelemetryConsumer) {
    let initial = processor.last_telemetry();
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        SpatialStudioRtProcessor {
            processor,
            telemetry_tx,
            published_frames: 0,
        },
        SpatialStudioUiTelemetryConsumer { telemetry_rx },
    )
}
