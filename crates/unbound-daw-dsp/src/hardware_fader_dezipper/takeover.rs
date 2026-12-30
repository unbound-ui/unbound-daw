use super::types::{HardwareTakeoverMode, LaneDezipperConfig, sanitize_clamped};

const MIN_SCALE_DENOMINATOR: f32 = 1.0e-6_f32;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TakeoverState {
    pub has_last_hw: bool,
    pub last_hw_value: f32,
    pub last_host_value: f32,
}

impl Default for TakeoverState {
    fn default() -> Self {
        Self {
            has_last_hw: false,
            last_hw_value: 0.0_f32,
            last_host_value: 0.0_f32,
        }
    }
}

impl TakeoverState {
    pub fn reset(&mut self, value: f32) {
        self.has_last_hw = false;
        self.last_hw_value = value;
        self.last_host_value = value;
    }
}

#[inline]
fn crossed_value(prev: f32, next: f32, pivot: f32) -> bool {
    (prev <= pivot && next >= pivot) || (prev >= pivot && next <= pivot)
}

pub fn apply_host_automation(
    config: LaneDezipperConfig,
    takeover: &mut TakeoverState,
    latched: &mut bool,
    target: &mut f32,
    raw_host_value: f32,
) {
    let host_value = sanitize_clamped(raw_host_value, *target, config.min_value, config.max_value);
    takeover.last_host_value = host_value;
    *target = host_value;

    match config.takeover_mode {
        HardwareTakeoverMode::ImmediateJump => {
            *latched = true;
        }
        HardwareTakeoverMode::PickupLatch | HardwareTakeoverMode::ValueScaling => {
            if takeover.has_last_hw {
                let diff = (takeover.last_hw_value - host_value).abs();
                *latched = diff <= config.pickup_window;
            } else {
                *latched = false;
            }
        }
    }
}

pub fn apply_hardware_target(
    config: LaneDezipperConfig,
    takeover: &mut TakeoverState,
    latched: &mut bool,
    target: &mut f32,
    raw_hardware_value: f32,
    touched: bool,
) {
    let hw_value = sanitize_clamped(
        raw_hardware_value,
        if takeover.has_last_hw {
            takeover.last_hw_value
        } else {
            *target
        },
        config.min_value,
        config.max_value,
    );

    let prev_hw = if takeover.has_last_hw {
        takeover.last_hw_value
    } else {
        hw_value
    };
    let had_prev = takeover.has_last_hw;
    takeover.last_hw_value = hw_value;
    takeover.has_last_hw = true;

    match config.takeover_mode {
        HardwareTakeoverMode::ImmediateJump => {
            *latched = true;
            *target = hw_value;
        }
        HardwareTakeoverMode::PickupLatch => {
            if *latched {
                *target = hw_value;
                return;
            }
            let pivot = takeover.last_host_value;
            let within_window = (hw_value - pivot).abs() <= config.pickup_window;
            let crossed = had_prev && crossed_value(prev_hw, hw_value, pivot);
            if within_window || crossed {
                *latched = true;
                *target = hw_value;
            } else if touched {
                *target = pivot;
            }
        }
        HardwareTakeoverMode::ValueScaling => {
            if *latched {
                *target = hw_value;
                return;
            }
            let current_target = *target;
            let within_window = (hw_value - current_target).abs() <= config.pickup_window;
            let crossed = had_prev && crossed_value(prev_hw, hw_value, current_target);
            if within_window || crossed {
                *latched = true;
                *target = hw_value;
                return;
            }
            if !had_prev {
                return;
            }
            let hw_delta = hw_value - prev_hw;
            if hw_delta > 0.0_f32 {
                let hw_room = (config.max_value - prev_hw).max(MIN_SCALE_DENOMINATOR);
                let target_room = (config.max_value - current_target).max(0.0_f32);
                let scaled = current_target + (hw_delta / hw_room) * target_room;
                *target =
                    sanitize_clamped(scaled, current_target, config.min_value, config.max_value);
            } else if hw_delta < 0.0_f32 {
                let hw_room = (prev_hw - config.min_value).max(MIN_SCALE_DENOMINATOR);
                let target_room = (current_target - config.min_value).max(0.0_f32);
                let scaled = current_target + (hw_delta / hw_room) * target_room;
                *target =
                    sanitize_clamped(scaled, current_target, config.min_value, config.max_value);
            }
        }
    }
}
