use super::dispersion::compute_dispersed_wave_speed;
use super::types::{
    LeakLocalizationSolution, PipeNetworkModelError, PipeSegmentSpec, PipeSensorNode,
};

pub fn solve_dual_sensor_leak_position(
    upstream_sensor: &PipeSensorNode,
    downstream_sensor: &PipeSensorNode,
    span_segments: &[PipeSegmentSpec],
    measured_tdoa_s: f64,
    timing_jitter_s: f64,
) -> Result<LeakLocalizationSolution, PipeNetworkModelError> {
    if span_segments.is_empty() {
        return Err(PipeNetworkModelError::InvalidLocalizationSpan);
    }
    if !measured_tdoa_s.is_finite() || !timing_jitter_s.is_finite() || timing_jitter_s < 0.0 {
        return Err(PipeNetworkModelError::InvalidTdoaObservation);
    }
    let mut total_len = 0.0_f64;
    let mut total_time = 0.0_f64;
    for seg in span_segments {
        let disp = compute_dispersed_wave_speed(seg)?;
        total_len += seg.length_m;
        total_time += disp.segment_travel_time_s;
    }
    if total_len <= 0.0 || total_time <= 0.0 {
        return Err(PipeNetworkModelError::InvalidLocalizationSpan);
    }
    let effective_span_speed = total_len / total_time;
    let offset_corr_s =
        (downstream_sensor.clock_offset_us - upstream_sensor.clock_offset_us) * 1.0e-6;
    let corrected_tdoa_s = measured_tdoa_s - offset_corr_s;
    let dist_from_upstream = 0.5 * (total_len - effective_span_speed * corrected_tdoa_s);
    let within_span = (0.0..=total_len).contains(&dist_from_upstream);
    let clamped_dist = dist_from_upstream.clamp(0.0, total_len);
    let uncertainty_half_width_m = 0.5 * effective_span_speed * timing_jitter_s;
    Ok(LeakLocalizationSolution {
        upstream_sensor_id: upstream_sensor.sensor_id,
        downstream_sensor_id: downstream_sensor.sensor_id,
        span_length_m: total_len,
        measured_tdoa_s: corrected_tdoa_s,
        effective_span_speed_m_s: effective_span_speed,
        leak_distance_from_upstream_m: clamped_dist,
        leak_chainage_m: upstream_sensor.chainage_m + clamped_dist,
        uncertainty_half_width_m,
        within_span,
    })
}
