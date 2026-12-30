use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::guitar_strum_articulation_dsp::GuitarDspTelemetry;
use unbound_daw_dsp::nodes::guitar_tab_studio_adapter::GuitarTabStudioNode;

pub struct GuitarTabRtProcessor {
    processor: Box<GuitarTabStudioNode>,
    telemetry_tx: Input<GuitarDspTelemetry>,
    published_frames: u64,
}

impl GuitarTabRtProcessor {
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
    pub fn processor(&self) -> &GuitarTabStudioNode {
        &self.processor
    }

    pub fn processor_mut(&mut self) -> &mut GuitarTabStudioNode {
        &mut self.processor
    }
}

pub struct GuitarTabUiTelemetryConsumer {
    telemetry_rx: Output<GuitarDspTelemetry>,
}

impl GuitarTabUiTelemetryConsumer {
    pub fn pull_latest(&mut self) -> GuitarDspTelemetry {
        *self.telemetry_rx.read()
    }
}

#[must_use]
pub fn create_guitar_tab_rt_channel(
    processor: Box<GuitarTabStudioNode>,
) -> (GuitarTabRtProcessor, GuitarTabUiTelemetryConsumer) {
    let initial = processor.last_telemetry();
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        GuitarTabRtProcessor {
            processor,
            telemetry_tx,
            published_frames: 0,
        },
        GuitarTabUiTelemetryConsumer { telemetry_rx },
    )
}
