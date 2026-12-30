use super::interpolator::LaneInterpolatorState;
use super::takeover::{TakeoverState, apply_hardware_target, apply_host_automation};
use super::types::{
    DezipperError, LaneDezipperConfig, LaneTelemetry, MAX_DEZIPPER_LANES, SETTLE_EPSILON,
    flush_denormal, sanitize_clamped, validate_config, validate_sample_rate,
};

pub struct HardwareFaderDezipperBank {
    sample_rate_hz: f32,
    lane_count: usize,
    configs: Vec<LaneDezipperConfig>,
    current: Vec<f32>,
    target: Vec<f32>,
    velocity: Vec<f32>,
    latched: Vec<bool>,
    max_step_delta: Vec<f32>,
    interpolators: Vec<LaneInterpolatorState>,
    takeovers: Vec<TakeoverState>,
}

impl HardwareFaderDezipperBank {
    pub fn new(
        sample_rate_hz: f32,
        lane_count: usize,
        default_config: LaneDezipperConfig,
    ) -> Result<Self, DezipperError> {
        let validated_sr = validate_sample_rate(sample_rate_hz)?;
        if lane_count == 0 || lane_count > MAX_DEZIPPER_LANES {
            return Err(DezipperError::LaneCountOutOfRange {
                requested: lane_count,
                max: MAX_DEZIPPER_LANES,
            });
        }
        let validated_cfg = validate_config(default_config)?;
        let initial_value = sanitize_clamped(
            0.0_f32,
            validated_cfg.min_value,
            validated_cfg.min_value,
            validated_cfg.max_value,
        );

        let mut base_interp = LaneInterpolatorState::default();
        base_interp.recompute_coefficients(validated_cfg, validated_sr);
        base_interp.sync_reset(initial_value);

        let mut base_takeover = TakeoverState::default();
        base_takeover.reset(initial_value);

        Ok(Self {
            sample_rate_hz: validated_sr,
            lane_count,
            configs: vec![validated_cfg; lane_count],
            current: vec![initial_value; lane_count],
            target: vec![initial_value; lane_count],
            velocity: vec![0.0_f32; lane_count],
            latched: vec![true; lane_count],
            max_step_delta: vec![0.0_f32; lane_count],
            interpolators: vec![base_interp; lane_count],
            takeovers: vec![base_takeover; lane_count],
        })
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), DezipperError> {
        let validated_sr = validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = validated_sr;
        for lane in 0..self.lane_count {
            self.interpolators[lane].recompute_coefficients(self.configs[lane], validated_sr);
        }
        Ok(())
    }

    pub fn configure_lane(
        &mut self,
        lane: usize,
        config: LaneDezipperConfig,
    ) -> Result<(), DezipperError> {
        self.ensure_lane_bounds(lane)?;
        let validated_cfg = validate_config(config)?;
        self.configs[lane] = validated_cfg;
        self.current[lane] = sanitize_clamped(
            self.current[lane],
            validated_cfg.min_value,
            validated_cfg.min_value,
            validated_cfg.max_value,
        );
        self.target[lane] = sanitize_clamped(
            self.target[lane],
            self.current[lane],
            validated_cfg.min_value,
            validated_cfg.max_value,
        );
        self.interpolators[lane].recompute_coefficients(validated_cfg, self.sample_rate_hz);
        Ok(())
    }

    pub fn reset_lane(&mut self, lane: usize, value: f32) -> Result<(), DezipperError> {
        self.ensure_lane_bounds(lane)?;
        let cfg = self.configs[lane];
        let clean = sanitize_clamped(value, self.current[lane], cfg.min_value, cfg.max_value);
        self.current[lane] = clean;
        self.target[lane] = clean;
        self.velocity[lane] = 0.0_f32;
        self.latched[lane] = true;
        self.max_step_delta[lane] = 0.0_f32;
        self.interpolators[lane].sync_reset(clean);
        self.takeovers[lane].reset(clean);
        Ok(())
    }

    pub fn push_hardware_target(
        &mut self,
        lane: usize,
        hardware_value: f32,
        touched: bool,
    ) -> Result<(), DezipperError> {
        self.ensure_lane_bounds(lane)?;
        let cfg = self.configs[lane];
        apply_hardware_target(
            cfg,
            &mut self.takeovers[lane],
            &mut self.latched[lane],
            &mut self.target[lane],
            hardware_value,
            touched,
        );
        self.interpolators[lane].notify_target(self.current[lane], self.target[lane]);
        Ok(())
    }

    pub fn push_host_automation_value(
        &mut self,
        lane: usize,
        host_value: f32,
    ) -> Result<(), DezipperError> {
        self.ensure_lane_bounds(lane)?;
        let cfg = self.configs[lane];
        apply_host_automation(
            cfg,
            &mut self.takeovers[lane],
            &mut self.latched[lane],
            &mut self.target[lane],
            host_value,
        );
        self.interpolators[lane].notify_target(self.current[lane], self.target[lane]);
        Ok(())
    }

    pub fn process_lane_block(
        &mut self,
        lane: usize,
        out_block: &mut [f32],
    ) -> Result<(), DezipperError> {
        self.ensure_lane_bounds(lane)?;
        let cfg = self.configs[lane];
        let mut current = self.current[lane];
        let target = self.target[lane];
        let mut velocity = self.velocity[lane];
        let mut max_delta = self.max_step_delta[lane];
        let interp = &mut self.interpolators[lane];

        for sample in out_block.iter_mut() {
            let next = interp.step_sample(
                cfg.curve_mode,
                current,
                target,
                &mut velocity,
                cfg.min_value,
                cfg.max_value,
            );
            let step_delta = flush_denormal((next - current).abs());
            if step_delta > max_delta {
                max_delta = step_delta;
            }
            current = next;
            *sample = next;
        }

        self.current[lane] = current;
        self.velocity[lane] = velocity;
        self.max_step_delta[lane] = max_delta;
        Ok(())
    }

    pub fn process_all_lanes_interleaved(
        &mut self,
        frames: usize,
        out_flat: &mut [f32],
    ) -> Result<(), DezipperError> {
        let required = frames.saturating_mul(self.lane_count);
        if out_flat.len() < required {
            return Err(DezipperError::LaneIndexOutOfBounds {
                lane: required,
                count: out_flat.len(),
            });
        }

        for frame in 0..frames {
            let base = frame * self.lane_count;
            for lane in 0..self.lane_count {
                let cfg = self.configs[lane];
                let current = self.current[lane];
                let target = self.target[lane];
                let mut velocity = self.velocity[lane];
                let next = self.interpolators[lane].step_sample(
                    cfg.curve_mode,
                    current,
                    target,
                    &mut velocity,
                    cfg.min_value,
                    cfg.max_value,
                );
                let step_delta = flush_denormal((next - current).abs());
                if step_delta > self.max_step_delta[lane] {
                    self.max_step_delta[lane] = step_delta;
                }
                self.current[lane] = next;
                self.velocity[lane] = velocity;
                out_flat[base + lane] = next;
            }
        }

        Ok(())
    }

    pub fn lane_telemetry(&self, lane: usize) -> Result<LaneTelemetry, DezipperError> {
        self.ensure_lane_bounds(lane)?;
        let current_value = self.current[lane];
        let target_value = self.target[lane];
        let is_settled = (target_value - current_value).abs() <= SETTLE_EPSILON;
        Ok(LaneTelemetry {
            current_value,
            target_value,
            is_settled,
            is_latched: self.latched[lane],
            max_step_delta_seen: self.max_step_delta[lane],
        })
    }

    #[inline]
    fn ensure_lane_bounds(&self, lane: usize) -> Result<(), DezipperError> {
        if lane >= self.lane_count {
            return Err(DezipperError::LaneIndexOutOfBounds {
                lane,
                count: self.lane_count,
            });
        }
        Ok(())
    }
}
