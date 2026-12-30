use super::error::LoopSeamDspError;
use super::sanitize_f32;

const STEREO_SLOPE_MISMATCH_PENALTY: f32 = 0.25;
const STEREO_DISTANCE_WEIGHT: f32 = 1.0e-4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZeroCrossSlope {
    Rising,
    Falling,
    Either,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZeroCrossCandidate {
    pub frame: usize,
    pub fractional_offset: f32,
    pub slope_sign: i8,
    pub cost: f32,
}

#[inline]
pub(crate) fn matches_zero_crossing(prev: f32, curr: f32, slope: ZeroCrossSlope) -> Option<i8> {
    let rising = (prev <= 0.0 && curr > 0.0) || (prev < 0.0 && curr >= 0.0);
    let falling = (prev >= 0.0 && curr < 0.0) || (prev > 0.0 && curr <= 0.0);
    match slope {
        ZeroCrossSlope::Rising => rising.then_some(1),
        ZeroCrossSlope::Falling => falling.then_some(-1),
        ZeroCrossSlope::Either => {
            if rising {
                Some(1)
            } else if falling {
                Some(-1)
            } else {
                None
            }
        }
    }
}

#[inline]
fn fractional_zero_offset(prev: f32, curr: f32) -> f32 {
    let delta = curr - prev;
    if delta.abs() > 1.0e-12 {
        (-prev / delta).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[inline]
fn slope_sign_of(prev: f32, curr: f32) -> i8 {
    let diff = curr - prev;
    if diff > 0.0 {
        1
    } else if diff < 0.0 {
        -1
    } else {
        0
    }
}

pub fn find_nearest_zero_crossing(
    samples: &[f32],
    target_frame: usize,
    radius_frames: usize,
    slope: ZeroCrossSlope,
) -> Result<usize, LoopSeamDspError> {
    find_nearest_zero_crossing_detail(samples, target_frame, radius_frames, slope)
        .map(|candidate| candidate.frame)
}

pub fn find_nearest_zero_crossing_detail(
    samples: &[f32],
    target_frame: usize,
    radius_frames: usize,
    slope: ZeroCrossSlope,
) -> Result<ZeroCrossCandidate, LoopSeamDspError> {
    if samples.is_empty() {
        return Err(LoopSeamDspError::EmptyBuffer);
    }
    if samples.len() < 2 {
        return Err(LoopSeamDspError::BufferTooShort {
            len: samples.len(),
            min_required: 2,
        });
    }
    if target_frame >= samples.len() {
        return Err(LoopSeamDspError::InvalidSearchTarget {
            target_frame,
            buffer_len: samples.len(),
        });
    }

    let lo = target_frame.saturating_sub(radius_frames).max(1);
    let hi = target_frame
        .saturating_add(radius_frames)
        .min(samples.len() - 1);

    let mut best_zc: Option<(usize, f32, ZeroCrossCandidate)> = None;
    let mut best_fallback: Option<(f32, usize, ZeroCrossCandidate)> = None;

    for n in lo..=hi {
        let prev = sanitize_f32(samples[n - 1]);
        let curr = sanitize_f32(samples[n]);
        let dist = n.abs_diff(target_frame);
        let abs_curr = curr.abs();

        if let Some(sign) = matches_zero_crossing(prev, curr, slope) {
            let candidate = ZeroCrossCandidate {
                frame: n,
                fractional_offset: fractional_zero_offset(prev, curr),
                slope_sign: sign,
                cost: abs_curr,
            };
            let better = match best_zc {
                None => true,
                Some((best_dist, best_abs, _)) => {
                    dist < best_dist || (dist == best_dist && abs_curr < best_abs)
                }
            };
            if better {
                best_zc = Some((dist, abs_curr, candidate));
            }
        }

        let fb_candidate = ZeroCrossCandidate {
            frame: n,
            fractional_offset: 0.0,
            slope_sign: slope_sign_of(prev, curr),
            cost: abs_curr,
        };
        let fb_better = match best_fallback {
            None => true,
            Some((best_abs, best_dist, _)) => {
                abs_curr < best_abs || ((abs_curr - best_abs).abs() <= 1.0e-12 && dist < best_dist)
            }
        };
        if fb_better {
            best_fallback = Some((abs_curr, dist, fb_candidate));
        }
    }

    if let Some((_, _, candidate)) = best_zc {
        return Ok(candidate);
    }
    if let Some((_, _, candidate)) = best_fallback {
        return Ok(candidate);
    }

    Ok(ZeroCrossCandidate {
        frame: target_frame.clamp(1, samples.len() - 1),
        fractional_offset: 0.0,
        slope_sign: 0,
        cost: sanitize_f32(samples[target_frame]).abs(),
    })
}

pub fn find_nearest_zero_crossing_stereo(
    left: &[f32],
    right: &[f32],
    target_frame: usize,
    radius_frames: usize,
    slope: ZeroCrossSlope,
) -> Result<ZeroCrossCandidate, LoopSeamDspError> {
    if left.len() != right.len() {
        return Err(LoopSeamDspError::StereoLengthMismatch {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    if left.is_empty() {
        return Err(LoopSeamDspError::EmptyBuffer);
    }
    if left.len() < 2 {
        return Err(LoopSeamDspError::BufferTooShort {
            len: left.len(),
            min_required: 2,
        });
    }
    if target_frame >= left.len() {
        return Err(LoopSeamDspError::InvalidSearchTarget {
            target_frame,
            buffer_len: left.len(),
        });
    }

    let lo = target_frame.saturating_sub(radius_frames).max(1);
    let hi = target_frame
        .saturating_add(radius_frames)
        .min(left.len() - 1);

    let mut best_zc: Option<(f32, usize, ZeroCrossCandidate)> = None;
    let mut best_fallback: Option<(f32, usize, ZeroCrossCandidate)> = None;

    for n in lo..=hi {
        let prev_l = sanitize_f32(left[n - 1]);
        let curr_l = sanitize_f32(left[n]);
        let prev_r = sanitize_f32(right[n - 1]);
        let curr_r = sanitize_f32(right[n]);

        let dist = n.abs_diff(target_frame);
        let sign_l = slope_sign_of(prev_l, curr_l);
        let sign_r = slope_sign_of(prev_r, curr_r);
        let slope_penalty = if sign_l != 0 && sign_r != 0 && sign_l != sign_r {
            STEREO_SLOPE_MISMATCH_PENALTY
        } else {
            0.0
        };
        let cost =
            curr_l.abs() + curr_r.abs() + slope_penalty + (dist as f32) * STEREO_DISTANCE_WEIGHT;

        let match_l = matches_zero_crossing(prev_l, curr_l, slope);
        let match_r = matches_zero_crossing(prev_r, curr_r, slope);

        if match_l.is_some() || match_r.is_some() {
            let bonus = if match_l.is_some() && match_r.is_some() {
                0.0
            } else {
                0.15
            };
            let total_cost = cost + bonus;
            let frac = match (match_l, match_r) {
                (Some(_), Some(_)) => {
                    0.5 * (fractional_zero_offset(prev_l, curr_l)
                        + fractional_zero_offset(prev_r, curr_r))
                }
                (Some(_), None) => fractional_zero_offset(prev_l, curr_l),
                (None, Some(_)) => fractional_zero_offset(prev_r, curr_r),
                (None, None) => 0.0,
            };
            let dominant_sign = match_l.or(match_r).unwrap_or(0);
            let candidate = ZeroCrossCandidate {
                frame: n,
                fractional_offset: frac,
                slope_sign: dominant_sign,
                cost: total_cost,
            };
            let better = match best_zc {
                None => true,
                Some((best_cost, best_dist, _)) => {
                    total_cost < best_cost
                        || ((total_cost - best_cost).abs() <= 1.0e-9 && dist < best_dist)
                }
            };
            if better {
                best_zc = Some((total_cost, dist, candidate));
            }
        }

        let fb_candidate = ZeroCrossCandidate {
            frame: n,
            fractional_offset: 0.0,
            slope_sign: if sign_l != 0 { sign_l } else { sign_r },
            cost,
        };
        let fb_better = match best_fallback {
            None => true,
            Some((best_cost, best_dist, _)) => {
                cost < best_cost || ((cost - best_cost).abs() <= 1.0e-9 && dist < best_dist)
            }
        };
        if fb_better {
            best_fallback = Some((cost, dist, fb_candidate));
        }
    }

    if let Some((_, _, candidate)) = best_zc {
        return Ok(candidate);
    }
    if let Some((_, _, candidate)) = best_fallback {
        return Ok(candidate);
    }

    Ok(ZeroCrossCandidate {
        frame: target_frame.clamp(1, left.len() - 1),
        fractional_offset: 0.0,
        slope_sign: 0,
        cost: sanitize_f32(left[target_frame]).abs() + sanitize_f32(right[target_frame]).abs(),
    })
}
