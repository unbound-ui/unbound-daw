use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::film_cue_audio_dsp::CueBlockTelemetry;
use unbound_daw_dsp::nodes::film_scoring_cue_adapter::FilmScoringCueNode;

pub struct FilmScoringRtProcessor {
    processor: FilmScoringCueNode,
    telemetry_tx: Input<CueBlockTelemetry>,
    published_frames: u64,
}

impl FilmScoringRtProcessor {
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

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        self.processor.set_tempo_bpm(bpm);
    }

    pub fn set_transport_sample(&mut self, sample: u64) {
        self.processor.set_transport_sample(sample);
    }

    #[must_use]
    pub const fn published_frames(&self) -> u64 {
        self.published_frames
    }

    #[must_use]
    pub const fn processor(&self) -> &FilmScoringCueNode {
        &self.processor
    }

    pub fn processor_mut(&mut self) -> &mut FilmScoringCueNode {
        &mut self.processor
    }
}

pub struct FilmScoringUiTelemetryConsumer {
    telemetry_rx: Output<CueBlockTelemetry>,
}

impl FilmScoringUiTelemetryConsumer {
    pub fn pull_latest(&mut self) -> CueBlockTelemetry {
        *self.telemetry_rx.read()
    }
}

#[must_use]
pub fn create_film_scoring_rt_channel(
    processor: FilmScoringCueNode,
) -> (FilmScoringRtProcessor, FilmScoringUiTelemetryConsumer) {
    let initial = processor.last_telemetry();
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        FilmScoringRtProcessor {
            processor,
            telemetry_tx,
            published_frames: 0,
        },
        FilmScoringUiTelemetryConsumer { telemetry_rx },
    )
}
