use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::acoustic_drum_kit_dsp::{
    AcousticDrumDspParams, AcousticDrumMeterSnapshot, DrumHitEvent,
};
use unbound_daw_dsp::nodes::acoustic_drum_studio::AcousticDrumStudioProcessor;

pub struct AcousticDrumRtProcessor {
    processor: AcousticDrumStudioProcessor,
    telemetry_tx: Input<AcousticDrumMeterSnapshot>,
    published_frames: u64,
}

impl AcousticDrumRtProcessor {
    pub fn process_rt_block(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let snapshot = self.processor.process_block_stereo(out_l, out_r);
        self.telemetry_tx.write(snapshot);
        self.published_frames = self.published_frames.saturating_add(1);
    }

    pub fn update_params(&mut self, params: &AcousticDrumDspParams) {
        self.processor.update_dsp_params(params);
    }

    pub fn trigger_hit(&mut self, event: DrumHitEvent) {
        self.processor.trigger_hit(event);
    }

    pub fn note_on(&mut self, midi_note: u8, velocity: f64) {
        self.processor.note_on(midi_note, velocity);
    }

    pub fn note_off(&mut self, midi_note: u8) {
        self.processor.note_off(midi_note);
    }

    pub fn control_change(&mut self, controller: u8, value_u7: u8) {
        self.processor.control_change(controller, value_u7);
    }

    pub fn choke_hihat(&mut self, decay_ms: f32) {
        self.processor.choke_hihat(decay_ms);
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
    pub const fn processor(&self) -> &AcousticDrumStudioProcessor {
        &self.processor
    }

    pub fn processor_mut(&mut self) -> &mut AcousticDrumStudioProcessor {
        &mut self.processor
    }
}

pub struct AcousticDrumUiTelemetryConsumer {
    telemetry_rx: Output<AcousticDrumMeterSnapshot>,
}

impl AcousticDrumUiTelemetryConsumer {
    pub fn pull_latest(&mut self) -> AcousticDrumMeterSnapshot {
        *self.telemetry_rx.read()
    }
}

#[must_use]
pub fn create_acoustic_drum_rt_channel(
    processor: AcousticDrumStudioProcessor,
) -> (AcousticDrumRtProcessor, AcousticDrumUiTelemetryConsumer) {
    let initial = processor.last_telemetry();
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        AcousticDrumRtProcessor {
            processor,
            telemetry_tx,
            published_frames: 0,
        },
        AcousticDrumUiTelemetryConsumer { telemetry_rx },
    )
}
