use super::{
    DopplerConfig, DopplerError, DopplerKinematics, DopplerShiftProcessor, FractionalDelayLine,
    StereoDopplerProcessor, Vec3, exp_neg_f64, sqrt_f64,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    let diff = if a >= b { a - b } else { b - a };
    diff <= tol
}

fn approx_eq_f32(a: f32, b: f32, tol: f32) -> bool {
    let diff = if a >= b { a - b } else { b - a };
    diff <= tol
}

#[test]
fn pure_core_math_helpers_are_accurate() {
    assert!(approx_eq(sqrt_f64(0.0), 0.0, 1e-12));
    assert!(approx_eq(sqrt_f64(4.0), 2.0, 1e-12));
    assert!(approx_eq(sqrt_f64(2.0), 1.414_213_562_373_095_1, 1e-12));
    assert!(approx_eq(sqrt_f64(144.0), 12.0, 1e-10));
    assert!(approx_eq(exp_neg_f64(0.0), 1.0, 1e-12));
    assert!(approx_eq(exp_neg_f64(1.0), 0.367_879_441_171_442_33, 1e-9));
    assert!(approx_eq(exp_neg_f64(5.0), 0.006_737_946_999_085_467, 1e-9));
    assert!(approx_eq(exp_neg_f64(100.0), 0.0, 1e-12));
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = DopplerConfig::default_48k();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 100.0;
    assert_eq!(cfg.validate(), Err(DopplerError::InvalidSampleRate));

    cfg = DopplerConfig::default_48k();
    cfg.speed_of_sound_mps = 50.0;
    assert_eq!(cfg.validate(), Err(DopplerError::InvalidSpeedOfSound));

    cfg = DopplerConfig::default_48k();
    cfg.max_distance_meters = 5000.0;
    assert_eq!(cfg.validate(), Err(DopplerError::InvalidMaxDistance));

    cfg = DopplerConfig::default_48k();
    cfg.reference_distance_meters = 0.01;
    assert_eq!(cfg.validate(), Err(DopplerError::InvalidReferenceDistance));

    cfg = DopplerConfig::default_48k();
    cfg.delay_smoothing_ms = -1.0;
    assert_eq!(cfg.validate(), Err(DopplerError::InvalidSmoothingTime));

    cfg = DopplerConfig::default_48k();
    cfg.doppler_strength = 3.0;
    assert_eq!(cfg.validate(), Err(DopplerError::InvalidDopplerStrength));
}

#[test]
fn doppler_error_messages_are_chinese() {
    let errors = [
        DopplerError::InvalidSampleRate,
        DopplerError::InvalidSpeedOfSound,
        DopplerError::InvalidMaxDistance,
        DopplerError::InvalidReferenceDistance,
        DopplerError::InvalidSmoothingTime,
        DopplerError::InvalidDopplerStrength,
        DopplerError::NonFiniteInput,
        DopplerError::NegativeDistance,
        DopplerError::BufferLengthMismatch,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}

#[test]
fn doppler_ratio_matches_approaching_and_receding_physics() {
    let approaching = DopplerKinematics {
        source_position: Vec3::new(10.0, 0.0, 0.0),
        source_velocity: Vec3::new(-34.3, 0.0, 0.0),
        listener_position: Vec3::new(0.0, 0.0, 0.0),
        listener_velocity: Vec3::new(0.0, 0.0, 0.0),
    };
    let ratio_in = approaching.doppler_ratio(343.0, 1.0);
    assert!(ratio_in.is_ok());
    if let Ok(r) = ratio_in {
        assert!(approx_eq(r, 343.0 / (343.0 - 34.3), 1e-6));
        assert!(r > 1.0);
    }

    let receding = DopplerKinematics {
        source_position: Vec3::new(10.0, 0.0, 0.0),
        source_velocity: Vec3::new(34.3, 0.0, 0.0),
        listener_position: Vec3::new(0.0, 0.0, 0.0),
        listener_velocity: Vec3::new(0.0, 0.0, 0.0),
    };
    let ratio_out = receding.doppler_ratio(343.0, 1.0);
    assert!(ratio_out.is_ok());
    if let Ok(r) = ratio_out {
        assert!(approx_eq(r, 343.0 / (343.0 + 34.3), 1e-6));
        assert!(r < 1.0);
    }

    let static_case = DopplerKinematics {
        source_position: Vec3::new(5.0, 0.0, 0.0),
        source_velocity: Vec3::new(0.0, 0.0, 0.0),
        listener_position: Vec3::new(0.0, 0.0, 0.0),
        listener_velocity: Vec3::new(0.0, 0.0, 0.0),
    };
    assert_eq!(static_case.doppler_ratio(343.0, 1.0), Ok(1.0));
}

#[test]
fn lagrange4_delay_line_preserves_integer_impulse() {
    let mut line = FractionalDelayLine::new();
    let _ = line.push(1.0);
    let mut i = 0;
    while i < 10 {
        let _ = line.push(0.0);
        i += 1;
    }
    let hit = line.read_lagrange4(10.0);
    let miss_before = line.read_lagrange4(9.0);
    let miss_after = line.read_lagrange4(11.0);
    assert!(approx_eq_f32(hit, 1.0, 1e-5));
    assert!(approx_eq_f32(miss_before, 0.0, 1e-5));
    assert!(approx_eq_f32(miss_after, 0.0, 1e-5));
}

#[test]
fn approaching_source_shifts_phase_faster_than_receding() {
    let mut cfg = DopplerConfig::default_48k();
    cfg.enable_distance_attenuation = false;
    cfg.delay_smoothing_ms = 0.0;

    let mut proc_in = DopplerShiftProcessor::new(cfg);
    assert!(proc_in.is_ok());
    let mut proc_out = DopplerShiftProcessor::new(cfg);
    assert!(proc_out.is_ok());

    let mut input = [0.0f32; 256];
    let mut out_in = [0.0f32; 256];
    let mut out_out = [0.0f32; 256];
    let mut k = 0usize;
    while k < input.len() {
        let t = (k as f64) * 0.1;
        input[k] = (t - (t * t * t) / 6.0) as f32;
        k += 1;
    }

    if let (Ok(p_in), Ok(p_out)) = (proc_in.as_mut(), proc_out.as_mut()) {
        assert_eq!(p_in.snap_to_distance_meters(15.0), Ok(()));
        assert_eq!(p_out.snap_to_distance_meters(5.0), Ok(()));
        assert_eq!(
            p_in.process_block_with_distance(&input, &mut out_in, 15.0, 5.0),
            Ok(())
        );
        assert_eq!(
            p_out.process_block_with_distance(&input, &mut out_out, 5.0, 15.0),
            Ok(())
        );
        assert!(p_in.telemetry().doppler_ratio > 1.0);
        assert!(p_out.telemetry().doppler_ratio < 1.0);
    }
}

#[test]
fn nan_inf_and_denormal_inputs_are_sanitized() {
    let cfg = DopplerConfig::default_48k();
    let res = DopplerShiftProcessor::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut proc_node) = res {
        let input = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.0e-30, 0.25];
        let mut output = [0.0f32; 5];
        assert_eq!(proc_node.process_block(&input, &mut output), Ok(()));
        for sample in output {
            assert!(sample.is_finite());
        }
        assert_eq!(proc_node.telemetry().sanitized_input_count, 3);
    }
}

#[test]
fn stereo_processor_handles_independent_channels() {
    let mut cfg = DopplerConfig::default_48k();
    cfg.enable_distance_attenuation = true;
    let res = StereoDopplerProcessor::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut stereo) = res {
        let left_kin = DopplerKinematics {
            source_position: Vec3::new(-1.0, 0.0, 0.0),
            source_velocity: Vec3::new(0.0, 0.0, 0.0),
            listener_position: Vec3::default(),
            listener_velocity: Vec3::default(),
        };
        let right_kin = DopplerKinematics {
            source_position: Vec3::new(10.0, 0.0, 0.0),
            source_velocity: Vec3::new(0.0, 0.0, 0.0),
            listener_position: Vec3::default(),
            listener_velocity: Vec3::default(),
        };
        assert_eq!(stereo.update_stereo_kinematics(left_kin, right_kin), Ok(()));
        let (tl, tr) = stereo.telemetry();
        assert!(tl.distance_gain > tr.distance_gain);
        let in_l = [0.5f32; 32];
        let in_r = [0.5f32; 32];
        let mut out_l = [0.0f32; 32];
        let mut out_r = [0.0f32; 32];
        assert_eq!(
            stereo.process_block(&in_l, &in_r, &mut out_l, &mut out_r),
            Ok(())
        );
        for v in out_l {
            assert!(v.is_finite());
        }
        for v in out_r {
            assert!(v.is_finite());
        }
    }
}

#[test]
fn mismatched_buffers_and_non_finite_distance_error() {
    let cfg = DopplerConfig::default_48k();
    let res = DopplerShiftProcessor::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut proc_node) = res {
        let input = [0.1f32; 8];
        let mut short_out = [0.0f32; 4];
        assert_eq!(
            proc_node.process_block(&input, &mut short_out),
            Err(DopplerError::BufferLengthMismatch)
        );
        assert_eq!(
            proc_node.set_distance_meters(f64::NAN),
            Err(DopplerError::NonFiniteInput)
        );
        assert_eq!(
            proc_node.set_distance_meters(-2.0),
            Err(DopplerError::NegativeDistance)
        );
    }
}
