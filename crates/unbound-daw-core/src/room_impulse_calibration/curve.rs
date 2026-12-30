use super::model::{
    FrequencyBin, MAX_CORRECTION_BOOST_DB, MAX_CORRECTION_CUT_DB, MeasurementPoint,
    RoomIrCalibrationError, RoomIrCalibrationProfile, RoomTargetProfile, SmoothingOctave,
    TargetCurvePoint, validate_bins, validate_room_profile,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeviationStats {
    pub mean_abs_error_db: f64,
    pub max_peak_db: f64,
    pub max_dip_db: f64,
    pub rms_error_db: f64,
}

pub fn compute_weighted_average_response(
    measurements: &[MeasurementPoint],
) -> Result<Vec<FrequencyBin>, RoomIrCalibrationError> {
    if measurements.is_empty() {
        return Err(RoomIrCalibrationError::EmptyMeasurements);
    }

    let mut total_weight = 0.0;
    let first_len = measurements[0].bins.len();
    for measurement in measurements {
        if !measurement.weight.is_finite() || measurement.weight < 0.0 {
            return Err(RoomIrCalibrationError::InvalidWeight(measurement.weight));
        }
        if !measurement.impulse_delay_ms.is_finite() {
            return Err(RoomIrCalibrationError::NonFiniteValue);
        }
        for coord in measurement.position_m {
            if !coord.is_finite() {
                return Err(RoomIrCalibrationError::NonFiniteValue);
            }
        }
        validate_bins(&measurement.bins)?;
        if measurement.bins.len() != first_len {
            return Err(RoomIrCalibrationError::MismatchedFrequencyGrid);
        }
        for idx in 0..first_len {
            let expected = measurements[0].bins[idx].freq_hz;
            let actual = measurement.bins[idx].freq_hz;
            if (actual - expected).abs() > 1.0e-6 {
                return Err(RoomIrCalibrationError::MismatchedFrequencyGrid);
            }
        }
        total_weight += measurement.weight;
    }

    if total_weight <= 0.0 {
        return Err(RoomIrCalibrationError::InvalidWeight(total_weight));
    }

    let mut averaged = Vec::with_capacity(first_len);
    for idx in 0..first_len {
        let freq_hz = measurements[0].bins[idx].freq_hz;
        let mut mag_acc = 0.0;
        let mut cos_acc = 0.0;
        let mut sin_acc = 0.0;
        for measurement in measurements {
            let bin = &measurement.bins[idx];
            let norm_w = measurement.weight / total_weight;
            mag_acc += bin.magnitude_db * norm_w;
            cos_acc += bin.phase_rad.cos() * norm_w;
            sin_acc += bin.phase_rad.sin() * norm_w;
        }
        let phase_rad = sin_acc.atan2(cos_acc);
        averaged.push(FrequencyBin {
            freq_hz,
            magnitude_db: mag_acc,
            phase_rad,
        });
    }

    Ok(averaged)
}

pub fn apply_octave_smoothing(
    bins: &[FrequencyBin],
    smoothing: SmoothingOctave,
) -> Result<Vec<FrequencyBin>, RoomIrCalibrationError> {
    validate_bins(bins)?;
    let fraction = smoothing.octave_fraction();
    if fraction <= 0.0 || bins.len() <= 1 {
        return Ok(bins.to_vec());
    }

    let half_band = fraction * 0.5;
    let sigma = (fraction * 0.5).max(1.0e-6);
    let mut result = Vec::with_capacity(bins.len());

    for target in bins {
        let center_log2 = target.freq_hz.log2();
        let mut weight_sum = 0.0;
        let mut mag_sum = 0.0;
        let mut cos_sum = 0.0;
        let mut sin_sum = 0.0;

        for candidate in bins {
            let dist_oct = (candidate.freq_hz.log2() - center_log2).abs();
            if dist_oct <= half_band * 3.0 {
                let exponent = -0.5 * (dist_oct / sigma) * (dist_oct / sigma);
                let w = exponent.exp();
                weight_sum += w;
                mag_sum += candidate.magnitude_db * w;
                cos_sum += candidate.phase_rad.cos() * w;
                sin_sum += candidate.phase_rad.sin() * w;
            }
        }

        if weight_sum > 0.0 {
            result.push(FrequencyBin {
                freq_hz: target.freq_hz,
                magnitude_db: mag_sum / weight_sum,
                phase_rad: sin_sum.atan2(cos_sum),
            });
        } else {
            result.push(target.clone());
        }
    }

    Ok(result)
}

pub fn build_default_target_curve(target: RoomTargetProfile) -> Vec<TargetCurvePoint> {
    match target {
        RoomTargetProfile::FlatReference => vec![
            TargetCurvePoint {
                freq_hz: 20.0,
                target_db: 0.0,
            },
            TargetCurvePoint {
                freq_hz: 200.0,
                target_db: 0.0,
            },
            TargetCurvePoint {
                freq_hz: 2_000.0,
                target_db: 0.0,
            },
            TargetCurvePoint {
                freq_hz: 20_000.0,
                target_db: 0.0,
            },
        ],
        RoomTargetProfile::XCurve => vec![
            TargetCurvePoint {
                freq_hz: 20.0,
                target_db: 0.0,
            },
            TargetCurvePoint {
                freq_hz: 2_000.0,
                target_db: 0.0,
            },
            TargetCurvePoint {
                freq_hz: 4_000.0,
                target_db: -3.0,
            },
            TargetCurvePoint {
                freq_hz: 8_000.0,
                target_db: -6.0,
            },
            TargetCurvePoint {
                freq_hz: 20_000.0,
                target_db: -10.0,
            },
        ],
        RoomTargetProfile::WarmTilt => vec![
            TargetCurvePoint {
                freq_hz: 20.0,
                target_db: 3.0,
            },
            TargetCurvePoint {
                freq_hz: 120.0,
                target_db: 2.0,
            },
            TargetCurvePoint {
                freq_hz: 1_000.0,
                target_db: 0.0,
            },
            TargetCurvePoint {
                freq_hz: 8_000.0,
                target_db: -1.8,
            },
            TargetCurvePoint {
                freq_hz: 20_000.0,
                target_db: -3.0,
            },
        ],
        RoomTargetProfile::NearfieldStudio => vec![
            TargetCurvePoint {
                freq_hz: 20.0,
                target_db: -1.5,
            },
            TargetCurvePoint {
                freq_hz: 60.0,
                target_db: 1.0,
            },
            TargetCurvePoint {
                freq_hz: 250.0,
                target_db: 0.5,
            },
            TargetCurvePoint {
                freq_hz: 1_000.0,
                target_db: 0.0,
            },
            TargetCurvePoint {
                freq_hz: 10_000.0,
                target_db: -0.8,
            },
            TargetCurvePoint {
                freq_hz: 20_000.0,
                target_db: -1.5,
            },
        ],
        RoomTargetProfile::Custom => vec![
            TargetCurvePoint {
                freq_hz: 20.0,
                target_db: 0.0,
            },
            TargetCurvePoint {
                freq_hz: 1_000.0,
                target_db: 0.0,
            },
            TargetCurvePoint {
                freq_hz: 20_000.0,
                target_db: 0.0,
            },
        ],
    }
}

fn interpolate_target_db(points: &[TargetCurvePoint], freq_hz: f64) -> f64 {
    if points.is_empty() {
        return 0.0;
    }
    if freq_hz <= points[0].freq_hz {
        return points[0].target_db;
    }
    if let Some(last) = points.last()
        && freq_hz >= last.freq_hz
    {
        return last.target_db;
    }
    let query_log = freq_hz.log2();
    for pair in points.windows(2) {
        let low = &pair[0];
        let high = &pair[1];
        if freq_hz >= low.freq_hz && freq_hz <= high.freq_hz {
            let low_log = low.freq_hz.log2();
            let high_log = high.freq_hz.log2();
            let span = high_log - low_log;
            if span <= 0.0 {
                return low.target_db;
            }
            let t = (query_log - low_log) / span;
            return low.target_db + (high.target_db - low.target_db) * t;
        }
    }
    0.0
}

pub fn compute_clamped_correction_curve(
    profile: &RoomIrCalibrationProfile,
) -> Result<Vec<FrequencyBin>, RoomIrCalibrationError> {
    validate_room_profile(profile)?;
    let averaged = compute_weighted_average_response(&profile.measurements)?;
    let smoothed = apply_octave_smoothing(&averaged, profile.smoothing)?;
    let effective_target = if profile.target_points.is_empty() {
        build_default_target_curve(profile.target_profile)
    } else {
        profile.target_points.clone()
    };

    let min_db = profile.max_cut_db.max(MAX_CORRECTION_CUT_DB);
    let max_db = profile.max_boost_db.min(MAX_CORRECTION_BOOST_DB);

    let mut correction = Vec::with_capacity(smoothed.len());
    for bin in smoothed {
        let target_db = interpolate_target_db(&effective_target, bin.freq_hz);
        let raw_delta = target_db - bin.magnitude_db;
        let clamped_db = raw_delta.clamp(min_db, max_db);
        correction.push(FrequencyBin {
            freq_hz: bin.freq_hz,
            magnitude_db: clamped_db,
            phase_rad: -bin.phase_rad,
        });
    }

    Ok(correction)
}

pub fn compute_response_deviation_stats(
    profile: &RoomIrCalibrationProfile,
) -> Result<DeviationStats, RoomIrCalibrationError> {
    validate_room_profile(profile)?;
    let averaged = compute_weighted_average_response(&profile.measurements)?;
    let smoothed = apply_octave_smoothing(&averaged, profile.smoothing)?;
    let effective_target = if profile.target_points.is_empty() {
        build_default_target_curve(profile.target_profile)
    } else {
        profile.target_points.clone()
    };

    if smoothed.is_empty() {
        return Ok(DeviationStats {
            mean_abs_error_db: 0.0,
            max_peak_db: 0.0,
            max_dip_db: 0.0,
            rms_error_db: 0.0,
        });
    }

    let mut abs_sum = 0.0;
    let mut sq_sum = 0.0;
    let mut max_peak = f64::NEG_INFINITY;
    let mut max_dip = f64::INFINITY;

    for bin in &smoothed {
        let target_db = interpolate_target_db(&effective_target, bin.freq_hz);
        let diff = bin.magnitude_db - target_db;
        abs_sum += diff.abs();
        sq_sum += diff * diff;
        if diff > max_peak {
            max_peak = diff;
        }
        if diff < max_dip {
            max_dip = diff;
        }
    }

    let count = smoothed.len() as f64;
    Ok(DeviationStats {
        mean_abs_error_db: abs_sum / count,
        max_peak_db: max_peak,
        max_dip_db: max_dip,
        rms_error_db: (sq_sum / count).sqrt(),
    })
}
