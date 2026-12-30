use super::RecordingEngineError;
use super::monitor_router::{InputMonitorMode, InputMonitorRouter, MonitorTransportState};
use super::slab_ring_pool::{CapturePoolProducer, PreRollHandleRing};

pub struct PunchCaptureDriver {
    producer: CapturePoolProducer,
    pre_roll: PreRollHandleRing,
    monitor: InputMonitorRouter,
}

impl PunchCaptureDriver {
    pub fn new(
        producer: CapturePoolProducer,
        pre_roll_frames: usize,
        sample_rate_hz: u32,
    ) -> Result<Self, RecordingEngineError> {
        let pre_roll = PreRollHandleRing::new(pre_roll_frames)?;
        let monitor = InputMonitorRouter::new(sample_rate_hz)?;
        Ok(Self {
            producer,
            pre_roll,
            monitor,
        })
    }

    #[must_use]
    pub const fn producer(&self) -> &CapturePoolProducer {
        &self.producer
    }

    #[must_use]
    pub const fn pre_roll(&self) -> &PreRollHandleRing {
        &self.pre_roll
    }

    #[must_use]
    pub const fn monitor(&self) -> &InputMonitorRouter {
        &self.monitor
    }

    #[allow(clippy::too_many_arguments)]
    pub fn process_rt_block(
        &mut self,
        mode: InputMonitorMode,
        transport: MonitorTransportState,
        capture_active: bool,
        input_l: &[f32],
        input_r: &[f32],
        playback_l: &[f32],
        playback_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        self.pre_roll.push_block(input_l, input_r);
        if capture_active {
            let _ = self.producer.push_block(input_l, input_r);
        }
        self.monitor.process_block(
            mode, transport, input_l, input_r, playback_l, playback_r, out_l, out_r,
        );
    }
}
