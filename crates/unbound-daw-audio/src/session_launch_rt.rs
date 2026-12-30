use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::nodes::session_launch_studio::SessionLaunchStudioProcessor;
use unbound_daw_dsp::session_launch_engine_dsp::{RtLaunchCommand, RtSessionEngineTelemetry};

pub struct SessionLaunchRtProcessor {
    processor: SessionLaunchStudioProcessor,
    telemetry_tx: Input<RtSessionEngineTelemetry>,
    published_frames: u64,
}

impl SessionLaunchRtProcessor {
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
        self.telemetry_tx.write(self.processor.telemetry());
        self.published_frames = self.published_frames.saturating_add(1);
    }

    pub fn push_launch_command(&mut self, command: RtLaunchCommand) -> bool {
        self.processor.push_launch_command(command)
    }

    pub fn reset(&mut self) {
        self.processor.reset();
        self.telemetry_tx.write(self.processor.telemetry());
    }

    pub fn set_tempo_bpm(&mut self, bpm: f64) {
        self.processor.set_tempo_bpm(bpm);
    }

    #[must_use]
    pub const fn published_frames(&self) -> u64 {
        self.published_frames
    }

    #[must_use]
    pub const fn processor(&self) -> &SessionLaunchStudioProcessor {
        &self.processor
    }

    pub fn processor_mut(&mut self) -> &mut SessionLaunchStudioProcessor {
        &mut self.processor
    }
}

pub struct SessionLaunchUiTelemetryConsumer {
    telemetry_rx: Output<RtSessionEngineTelemetry>,
}

impl SessionLaunchUiTelemetryConsumer {
    pub fn pull_latest(&mut self) -> RtSessionEngineTelemetry {
        *self.telemetry_rx.read()
    }
}

#[must_use]
pub fn create_session_launch_rt_channel(
    processor: SessionLaunchStudioProcessor,
) -> (SessionLaunchRtProcessor, SessionLaunchUiTelemetryConsumer) {
    let initial = processor.telemetry();
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        SessionLaunchRtProcessor {
            processor,
            telemetry_tx,
            published_frames: 0,
        },
        SessionLaunchUiTelemetryConsumer { telemetry_rx },
    )
}
