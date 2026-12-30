use triple_buffer::{Input, Output, TripleBuffer};
use unbound_daw_dsp::disk_stream_engine_dsp::{
    DiskStreamPlaybackEngine, DiskStreamRtTelemetrySnapshot,
};

pub struct DiskStreamRtProcessor {
    engine: Box<DiskStreamPlaybackEngine>,
    telemetry_tx: Input<DiskStreamRtTelemetrySnapshot>,
    published_blocks: u64,
}

impl DiskStreamRtProcessor {
    pub fn process_rt_block(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> DiskStreamRtTelemetrySnapshot {
        let snapshot = self.engine.render_rt_block(out_l, out_r);
        self.telemetry_tx.write(snapshot);
        self.published_blocks = self.published_blocks.saturating_add(1);
        snapshot
    }

    #[must_use]
    pub const fn published_blocks(&self) -> u64 {
        self.published_blocks
    }

    #[must_use]
    pub fn engine(&self) -> &DiskStreamPlaybackEngine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut DiskStreamPlaybackEngine {
        &mut self.engine
    }
}

pub struct DiskStreamUiTelemetryConsumer {
    telemetry_rx: Output<DiskStreamRtTelemetrySnapshot>,
}

impl DiskStreamUiTelemetryConsumer {
    pub fn pull_latest(&mut self) -> DiskStreamRtTelemetrySnapshot {
        *self.telemetry_rx.read()
    }
}

#[must_use]
pub fn create_disk_stream_rt_channel(
    engine: Box<DiskStreamPlaybackEngine>,
) -> (DiskStreamRtProcessor, DiskStreamUiTelemetryConsumer) {
    let initial = engine.last_telemetry();
    let (telemetry_tx, telemetry_rx) = TripleBuffer::new(&initial).split();
    (
        DiskStreamRtProcessor {
            engine,
            telemetry_tx,
            published_blocks: 0,
        },
        DiskStreamUiTelemetryConsumer { telemetry_rx },
    )
}
