use std::collections::BTreeMap;

use super::{
    BiquadBandSpec, BiquadCascade, BiquadCoeffs, BiquadFilterKind, BoostProtectionPolicy,
    ChannelMeasurement, FreqResponsePoint, MonitorChannel, RoomEqCalibrationSpec, RoomEqSpecError,
    SmoothingMode, TargetCurvePreset, build_log_frequency_grid, calibrate_room_eq,
    compute_group_headroom, design_correction_bands, evaluate_target_deviation,
    smooth_frequency_response,
};

fn build_synthetic_room_response(
    freqs: &[f64],
    peak_hz: f64,
    peak_db: f64,
    dip_hz: f64,
    dip_db: f64,
    ripple_db: f64,
) -> Vec<FreqResponsePoint> {
    freqs
        .iter()
        .enumerate()
        .map(|(idx, &f)| {
            let log_f = f.log2();
            let d_peak = (log_f - peak_hz.log2()) / 0.35;
            let d_dip = (log_f - dip_hz.log2()) / 0.3;
            let ripple = if idx % 2 == 0 { ripple_db } else { -ripple_db };
            let mag = peak_db * (-d_peak * d_peak).exp() + dip_db * (-d_dip * d_dip).exp() + ripple;
            FreqResponsePoint {
                freq_hz: f,
                mag_db: mag,
            }
        })
        .collect()
}

#[test]
fn test_smoothing_reduces_narrowband_ripple() -> Result<(), RoomEqSpecError> {
    let freqs = build_log_frequency_grid(20.0, 20000.0, 61)?;
    let raw = build_synthetic_room_response(&freqs, 120.0, 0.0, 500.0, 0.0, 4.0);
    let smoothed =
        smooth_frequency_response(&raw, &SmoothingMode::OctaveFraction { denominator: 3 })?;
    assert_eq!(smoothed.len(), raw.len());
    let raw_rms = (raw.iter().map(|p| p.mag_db * p.mag_db).sum::<f64>() / raw.len() as f64).sqrt();
    let sm_rms =
        (smoothed.iter().map(|p| p.mag_db * p.mag_db).sum::<f64>() / smoothed.len() as f64).sqrt();
    assert!(sm_rms < raw_rms * 0.65);
    Ok(())
}

#[test]
fn test_smoothing_variable_bass_treble() -> Result<(), RoomEqSpecError> {
    let freqs = build_log_frequency_grid(20.0, 20000.0, 81)?;
    let raw = build_synthetic_room_response(&freqs, 80.0, 6.0, 4000.0, -4.0, 2.5);
    let mode = SmoothingMode::VariableBassTreble {
        low_denom: 12,
        high_denom: 3,
        split_hz: 500.0,
    };
    let smoothed = smooth_frequency_response(&raw, &mode)?;
    assert_eq!(smoothed.len(), raw.len());
    assert!(smoothed.iter().all(|p| p.mag_db.is_finite()));
    Ok(())
}

#[test]
fn test_target_curves_flat_xcurve_bk_custom() -> Result<(), RoomEqSpecError> {
    let flat = TargetCurvePreset::Flat { ref_level_db: 0.0 };
    assert!((flat.eval_db(100.0)? - 0.0).abs() < 1.0e-9);
    assert!((flat.eval_db(10000.0)? - 0.0).abs() < 1.0e-9);

    let xcurve = TargetCurvePreset::smpte_x_curve(0.0);
    assert!((xcurve.eval_db(1000.0)? - 0.0).abs() < 1.0e-9);
    assert!((xcurve.eval_db(2000.0)? - 0.0).abs() < 1.0e-9);
    assert!((xcurve.eval_db(4000.0)? - (-3.0)).abs() < 1.0e-6);
    assert!(xcurve.eval_db(16000.0)? < xcurve.eval_db(8000.0)?);

    let bk = TargetCurvePreset::bk_default(0.0);
    assert!(bk.eval_db(40.0)? > bk.eval_db(1000.0)?);
    assert!(bk.eval_db(1000.0)? > bk.eval_db(10000.0)?);

    let custom = TargetCurvePreset::Custom {
        points: vec![
            FreqResponsePoint {
                freq_hz: 20.0,
                mag_db: 3.0,
            },
            FreqResponsePoint {
                freq_hz: 200.0,
                mag_db: 0.0,
            },
            FreqResponsePoint {
                freq_hz: 20000.0,
                mag_db: -3.0,
            },
        ],
    };
    assert!((custom.eval_db(20.0)? - 3.0).abs() < 1.0e-9);
    assert!((custom.eval_db(200.0)? - 0.0).abs() < 1.0e-9);
    assert!((custom.eval_db(2000.0)? - (-1.5)).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn test_target_deviation_metrics() -> Result<(), RoomEqSpecError> {
    let measured = vec![
        FreqResponsePoint {
            freq_hz: 100.0,
            mag_db: 3.0,
        },
        FreqResponsePoint {
            freq_hz: 1000.0,
            mag_db: -5.0,
        },
        FreqResponsePoint {
            freq_hz: 10000.0,
            mag_db: 2.0,
        },
    ];
    let report = evaluate_target_deviation(
        MonitorChannel::Center,
        &measured,
        &TargetCurvePreset::Flat { ref_level_db: 0.0 },
    )?;
    assert_eq!(report.channel, MonitorChannel::Center);
    assert!((report.max_peak_error_db - 3.0).abs() < 1.0e-9);
    assert!((report.max_dip_error_db - (-5.0)).abs() < 1.0e-9);
    assert!((report.max_abs_error_hz - 1000.0).abs() < 1.0e-9);
    assert!((report.mean_signed_error_db - 0.0).abs() < 1.0e-9);
    let expected_rms = ((9.0_f64 + 25.0 + 4.0) / 3.0).sqrt();
    assert!((report.rms_error_db - expected_rms).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn test_boost_protection_clamping_and_lf_guard() -> Result<(), RoomEqSpecError> {
    let policy = BoostProtectionPolicy {
        max_boost_db: 6.0,
        max_cut_db: -10.0,
        min_eq_freq_hz: 25.0,
        max_eq_freq_hz: 18000.0,
        protect_lf_boost_below_hz: 60.0,
        lf_max_boost_db: 2.5,
    };
    let mid_boost = policy.clamp_gain(1000.0, 9.5)?;
    assert!((mid_boost.applied_db - 6.0).abs() < 1.0e-9);
    assert!(mid_boost.boost_clamped);
    assert!(!mid_boost.cut_clamped);

    let lf_boost = policy.clamp_gain(40.0, 5.0)?;
    assert!((lf_boost.applied_db - 2.5).abs() < 1.0e-9);
    assert!(lf_boost.boost_clamped);

    let deep_cut = policy.clamp_gain(250.0, -16.0)?;
    assert!((deep_cut.applied_db - (-10.0)).abs() < 1.0e-9);
    assert!(deep_cut.cut_clamped);

    let oob = policy.clamp_gain(18.0, 4.0)?;
    assert!((oob.applied_db - 0.0).abs() < 1.0e-9);
    assert!(oob.out_of_band);
    Ok(())
}

#[test]
fn test_biquad_stability_and_frequency_response() -> Result<(), RoomEqSpecError> {
    let sr = 48000.0;
    let peaking = BiquadCoeffs::from_band(
        &BiquadBandSpec {
            kind: BiquadFilterKind::Peaking,
            freq_hz: 1000.0,
            gain_db: 6.0,
            q: 2.0,
        },
        sr,
    )?;
    let report = peaking.validate_stable()?;
    assert!(report.is_stable);
    assert!(report.max_pole_radius < 1.0);
    assert!(report.stability_margin > 0.0);
    let mag_center = peaking.eval_mag_db(1000.0, sr)?;
    assert!((mag_center - 6.0).abs() < 0.05);
    let mag_dc = peaking.eval_mag_db(0.0, sr)?;
    assert!(mag_dc.abs() < 0.05);

    let ls = BiquadCoeffs::from_band(
        &BiquadBandSpec {
            kind: BiquadFilterKind::LowShelf,
            freq_hz: 120.0,
            gain_db: 3.0,
            q: 0.707,
        },
        sr,
    )?;
    assert!(ls.validate_stable()?.is_stable);
    assert!(ls.eval_mag_db(20.0, sr)? > 2.5);

    let hs = BiquadCoeffs::from_band(
        &BiquadBandSpec {
            kind: BiquadFilterKind::HighShelf,
            freq_hz: 6000.0,
            gain_db: -4.0,
            q: 0.707,
        },
        sr,
    )?;
    assert!(hs.validate_stable()?.is_stable);
    assert!(hs.eval_mag_db(20000.0, sr)? < -3.5);

    let unstable = BiquadCoeffs {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: -1.5,
        a2: 1.2,
    };
    let bad_report = unstable.stability_report();
    assert!(!bad_report.is_stable);
    assert!(unstable.validate_stable().is_err());
    Ok(())
}

#[test]
fn test_group_headroom_compensation() -> Result<(), RoomEqSpecError> {
    let freqs = build_log_frequency_grid(20.0, 20000.0, 128)?;
    let left_cascade = BiquadCascade::from_bands(
        48000.0,
        vec![BiquadBandSpec {
            kind: BiquadFilterKind::Peaking,
            freq_hz: 200.0,
            gain_db: 3.0,
            q: 1.5,
        }],
    )?;
    let right_cascade = BiquadCascade::from_bands(
        48000.0,
        vec![
            BiquadBandSpec {
                kind: BiquadFilterKind::Peaking,
                freq_hz: 500.0,
                gain_db: 5.5,
                q: 1.2,
            },
            BiquadBandSpec {
                kind: BiquadFilterKind::Peaking,
                freq_hz: 600.0,
                gain_db: 2.0,
                q: 1.5,
            },
        ],
    )?;
    let mut cascades = BTreeMap::new();
    cascades.insert(MonitorChannel::Left, left_cascade);
    cascades.insert(MonitorChannel::Right, right_cascade);

    let headroom = compute_group_headroom(&cascades, &freqs, -0.5)?;
    assert_eq!(headroom.worst_channel, MonitorChannel::Right);
    assert!(headroom.worst_peak_boost_db > 6.5);
    assert!(headroom.global_trim_db < -7.0);
    assert!((headroom.post_trim_max_peak_db - (-0.5)).abs() < 1.0e-6);
    assert!(
        (headroom.global_trim_linear - 10.0_f64.powf(headroom.global_trim_db / 20.0)).abs()
            < 1.0e-9
    );
    Ok(())
}

#[test]
fn test_full_multichannel_calibration_pipeline() -> Result<(), RoomEqSpecError> {
    let freqs = build_log_frequency_grid(20.0, 20000.0, 96)?;
    let measurements = vec![
        ChannelMeasurement {
            channel: MonitorChannel::Left,
            points: build_synthetic_room_response(&freqs, 100.0, 6.0, 250.0, -9.0, 0.8),
        },
        ChannelMeasurement {
            channel: MonitorChannel::Right,
            points: build_synthetic_room_response(&freqs, 110.0, 5.0, 400.0, -4.0, 0.6),
        },
        ChannelMeasurement {
            channel: MonitorChannel::Center,
            points: build_synthetic_room_response(&freqs, 180.0, 4.5, 1000.0, -3.5, 0.4),
        },
    ];
    let spec = RoomEqCalibrationSpec {
        sample_rate_hz: 48000.0,
        smoothing: SmoothingMode::OctaveFraction { denominator: 6 },
        target_curve: TargetCurvePreset::Flat { ref_level_db: 0.0 },
        protection: BoostProtectionPolicy::default_studio(),
        ceiling_db: -1.0,
        eval_freqs_hz: freqs.clone(),
    };
    let centers = vec![40.0, 100.0, 250.0, 400.0, 1000.0, 4000.0];
    let report = calibrate_room_eq(&spec, &measurements, &centers, 1.4)?;
    assert!(report.all_stable);
    assert!(report.all_boosts_protected);
    assert_eq!(report.channels.len(), 3);
    assert!(report.headroom.global_trim_db < -1.0);
    assert!((report.headroom.post_trim_max_peak_db - (-1.0)).abs() < 1.0e-6);

    if let Some(left) = report.channels.get(&MonitorChannel::Left) {
        assert!(left.clamped_band_count >= 1);
        assert!(left.deviation_after.rms_error_db < left.deviation_before.rms_error_db);
        assert!((left.trim_db - report.headroom.global_trim_db).abs() < 1.0e-9);
    } else {
        return Err(RoomEqSpecError::MissingChannel(
            "缺少左前置结果".to_string(),
        ));
    }
    Ok(())
}

#[test]
fn test_error_messages_are_chinese_and_reject_invalid_inputs() {
    let err_sr = BiquadCoeffs::from_band(
        &BiquadBandSpec {
            kind: BiquadFilterKind::Peaking,
            freq_hz: 1000.0,
            gain_db: 2.0,
            q: 1.0,
        },
        1000.0,
    );
    assert!(err_sr.is_err());
    if let Err(e) = err_sr {
        assert!(e.to_string().contains("采样率"));
    }

    let empty_dev = evaluate_target_deviation(
        MonitorChannel::Left,
        &[],
        &TargetCurvePreset::Flat { ref_level_db: 0.0 },
    );
    assert!(empty_dev.is_err());
    if let Err(e) = empty_dev {
        assert!(e.to_string().contains("频响"));
    }

    let dummy_dev = evaluate_target_deviation(
        MonitorChannel::Left,
        &[
            FreqResponsePoint {
                freq_hz: 100.0,
                mag_db: 0.0,
            },
            FreqResponsePoint {
                freq_hz: 1000.0,
                mag_db: 0.0,
            },
        ],
        &TargetCurvePreset::Flat { ref_level_db: 0.0 },
    );
    if let Ok(dev) = dummy_dev {
        let bad_q = design_correction_bands(&dev, &[200.0], 0.0);
        assert!(bad_q.is_err());
        if let Err(e) = bad_q {
            assert!(e.to_string().contains("Q"));
        }
    }
}
