use crate::interp_audio_dsp::config::MonitorRouteTarget;

#[inline]
pub fn ramp_step_per_sample(duration_ms: f32, sample_rate_hz: f32) -> f32 {
    let frames = (duration_ms * 0.001 * sample_rate_hz).max(1.0);
    1.0 / frames
}

#[inline]
pub fn advance_crossfade(pos: f32, target: MonitorRouteTarget, step: f32) -> f32 {
    let goal = match target {
        MonitorRouteTarget::Floor => 0.0,
        MonitorRouteTarget::Relay => 1.0,
    };
    if pos < goal {
        (pos + step).min(goal)
    } else if pos > goal {
        (pos - step).max(goal)
    } else {
        goal
    }
}

#[inline]
pub fn equal_power_mix(floor_sample: f32, relay_sample: f32, pos: f32) -> f32 {
    let clamped = pos.clamp(0.0, 1.0);
    let angle = clamped * std::f32::consts::FRAC_PI_2;
    let floor_gain = angle.cos();
    let relay_gain = angle.sin();
    floor_sample * floor_gain + relay_sample * relay_gain
}

#[inline]
pub fn advance_cough_gain(current_gain: f32, muted: bool, step: f32) -> f32 {
    let goal = if muted { 0.0 } else { 1.0 };
    if current_gain < goal {
        (current_gain + step).min(goal)
    } else if current_gain > goal {
        (current_gain - step).max(goal)
    } else {
        goal
    }
}
