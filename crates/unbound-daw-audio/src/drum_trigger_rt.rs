use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::drum_trigger_engine_dsp::{
    DrumTriggerEngine, DrumTriggerError, DrumTriggerTelemetryFrame,
};

pub struct DrumTriggerRtProcessor {
    engine: DrumTriggerEngine,
    telemetry_tx: Input<DrumTriggerTelemetryFrame>,
    published_frames: u64,
}

impl DrumTriggerRtProcessor {
    pub fn process_rt_block(
        &mut self,
        target_mono: &[f32],
        aux_sidechains: &[&[f32]],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), DrumTriggerError> {
        self.engine
            .process_block(target_mono, aux_sidechains, out_l, out_r)?;
        self.telemetry_tx.write(self.engine.telemetry());
        self.published_frames = self.published_frames.saturating_add(1);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.telemetry_tx.write(self.engine.telemetry());
    }

    #[must_use]
    pub const fn published_frames(&self) -> u64 {
        self.published_frames
    }

    #[must_use]
    pub const fn engine(&self) -> &DrumTriggerEngine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut DrumTriggerEngine {
        &mut self.engine
    }
}

pub struct DrumTriggerUiTelemetryConsumer {
    telemetry_rx: Output<DrumTriggerTelemetryFrame>,
}

impl DrumTriggerUiTelemetryConsumer {
    pub fn pull_latest(&mut self) -> DrumTriggerTelemetryFrame {
        *self.telemetry_rx.read()
    }
}

#[must_use]
pub fn create_drum_trigger_rt_channel(
    engine: DrumTriggerEngine,
) -> (DrumTriggerRtProcessor, DrumTriggerUiTelemetryConsumer) {
    let initial = engine.telemetry();
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        DrumTriggerRtProcessor {
            engine,
            telemetry_tx,
            published_frames: 0,
        },
        DrumTriggerUiTelemetryConsumer { telemetry_rx },
    )
}
