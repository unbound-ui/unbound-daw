use super::RecordingEngineError;

const DEFAULT_RAMP_MS: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputMonitorMode {
    #[default]
    Off,
    In,
    Auto,
    HardwareDirectBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MonitorTransportState {
    #[default]
    Stopped,
    Playing,
    Recording,
    PunchActive,
}

#[derive(Debug, Clone)]
pub struct InputMonitorRouter {
    sample_rate_hz: u32,
    ramp_step: f32,
    current_input_gain: f32,
    current_playback_gain: f32,
    low_latency_bypass_enabled: bool,
}

impl InputMonitorRouter {
    pub fn new(sample_rate_hz: u32) -> Result<Self, RecordingEngineError> {
        if !(8_000..=192_000).contains(&sample_rate_hz) {
            return Err(RecordingEngineError::InvalidSampleRate { sample_rate_hz });
        }
        let ramp_frames = ((DEFAULT_RAMP_MS / 1_000.0) * f64::from(sample_rate_hz))
            .round()
            .max(1.0);
        Ok(Self {
            sample_rate_hz,
            ramp_step: (1.0 / ramp_frames) as f32,
            current_input_gain: 0.0,
            current_playback_gain: 1.0,
            low_latency_bypass_enabled: false,
        })
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn set_low_latency_bypass(&mut self, enabled: bool) {
        self.low_latency_bypass_enabled = enabled;
    }

    #[must_use]
    pub const fn low_latency_bypass_enabled(&self) -> bool {
        self.low_latency_bypass_enabled
    }

    #[must_use]
    pub const fn target_gains(
        mode: InputMonitorMode,
        transport: MonitorTransportState,
    ) -> (f32, f32) {
        match mode {
            InputMonitorMode::Off => (0.0, 1.0),
            InputMonitorMode::In => (1.0, 0.0),
            InputMonitorMode::Auto => match transport {
                MonitorTransportState::Stopped
                | MonitorTransportState::Recording
                | MonitorTransportState::PunchActive => (1.0, 0.0),
                MonitorTransportState::Playing => (0.0, 1.0),
            },
            InputMonitorMode::HardwareDirectBypass => (0.0, 0.0),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn process_block(
        &mut self,
        mode: InputMonitorMode,
        transport: MonitorTransportState,
        input_l: &[f32],
        input_r: &[f32],
        playback_l: &[f32],
        playback_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let len = out_l
            .len()
            .min(out_r.len())
            .min(input_l.len())
            .min(input_r.len())
            .min(playback_l.len())
            .min(playback_r.len());

        if mode == InputMonitorMode::HardwareDirectBypass {
            self.current_input_gain = 0.0;
            self.current_playback_gain = 0.0;
            out_l[..len].fill(0.0);
            out_r[..len].fill(0.0);
            return;
        }

        let (target_in, target_pb) = Self::target_gains(mode, transport);

        for i in 0..len {
            self.current_input_gain = approach(self.current_input_gain, target_in, self.ramp_step);
            self.current_playback_gain =
                approach(self.current_playback_gain, target_pb, self.ramp_step);

            let in_l = if input_l[i].is_finite() {
                input_l[i]
            } else {
                0.0
            };
            let in_r = if input_r[i].is_finite() {
                input_r[i]
            } else {
                0.0
            };
            let pb_l = if playback_l[i].is_finite() {
                playback_l[i]
            } else {
                0.0
            };
            let pb_r = if playback_r[i].is_finite() {
                playback_r[i]
            } else {
                0.0
            };

            let l = in_l * self.current_input_gain + pb_l * self.current_playback_gain;
            let r = in_r * self.current_input_gain + pb_r * self.current_playback_gain;
            out_l[i] = if l.is_finite() { l } else { 0.0 };
            out_r[i] = if r.is_finite() { r } else { 0.0 };
        }
    }
}

#[inline]
fn approach(current: f32, target: f32, step: f32) -> f32 {
    if (target - current).abs() <= step {
        target
    } else if current < target {
        current + step
    } else {
        current - step
    }
}
