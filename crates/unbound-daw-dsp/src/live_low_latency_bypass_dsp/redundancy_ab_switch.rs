use super::song_crossfader::{
    EqualPowerGains, equal_power_gains, ms_to_frames, sanitize_sample_rate_hz,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActiveBusSource {
    PrimaryBus,
    StandbyBus,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RedundancyAbSwitch {
    sample_rate_hz: f32,
    active_bus: ActiveBusSource,
    target_bus: ActiveBusSource,
    current_blend: f32,
    start_blend: f32,
    target_blend: f32,
    ramp_frame: u64,
    ramp_total_frames: u64,
    ramping: bool,
}

impl RedundancyAbSwitch {
    pub fn new(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz: sanitize_sample_rate_hz(sample_rate_hz),
            active_bus: ActiveBusSource::PrimaryBus,
            target_bus: ActiveBusSource::PrimaryBus,
            current_blend: 0.0,
            start_blend: 0.0,
            target_blend: 0.0,
            ramp_frame: 0,
            ramp_total_frames: 0,
            ramping: false,
        }
    }

    pub fn command_switch(&mut self, target: ActiveBusSource, ramp_ms: f32) {
        let desired_blend = match target {
            ActiveBusSource::PrimaryBus => 0.0,
            ActiveBusSource::StandbyBus => 1.0,
        };
        self.target_bus = target;
        let frames = ms_to_frames(self.sample_rate_hz, ramp_ms);
        if frames == 0 || (self.current_blend - desired_blend).abs() <= f32::EPSILON {
            self.current_blend = desired_blend;
            self.start_blend = desired_blend;
            self.target_blend = desired_blend;
            self.ramp_frame = 0;
            self.ramp_total_frames = 0;
            self.ramping = false;
            self.active_bus = target;
        } else {
            self.start_blend = self.current_blend;
            self.target_blend = desired_blend;
            self.ramp_frame = 0;
            self.ramp_total_frames = frames;
            self.ramping = true;
        }
    }

    #[inline]
    pub const fn active_bus(&self) -> ActiveBusSource {
        self.active_bus
    }

    #[inline]
    pub const fn is_ramping(&self) -> bool {
        self.ramping
    }

    #[inline]
    pub const fn current_blend(&self) -> f32 {
        self.current_blend
    }

    #[inline]
    pub fn current_gains(&self) -> EqualPowerGains {
        equal_power_gains(self.current_blend)
    }

    #[inline]
    pub fn next_frame_gains(&mut self) -> EqualPowerGains {
        if self.ramping && self.ramp_total_frames > 0 {
            self.ramp_frame = self.ramp_frame.saturating_add(1);
            if self.ramp_frame >= self.ramp_total_frames {
                self.ramp_frame = self.ramp_total_frames;
                self.current_blend = self.target_blend;
                self.ramping = false;
                self.active_bus = self.target_bus;
            } else {
                let t = ((self.ramp_frame as f64) / (self.ramp_total_frames as f64)) as f32;
                let blended = self.start_blend + (self.target_blend - self.start_blend) * t;
                self.current_blend = blended.clamp(0.0, 1.0);
            }
        }
        equal_power_gains(self.current_blend)
    }

    pub fn reset(&mut self) {
        self.active_bus = ActiveBusSource::PrimaryBus;
        self.target_bus = ActiveBusSource::PrimaryBus;
        self.current_blend = 0.0;
        self.start_blend = 0.0;
        self.target_blend = 0.0;
        self.ramp_frame = 0;
        self.ramp_total_frames = 0;
        self.ramping = false;
    }
}
