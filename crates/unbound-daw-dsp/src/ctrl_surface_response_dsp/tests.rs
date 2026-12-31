use super::{
    CtrlSurfaceResponseBank, CtrlSurfaceResponseError, DEFAULT_SAMPLE_RATE_HZ,
    FaderCalibrationCurve, MAX_SURFACE_CHANNELS, MCU_PITCH_BEND_MAX, MotorDampingConfig,
    MotorDampingState, SurfaceChannelResponse, TakeoverMode, TouchReturnEnvelope, flush_denormal,
    sanitize_finite, sanitize_unit, sanitize_unit_f32,
};

#[test]
fn calibration_round_trip_within_one_lsb_and_monotonic() {
    let curve = FaderCalibrationCurve::linear_mcu();
    assert!(curve.validate().is_ok());

    let mut prev_norm = 0.0;
    let mut raw: u16 = 0;
    while raw <= MCU_PITCH_BEND_MAX {
        let norm = curve.raw_to_norm(raw);
        assert!(norm.is_finite());
        assert!((0.0..=1.0).contains(&norm));
        assert!(norm >= prev_norm);
        prev_norm = norm;

        let recovered = curve.norm_to_raw(norm);
        assert!(recovered.abs_diff(raw) <= 1);
        raw += 1;
    }
}

#[test]
fn calibration_default_deadband_and_unity() {
    let curve = FaderCalibrationCurve::default();
    assert!(curve.validate().is_ok());
    assert_eq!(curve.raw_to_norm(0), 0.0);
    assert_eq!(curve.raw_to_norm(curve.deadband_raw), 0.0);
    assert_eq!(curve.raw_to_norm(MCU_PITCH_BEND_MAX), 1.0);
    assert_eq!(
        curve.raw_to_norm(MCU_PITCH_BEND_MAX - curve.deadband_raw),
        1.0
    );
    let unity = curve.unity_norm();
    assert!(unity > 0.7 && unity < 0.8);
}

#[test]
fn calibration_invalid_ranges_return_chinese_errors() {
    let bad = FaderCalibrationCurve {
        raw_min: 1000,
        raw_unity_0db: 500,
        raw_max: 2000,
        deadband_raw: 2,
        taper_exponent: 1.0,
    };
    let err = bad.validate();
    assert!(matches!(
        err,
        Err(CtrlSurfaceResponseError::InvalidCalibrationRange { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("推子校准范围无效"));
    }
}

#[test]
fn sanitize_handles_nan_inf_and_denormals() {
    assert_eq!(flush_denormal(1e-30), 0.0);
    assert_eq!(flush_denormal(f64::NAN), 0.0);
    assert_eq!(flush_denormal(f64::INFINITY), 0.0);
    assert_eq!(flush_denormal(f64::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_finite(f64::NAN, 0.25), 0.25);
    assert_eq!(sanitize_unit(1.5, 0.2), 1.0);
    assert_eq!(sanitize_unit(-0.5, 0.2), 0.0);
    assert_eq!(sanitize_unit(f64::NAN, 0.42), 0.42);
    assert_eq!(sanitize_unit_f32(f32::INFINITY, 0.3_f32), 0.3_f32);
    assert_eq!(sanitize_unit_f32(1e-30_f32, 0.3_f32), 0.0_f32);
}

#[test]
fn motor_damping_critically_damped_and_step_limited() {
    let cfg = MotorDampingConfig::default();
    assert!(cfg.validate().is_ok());

    let mut motor = MotorDampingState::new(0.0);
    let dt = 1.0 / DEFAULT_SAMPLE_RATE_HZ;
    let mut prev = 0.0;
    let mut max_step = 0.0_f64;
    let mut max_pos = 0.0_f64;

    let mut frame = 0;
    while frame < 48_000 {
        let pos = motor.step(1.0, dt, &cfg);
        assert!(pos.is_finite());
        assert!((0.0..=1.0).contains(&pos));
        let step = (pos - prev).abs();
        if step > max_step {
            max_step = step;
        }
        if pos > max_pos {
            max_pos = pos;
        }
        prev = pos;
        frame += 1;
    }

    assert!(max_step <= cfg.max_step_delta + 1e-12);
    assert!(max_pos <= 1.0);
    assert!((motor.position - 1.0).abs() <= cfg.deadband_norm);
    assert!(motor.is_settled);
}

#[test]
fn motor_damping_survives_non_finite_targets() {
    let cfg = MotorDampingConfig::default();
    let mut motor = MotorDampingState::new(0.5);
    let dt = 1.0 / DEFAULT_SAMPLE_RATE_HZ;

    let values = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e-40, -1e-40];
    let mut i = 0;
    while i < values.len() {
        let out = motor.step(values[i], dt, &cfg);
        assert!(out.is_finite());
        assert!((0.0..=1.0).contains(&out));
        i += 1;
    }
}

#[test]
fn takeover_pickup_latch_waits_for_crossing() {
    let mut ch = SurfaceChannelResponse::new(0.7);
    ch.last_hw_norm = 0.1;
    ch.set_takeover_mode(TakeoverMode::PickupLatch);

    let out1 = ch.on_hardware_norm(0.3, DEFAULT_SAMPLE_RATE_HZ);
    assert!(!ch.pickup_latched);
    assert!((out1 - 0.7).abs() < 1e-9);

    let out2 = ch.on_hardware_norm(0.72, DEFAULT_SAMPLE_RATE_HZ);
    assert!(ch.pickup_latched);
    assert!((out2 - 0.72).abs() < 1e-9);
}

#[test]
fn takeover_value_scaling_avoids_jump() {
    let mut ch = SurfaceChannelResponse::new(0.8);
    ch.last_hw_norm = 0.2;
    ch.set_takeover_mode(TakeoverMode::ValueScaling);

    let out_small = ch.on_hardware_norm(0.25, DEFAULT_SAMPLE_RATE_HZ);
    assert!(out_small >= 0.8);
    assert!((out_small - 0.8).abs() < 0.05);

    let out_top = ch.on_hardware_norm(1.0, DEFAULT_SAMPLE_RATE_HZ);
    assert!((out_top - 1.0).abs() < 1e-9);
}

#[test]
fn touch_return_envelope_fades_smoothly() {
    let mut env = TouchReturnEnvelope::default();
    env.trigger(1.0, 100.0);
    let mid = env.evaluate_and_advance(0.0, 0.05);
    assert!(mid > 0.45 && mid < 0.55);
    let done = env.evaluate_and_advance(0.0, 0.06);
    assert_eq!(done, 0.0);
    assert!(!env.active);
}

#[test]
fn echo_suppression_blocks_feedback_when_touched_or_recent() {
    let mut ch = SurfaceChannelResponse::new(0.2);
    ch.on_touch(true, 0.2);
    ch.motor.position = 0.8;
    assert_eq!(ch.maybe_emit_motor_feedback(DEFAULT_SAMPLE_RATE_HZ), None);
    assert!(ch.suppressed_echo_count >= 1);

    ch.on_touch(false, 0.8);
    let _ = ch.on_hardware_raw(8000, DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(ch.maybe_emit_motor_feedback(DEFAULT_SAMPLE_RATE_HZ), None);

    let dt = 1.0 / DEFAULT_SAMPLE_RATE_HZ;
    let suppress_frames = (ch.config.echo_suppression_ms * 0.001 * DEFAULT_SAMPLE_RATE_HZ) as usize;
    let mut i = 0;
    while i < suppress_frames + 10 {
        let _ = ch.process_sample(0.9, dt);
        i += 1;
    }
    let emitted = ch.maybe_emit_motor_feedback(DEFAULT_SAMPLE_RATE_HZ);
    assert!(emitted.is_some());
    assert_eq!(ch.maybe_emit_motor_feedback(DEFAULT_SAMPLE_RATE_HZ), None);
}

#[test]
fn bank_validation_and_multi_block_stress() {
    let bad_ch = CtrlSurfaceResponseBank::new(0, DEFAULT_SAMPLE_RATE_HZ);
    assert!(matches!(
        bad_ch,
        Err(CtrlSurfaceResponseError::InvalidChannelCount { .. })
    ));

    let bad_sr = CtrlSurfaceResponseBank::new(8, 100.0);
    assert!(matches!(
        bad_sr,
        Err(CtrlSurfaceResponseError::InvalidSampleRate)
    ));

    let too_many = CtrlSurfaceResponseBank::new(MAX_SURFACE_CHANNELS + 1, DEFAULT_SAMPLE_RATE_HZ);
    assert!(matches!(
        too_many,
        Err(CtrlSurfaceResponseError::InvalidChannelCount { .. })
    ));

    let bank_res = CtrlSurfaceResponseBank::new(8, DEFAULT_SAMPLE_RATE_HZ);
    assert!(bank_res.is_ok());
    if let Ok(mut bank) = bank_res {
        let targets = [0.75_f64; 128];
        let mut outputs = [0.0_f64; 128];
        let mut block = 0;
        while block < 1024 {
            let processed = bank.process_block_channel(0, &targets, &mut outputs);
            assert_eq!(processed, Ok(128));
            let mut s = 0;
            while s < 128 {
                assert!(outputs[s].is_finite());
                assert!((0.0..=1.0).contains(&outputs[s]));
                s += 1;
            }
            block += 1;
        }
        let telemetry = bank.telemetry(0);
        assert!(telemetry.is_ok());
        if let Ok(t) = telemetry {
            assert!((t.position - 0.75).abs() <= 0.001);
        }

        let mut feedback_buf = [(0usize, 0u16); 8];
        let emitted = bank.poll_all_feedback(&mut feedback_buf);
        assert_eq!(emitted, 1);
        assert_eq!(feedback_buf[0].0, 0);
    }
}
