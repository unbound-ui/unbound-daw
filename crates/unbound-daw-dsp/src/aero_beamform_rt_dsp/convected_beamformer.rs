use super::config::{AERO_DENORMAL_FLOOR, AeroBeamformDspError, MAX_AERO_DELAY_SAMPLES};

#[inline]
pub fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample != 0.0 && (sample.is_subnormal() || sample.abs() < AERO_DENORMAL_FLOOR) {
        return (0.0, true);
    }
    if sample == 0.0 {
        return (0.0, false);
    }
    (sample, false)
}

#[inline]
pub fn sanitize_weight(weight: f32) -> f32 {
    if !weight.is_finite() || weight.abs() < AERO_DENORMAL_FLOOR {
        0.0
    } else {
        weight
    }
}

#[inline]
pub fn flush_output_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < AERO_DENORMAL_FLOOR {
        0.0
    } else {
        sample
    }
}

#[inline]
pub const fn ring_read_index(write_pos: usize, delay: usize) -> usize {
    (write_pos + MAX_AERO_DELAY_SAMPLES - delay) & (MAX_AERO_DELAY_SAMPLES - 1)
}

pub fn convected_propagation_delay_samples(
    source_xyz_m: [f32; 3],
    mic_xyz_m: [f32; 3],
    mach_x: f32,
    sound_speed_m_s: f32,
    sample_rate_hz: f32,
) -> Result<usize, AeroBeamformDspError> {
    if !sample_rate_hz.is_finite() || !(8_000.0..=384_000.0).contains(&sample_rate_hz) {
        return Err(AeroBeamformDspError::InvalidSampleRate);
    }
    if !mach_x.is_finite() || !(0.0..0.85).contains(&mach_x) {
        return Err(AeroBeamformDspError::InvalidMachNumber);
    }
    if !sound_speed_m_s.is_finite() || sound_speed_m_s <= 0.0 {
        return Err(AeroBeamformDspError::DelayOutOfRange);
    }
    let dx = f64::from(mic_xyz_m[0]) - f64::from(source_xyz_m[0]);
    let dy = f64::from(mic_xyz_m[1]) - f64::from(source_xyz_m[1]);
    let dz = f64::from(mic_xyz_m[2]) - f64::from(source_xyz_m[2]);
    if !dx.is_finite() || !dy.is_finite() || !dz.is_finite() {
        return Err(AeroBeamformDspError::DelayOutOfRange);
    }
    let m = f64::from(mach_x);
    let beta2 = 1.0 - m * m;
    let r_star = (dx * dx + beta2 * (dy * dy + dz * dz)).sqrt();
    let tau_s = (-m * dx + r_star) / (f64::from(sound_speed_m_s) * beta2);
    if !tau_s.is_finite() || tau_s < 0.0 {
        return Err(AeroBeamformDspError::DelayOutOfRange);
    }
    let samples = (tau_s * f64::from(sample_rate_hz)).round();
    if samples < 0.0 || samples >= (MAX_AERO_DELAY_SAMPLES as f64) {
        return Err(AeroBeamformDspError::DelayOutOfRange);
    }
    Ok(samples as usize)
}
