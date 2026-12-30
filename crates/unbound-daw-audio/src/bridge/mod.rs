mod controller;
mod processor;
mod snapshot_publish;

use rtrb::RingBuffer;
use triple_buffer::TripleBuffer;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::BLOCK_FRAMES;

use crate::rt_budget::{RealtimePerfSnapshot, StreamBufferConfig, create_telemetry_channel};
use crate::snapshot::EngineSnapshot;
use crate::telemetry_fft::{TelemetryFftConfig, create_telemetry_fft_channel};

pub use controller::AudioEngineController;
pub use processor::AudioRenderProcessor;

pub const PLAN_CROSSFADE_FRAMES: usize = 64;
pub(super) const EVENT_SCRATCH_CAP: usize = 256;
const MIN_AUTOMATION_PATCH_QUEUE_CAPACITY: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BridgeConfig {
    pub plan_queue_capacity: usize,
    pub retired_queue_capacity: usize,
    pub command_queue_capacity: usize,
}

impl BridgeConfig {
    pub const fn new(
        plan_queue_capacity: usize,
        retired_queue_capacity: usize,
        command_queue_capacity: usize,
    ) -> Self {
        Self {
            plan_queue_capacity,
            retired_queue_capacity,
            command_queue_capacity,
        }
    }

    pub const fn standard() -> Self {
        Self {
            plan_queue_capacity: 8,
            retired_queue_capacity: 8,
            command_queue_capacity: 256,
        }
    }
}

pub fn create_audio_bridge(
    sample_rate: SampleRate,
    config: BridgeConfig,
) -> (AudioEngineController, AudioRenderProcessor) {
    let (plan_tx, plan_rx) = RingBuffer::new(config.plan_queue_capacity.max(1));
    let (retired_tx, retired_rx) = RingBuffer::new(config.retired_queue_capacity.max(1));
    let patch_cap = config
        .plan_queue_capacity
        .max(MIN_AUTOMATION_PATCH_QUEUE_CAPACITY);
    let retired_patch_cap = config
        .retired_queue_capacity
        .max(MIN_AUTOMATION_PATCH_QUEUE_CAPACITY);
    let (lane_patch_tx, lane_patch_rx) = RingBuffer::new(patch_cap);
    let (retired_lane_tx, retired_lane_rx) = RingBuffer::new(retired_patch_cap);
    let (cmd_tx, cmd_rx) = RingBuffer::new(config.command_queue_capacity.max(1));
    let initial_snapshot = EngineSnapshot::initial();
    let (snapshot_tx, snapshot_rx) = TripleBuffer::new(&initial_snapshot).split();
    let rt_config =
        StreamBufferConfig::new(sample_rate.get(), BLOCK_FRAMES as u32).unwrap_or_else(|_| {
            StreamBufferConfig::new(48_000, BLOCK_FRAMES as u32)
                .expect("default 48kHz stream buffer config is valid")
        });
    let initial_perf = RealtimePerfSnapshot::initial(rt_config);
    let (perf_tx, perf_rx) =
        create_telemetry_channel(initial_perf, 1).expect("decimation 1 is valid");
    let (telemetry_fft_tx, telemetry_fft_rx) =
        create_telemetry_fft_channel(TelemetryFftConfig::new(sample_rate))
            .expect("default telemetry fft config is valid");

    let controller = AudioEngineController::new(
        plan_tx,
        retired_rx,
        lane_patch_tx,
        retired_lane_rx,
        cmd_tx,
        snapshot_rx,
        perf_rx,
        telemetry_fft_rx,
    );

    let processor = AudioRenderProcessor::new(
        sample_rate,
        rt_config,
        plan_rx,
        retired_tx,
        lane_patch_rx,
        retired_lane_tx,
        cmd_rx,
        snapshot_tx,
        perf_tx,
        telemetry_fft_tx,
        initial_snapshot,
    );

    (controller, processor)
}
