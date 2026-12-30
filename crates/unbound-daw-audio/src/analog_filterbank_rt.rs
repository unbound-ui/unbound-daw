use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::analog_filterbank_dsp::AnalogFilterMeterSnapshot;
use unbound_daw_dsp::nodes::analog_filterbank_studio::AnalogFilterbankStudioProcessor;

pub struct AnalogFilterbankRtProcessor {
    processor: AnalogFilterbankStudioProcessor,
    telemetry_tx: Input<AnalogFilterMeterSnapshot>,
    published_frames: u64,
}

impl AnalogFilterbankRtProcessor {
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
        self.telemetry_tx.write(self.processor.meter_snapshot());
        self.published_frames = self.published_frames.saturating_add(1);
    }

    pub fn reset(&mut self) {
        self.processor.reset();
        self.telemetry_tx.write(self.processor.meter_snapshot());
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        self.processor.set_tempo_bpm(bpm);
    }

    #[must_use]
    pub const fn published_frames(&self) -> u64 {
        self.published_frames
    }

    #[must_use]
    pub const fn processor(&self) -> &AnalogFilterbankStudioProcessor {
        &self.processor
    }

    pub fn processor_mut(&mut self) -> &mut AnalogFilterbankStudioProcessor {
        &mut self.processor
    }
}

pub struct AnalogFilterbankUiTelemetryConsumer {
    telemetry_rx: Output<AnalogFilterMeterSnapshot>,
}

impl AnalogFilterbankUiTelemetryConsumer {
    pub fn pull_latest(&mut self) -> AnalogFilterMeterSnapshot {
        *self.telemetry_rx.read()
    }
}

#[must_use]
pub fn create_analog_filterbank_rt_channel(
    processor: AnalogFilterbankStudioProcessor,
) -> (
    AnalogFilterbankRtProcessor,
    AnalogFilterbankUiTelemetryConsumer,
) {
    let initial = processor.meter_snapshot();
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        AnalogFilterbankRtProcessor {
            processor,
            telemetry_tx,
            published_frames: 0,
        },
        AnalogFilterbankUiTelemetryConsumer { telemetry_rx },
    )
}
