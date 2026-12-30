use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::microtonal_synth_dsp::BeatMonitorSnapshot;
use unbound_daw_dsp::nodes::microtonal_tuning_studio::MicrotonalTuningStudioProcessor;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicrotonalTuningRtSnapshot {
    pub beat_monitor: BeatMonitorSnapshot,
    pub reference_a4_hz: f64,
    pub active_voice_count: u8,
    pub published_frames: u64,
}

impl Default for MicrotonalTuningRtSnapshot {
    fn default() -> Self {
        Self {
            beat_monitor: BeatMonitorSnapshot::default(),
            reference_a4_hz: 440.0,
            active_voice_count: 0,
            published_frames: 0,
        }
    }
}

pub struct MicrotonalTuningRtProcessor {
    processor: MicrotonalTuningStudioProcessor,
    telemetry_tx: Input<MicrotonalTuningRtSnapshot>,
    published_frames: u64,
}

impl MicrotonalTuningRtProcessor {
    fn snapshot_now(&self) -> MicrotonalTuningRtSnapshot {
        let beat_monitor = self.processor.telemetry_snapshot();
        MicrotonalTuningRtSnapshot {
            beat_monitor,
            reference_a4_hz: self.processor.reference_a4_hz(),
            active_voice_count: beat_monitor.active_voice_count,
            published_frames: self.published_frames,
        }
    }

    pub fn note_on(&mut self, midi_key: u8, velocity: u8) {
        self.processor.note_on(midi_key, velocity);
    }

    pub fn note_off(&mut self, midi_key: u8) {
        self.processor.note_off(midi_key);
    }

    pub fn all_notes_off(&mut self) {
        self.processor.all_notes_off();
    }

    pub fn set_tuning_table_hz(&mut self, freqs_hz: &[f64; 128]) {
        self.processor.set_tuning_table_hz(freqs_hz);
    }

    pub fn process_rt_block(&mut self, out_l: &mut [f32], out_r: &mut [f32]) {
        let frames = out_l.len().min(out_r.len());
        self.processor.process_range_f32(out_l, out_r, 0..frames);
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
    pub const fn processor(&self) -> &MicrotonalTuningStudioProcessor {
        &self.processor
    }

    pub fn processor_mut(&mut self) -> &mut MicrotonalTuningStudioProcessor {
        &mut self.processor
    }
}

pub struct MicrotonalTuningUiTelemetryConsumer {
    telemetry_rx: Output<MicrotonalTuningRtSnapshot>,
}

impl MicrotonalTuningUiTelemetryConsumer {
    pub fn pull_latest(&mut self) -> MicrotonalTuningRtSnapshot {
        *self.telemetry_rx.read()
    }
}

#[must_use]
pub fn create_microtonal_tuning_rt_channel(
    processor: MicrotonalTuningStudioProcessor,
) -> (
    MicrotonalTuningRtProcessor,
    MicrotonalTuningUiTelemetryConsumer,
) {
    let beat_monitor = processor.telemetry_snapshot();
    let initial = MicrotonalTuningRtSnapshot {
        beat_monitor,
        reference_a4_hz: processor.reference_a4_hz(),
        active_voice_count: beat_monitor.active_voice_count,
        published_frames: 0,
    };
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        MicrotonalTuningRtProcessor {
            processor,
            telemetry_tx,
            published_frames: 0,
        },
        MicrotonalTuningUiTelemetryConsumer { telemetry_rx },
    )
}
