use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::nodes::tonewheel_organ_studio::TonewheelOrganStudioProcessor;
use unbound_daw_dsp::tonewheel_rotary_dsp::{DspOrganRotaryParams, OrganRotaryMeterSnapshot};

pub struct TonewheelOrganRtProcessor {
    processor: TonewheelOrganStudioProcessor,
    telemetry_tx: Input<OrganRotaryMeterSnapshot>,
    published_frames: u64,
}

impl TonewheelOrganRtProcessor {
    pub fn process_rt_block(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let snapshot = self.processor.process_block_stereo(out_l, out_r);
        self.telemetry_tx.write(snapshot);
        self.published_frames = self.published_frames.saturating_add(1);
    }

    pub fn update_params(&mut self, params: &DspOrganRotaryParams) {
        self.processor.update_dsp_params(params);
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

    pub fn reset(&mut self) {
        self.processor.reset();
        self.telemetry_tx.write(self.processor.last_telemetry());
    }

    #[must_use]
    pub const fn published_frames(&self) -> u64 {
        self.published_frames
    }

    #[must_use]
    pub const fn processor(&self) -> &TonewheelOrganStudioProcessor {
        &self.processor
    }

    pub fn processor_mut(&mut self) -> &mut TonewheelOrganStudioProcessor {
        &mut self.processor
    }
}

pub struct TonewheelOrganUiTelemetryConsumer {
    telemetry_rx: Output<OrganRotaryMeterSnapshot>,
}

impl TonewheelOrganUiTelemetryConsumer {
    pub fn pull_latest(&mut self) -> OrganRotaryMeterSnapshot {
        *self.telemetry_rx.read()
    }
}

#[must_use]
pub fn create_tonewheel_organ_rt_channel(
    processor: TonewheelOrganStudioProcessor,
) -> (TonewheelOrganRtProcessor, TonewheelOrganUiTelemetryConsumer) {
    let initial = processor.last_telemetry();
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        TonewheelOrganRtProcessor {
            processor,
            telemetry_tx,
            published_frames: 0,
        },
        TonewheelOrganUiTelemetryConsumer { telemetry_rx },
    )
}
