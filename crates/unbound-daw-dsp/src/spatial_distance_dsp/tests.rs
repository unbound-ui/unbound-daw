use super::*;

#[test]
fn error_messages_are_simplified_chinese_and_non_empty() {
    let variants = [
        SpatialDistanceError::InvalidSampleRate,
        SpatialDistanceError::InvalidDistanceRange,
        SpatialDistanceError::InvalidRolloffFactor,
        SpatialDistanceError::InvalidSpeedOfSound,
        SpatialDistanceError::InvalidRoomDimensions,
        SpatialDistanceError::InvalidAbsorptionCoefficient,
        SpatialDistanceError::InvalidSmoothingTime,
        SpatialDistanceError::InvalidChannelCount,
        SpatialDistanceError::InvalidMaxDelaySamples,
        SpatialDistanceError::NonFiniteInput,
    ];
    for err in variants {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn attenuation_curves_are_monotonic_and_bounded() -> Result<(), SpatialDistanceError> {
    let curves = [
        AttenuationCurve::InverseSquare,
        AttenuationCurve::Linear,
        AttenuationCurve::Exponential,
    ];
    for curve in curves {
        let model = DistanceModel::new(curve, 1.0, 20.0, 1.0, 0.0, 1.0)?;
        let g_ref = model.gain_for_distance(1.0);
        let g_mid = model.gain_for_distance(5.0);
        let g_far = model.gain_for_distance(20.0);
        assert!((g_ref - 1.0).abs() < 1.0e-12);
        assert!(g_mid < g_ref);
        assert!(g_far <= g_mid);
        assert!(g_far >= 0.0);
        assert!((model.gain_for_distance(0.0) - g_ref).abs() < 1.0e-12);
        assert!((model.gain_for_distance(100.0) - g_far).abs() < 1.0e-12);
    }
    Ok(())
}

#[test]
fn distance_model_exact_formulas() -> Result<(), SpatialDistanceError> {
    let inv_sq = DistanceModel::new(AttenuationCurve::InverseSquare, 1.0, 10.0, 1.0, 0.0, 1.0)?;
    assert!((inv_sq.gain_for_distance(4.0) - 0.25).abs() < 1.0e-12);

    let linear = DistanceModel::new(AttenuationCurve::Linear, 1.0, 11.0, 1.0, 0.0, 1.0)?;
    assert!((linear.gain_for_distance(6.0) - 0.5).abs() < 1.0e-12);

    let expo = DistanceModel::new(AttenuationCurve::Exponential, 1.0, 16.0, 2.0, 0.0, 1.0)?;
    assert!((expo.gain_for_distance(2.0) - 0.25).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn distance_model_rejects_invalid_params() {
    assert_eq!(
        DistanceModel::new(AttenuationCurve::InverseSquare, 0.0, 10.0, 1.0, 0.0, 1.0),
        Err(SpatialDistanceError::InvalidDistanceRange)
    );
    assert_eq!(
        DistanceModel::new(AttenuationCurve::Linear, 5.0, 2.0, 1.0, 0.0, 1.0),
        Err(SpatialDistanceError::InvalidDistanceRange)
    );
    assert_eq!(
        DistanceModel::new(AttenuationCurve::Exponential, 1.0, 10.0, -0.5, 0.0, 1.0),
        Err(SpatialDistanceError::InvalidRolloffFactor)
    );
}

#[test]
fn air_absorption_decreases_cutoff_and_coeff_with_distance() -> Result<(), SpatialDistanceError> {
    let cfg = AirAbsorptionConfig::new(0.6, 40.0, 20.0, 250.0, 18_000.0)?;
    let c_near = cfg.lowpass_coeff(1.0, DEFAULT_SAMPLE_RATE_HZ)?;
    let c_far = cfg.lowpass_coeff(50.0, DEFAULT_SAMPLE_RATE_HZ)?;
    assert!(c_near > c_far);
    assert!(c_far > 0.0 && c_near <= 1.0);
    assert!(cfg.effective_cutoff_hz(1.0) > cfg.effective_cutoff_hz(50.0));
    assert_eq!(
        cfg.lowpass_coeff(1.0, 0.0),
        Err(SpatialDistanceError::InvalidSampleRate)
    );
    Ok(())
}

#[test]
fn air_absorption_filter_sanitizes_non_finite_and_denormals() {
    let mut filter = AirAbsorptionFilter::new(0.25);
    let out1 = filter.process_sample(1.0);
    assert!((out1 - 0.25).abs() < 1.0e-12);
    let out_nan = filter.process_sample(f64::NAN);
    assert!(out_nan.is_finite());
    let out_inf = filter.process_sample(f64::INFINITY);
    assert!(out_inf.is_finite());
    filter.reset();
    let out_den = filter.process_sample(1.0e-25);
    assert_eq!(out_den, 0.0);
    filter.set_coeff(f64::NAN);
    assert_eq!(filter.process_sample(0.5), 0.5);
}

#[test]
fn doppler_smoother_clamps_slew_and_delay() -> Result<(), SpatialDistanceError> {
    let mut smoother = DopplerDelaySmoother::new(
        DEFAULT_SAMPLE_RATE_HZ,
        DEFAULT_SPEED_OF_SOUND_MPS,
        512.0,
        10.0,
        0.5,
    )?;
    let first = smoother.step_distance(1.0);
    assert!(first > 0.0);
    let second = smoother.step_distance(100.0);
    let delta = second - first;
    assert!(delta > 0.0);
    assert!(delta <= 0.5 + 1.0e-12);
    assert!(smoother.current_delay_samples() <= 512.0);
    assert_eq!(smoother.target_delay_samples(10_000.0), 512.0);

    let approach = smoother.doppler_pitch_ratio(-50.0);
    let recede = smoother.doppler_pitch_ratio(50.0);
    assert!(approach > 1.0);
    assert!(recede < 1.0);
    assert!(smoother.doppler_pitch_ratio(-10_000.0) <= MAX_DOPPLER_SHIFT_RATIO);
    assert!(smoother.doppler_pitch_ratio(10_000.0) >= 1.0 / MAX_DOPPLER_SHIFT_RATIO);
    smoother.reset();
    assert_eq!(smoother.current_delay_samples(), 0.0);
    Ok(())
}

#[test]
fn fixed_delay_line_delays_impulse_and_handles_nan() {
    let mut line = FixedDelayLine::new();
    let mut outputs = [0.0; 16];
    for (idx, slot) in outputs.iter_mut().enumerate() {
        let input = if idx == 0 {
            1.0
        } else if idx == 8 {
            f64::NAN
        } else {
            0.0
        };
        *slot = line.push_and_read(input, 4.0);
    }
    assert!((outputs[4] - 1.0).abs() < 1.0e-12);
    assert!(outputs.iter().all(|v| v.is_finite()));
    line.reset();
    assert_eq!(line.push_and_read(0.0, 4.0), 0.0);
}

#[test]
fn multichannel_pan_normalizes_energy_and_amplitude() -> Result<(), SpatialDistanceError> {
    let mut pan = MultiChannelPan::new(6)?;
    pan.set_gains(&[3.0, 4.0, 0.0, f64::NAN, -1.0, f64::INFINITY])?;
    pan.normalize_energy();
    assert!((pan.total_energy() - 1.0).abs() < 1.0e-12);
    assert!(pan.gains().iter().all(|g| g.is_finite() && *g >= 0.0));

    pan.set_gains(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0])?;
    pan.normalize_energy();
    assert!((pan.total_energy() - 1.0).abs() < 1.0e-12);

    pan.set_gains(&[1.0, 2.0, 1.0, 0.0, 0.0, 0.0])?;
    pan.normalize_amplitude();
    let sum: f64 = pan.gains().iter().sum();
    assert!((sum - 1.0).abs() < 1.0e-12);

    let speakers = [
        [-0.707, 0.707, 0.0],
        [0.707, 0.707, 0.0],
        [0.0, 1.0, 0.0],
        [-0.707, -0.707, 0.0],
        [0.707, -0.707, 0.0],
        [0.0, 0.0, 1.0],
    ];
    let az_pan = MultiChannelPan::pan_from_azimuth_elevation(0.0, 0.0, &speakers)?;
    assert!((az_pan.total_energy() - 1.0).abs() < 1.0e-12);
    assert!(az_pan.gains()[2] > az_pan.gains()[3]);
    Ok(())
}

#[test]
fn non_finite_coordinates_are_rejected_and_processor_runs_cleanly()
-> Result<(), SpatialDistanceError> {
    let model = DistanceModel::new(AttenuationCurve::InverseSquare, 1.0, 50.0, 1.0, 0.0, 1.0)?;
    let air = AirAbsorptionConfig::new(0.4, 50.0, 20.0, 300.0, 18_000.0)?;
    let smoother = DopplerDelaySmoother::new(
        DEFAULT_SAMPLE_RATE_HZ,
        DEFAULT_SPEED_OF_SOUND_MPS,
        2048.0,
        5.0,
        1.0,
    )?;
    let room = RoomGeometry::new(8.0, 10.0, 3.5, [0.8, 0.8, 0.75, 0.75, 0.65, 0.7])?;
    let speakers = [[-0.707, 0.707, 0.0], [0.707, 0.707, 0.0]];
    let mut proc_unit = SpatialDistanceProcessor::new(
        model,
        air,
        smoother,
        room,
        DEFAULT_SAMPLE_RATE_HZ,
        DEFAULT_SPEED_OF_SOUND_MPS,
        &speakers,
    )?;

    assert_eq!(
        proc_unit.compute_frame([f64::NAN, 2.0, 1.5], [4.0, 2.0, 1.5]),
        Err(SpatialDistanceError::NonFiniteInput)
    );
    assert_eq!(
        sanitize_vec3([1.0, f64::NEG_INFINITY, 0.0]),
        Err(SpatialDistanceError::NonFiniteInput)
    );

    let frame = proc_unit.compute_frame([2.0, 6.0, 1.5], [4.0, 2.0, 1.5])?;
    assert!(frame.direct_distance_m > 1.0);
    assert!(frame.direct_gain > 0.0 && frame.direct_gain <= 1.0);
    assert!(frame.direct_lowpass_coeff > 0.0 && frame.direct_lowpass_coeff <= 1.0);
    assert!((frame.pan.total_energy() - 1.0).abs() < 1.0e-12);
    for (idx, tap) in frame.reflections.iter().enumerate() {
        assert_eq!(tap.surface_index as usize, idx);
        assert!(tap.distance_m >= frame.direct_distance_m - 1.0e-6);
        assert!(tap.delay_samples >= 0.0);
        assert!(tap.gain_linear >= 0.0);
        assert!(tap.lowpass_coeff > 0.0 && tap.lowpass_coeff <= 1.0);
    }

    let sample_out = proc_unit.process_direct_sample(0.5, &frame);
    assert!(sample_out.is_finite());
    proc_unit.reset();
    Ok(())
}

#[test]
fn sanitize_helpers_zero_negative_zero_and_denormals() {
    let z = sanitize_finite(-0.0, 1.0);
    assert_eq!(z, 0.0);
    assert!(z.is_sign_positive());
    assert_eq!(sanitize_finite(1.0e-24, 1.0), 0.0);
    assert_eq!(sanitize_finite(f64::NAN, 2.0), 2.0);
    assert_eq!(sanitize_finite(f64::NAN, f64::INFINITY), 0.0);
    assert_eq!(sanitize_non_negative(-3.0, 1.0), 0.0);
    assert_eq!(flush_denormal(5.0e-22), 0.0);
    assert_eq!(flush_denormal(1.0e-10), 1.0e-10);
}
