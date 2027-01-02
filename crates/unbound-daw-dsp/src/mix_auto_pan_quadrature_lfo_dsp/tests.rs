use super::{
    AutoPanConfig, AutoPanError, LfoWaveform, PanLaw, QuadratureLfoAutoPan, compute_pan_gains,
    evaluate_lfo,
};

const EPS: f32 = 1e-4;

#[test]
fn config_validation_rejects_invalid_inputs() {
    let mut cfg = AutoPanConfig::default();
    cfg.sample_rate_hz = 0.0;
    assert_eq!(
        QuadratureLfoAutoPan::new(cfg).err(),
        Some(AutoPanError::InvalidSampleRate)
    );

    let mut cfg = AutoPanConfig::default();
    cfg.rate_hz = 25_000.0;
    assert_eq!(
        QuadratureLfoAutoPan::new(cfg).err(),
        Some(AutoPanError::InvalidRateHz)
    );

    let mut cfg = AutoPanConfig::default();
    cfg.phase_offset_deg = f32::NAN;
    assert_eq!(
        QuadratureLfoAutoPan::new(cfg).err(),
        Some(AutoPanError::InvalidPhaseOffsetDeg)
    );

    let mut cfg = AutoPanConfig::default();
    cfg.depth = 1.2;
    assert_eq!(
        QuadratureLfoAutoPan::new(cfg).err(),
        Some(AutoPanError::InvalidDepth)
    );

    let mut cfg = AutoPanConfig::default();
    cfg.depth_smooth_ms = -1.0;
    assert_eq!(
        QuadratureLfoAutoPan::new(cfg).err(),
        Some(AutoPanError::InvalidSmoothingMs)
    );

    let mut cfg = AutoPanConfig::default();
    cfg.stereo_width = 2.5;
    assert_eq!(
        QuadratureLfoAutoPan::new(cfg).err(),
        Some(AutoPanError::InvalidStereoWidth)
    );
}

#[test]
fn error_display_messages_are_chinese() {
    let err = AutoPanError::InvalidDepth;
    let text = format!("{err}");
    assert!(text.contains("调制深度"));
}

#[test]
fn constant_power_neg3db_preserves_total_power() {
    let pans = [-1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0];
    for p in pans {
        let (gl, gr) = compute_pan_gains(p, PanLaw::ConstantPowerNeg3Db);
        let power = gl * gl + gr * gr;
        assert!((power - 1.0).abs() < EPS);
    }
    let (cl, cr) = compute_pan_gains(0.0, PanLaw::ConstantPowerNeg3Db);
    assert!((cl - core::f32::consts::FRAC_1_SQRT_2).abs() < EPS);
    assert!((cr - core::f32::consts::FRAC_1_SQRT_2).abs() < EPS);
}

#[test]
fn linear_and_neg4p5db_pan_laws_match_endpoints_and_center() {
    let (ll, lr) = compute_pan_gains(-1.0, PanLaw::Linear);
    assert!((ll - 1.0).abs() < EPS && lr.abs() < EPS);
    let (rl, rr) = compute_pan_gains(1.0, PanLaw::Linear);
    assert!(rl.abs() < EPS && (rr - 1.0).abs() < EPS);
    let (cl, cr) = compute_pan_gains(0.0, PanLaw::Linear);
    assert!((cl - 0.5).abs() < EPS && (cr - 0.5).abs() < EPS);

    let (c45l, c45r) = compute_pan_gains(0.0, PanLaw::ConstantPowerNeg4p5Db);
    assert!((c45l - c45r).abs() < EPS);
    assert!(c45l > 0.5 && c45l < core::f32::consts::FRAC_1_SQRT_2);
}

#[test]
fn quadrature_lfo_maintains_90_degree_phase_offset() {
    let cfg = AutoPanConfig {
        sample_rate_hz: 48_000.0,
        rate_hz: 2.0,
        phase_offset_deg: 90.0,
        depth: 1.0,
        depth_smooth_ms: 0.0,
        stereo_width: 1.0,
        pan_law: PanLaw::ConstantPowerNeg3Db,
        waveform: LfoWaveform::Sine,
    };
    let mut panner = QuadratureLfoAutoPan::new(cfg).ok();
    assert!(panner.is_some());
    if let Some(ref mut p) = panner {
        let mut max_radius_err: f32 = 0.0;
        for _ in 0..480 {
            let f = p.process_sample(1.0, 1.0);
            let r2 = f.lfo_left * f.lfo_left + f.lfo_right * f.lfo_right;
            let err = (r2 - 1.0).abs();
            if err > max_radius_err {
                max_radius_err = err;
            }
        }
        assert!(max_radius_err < 1e-3);
    }
}

#[test]
fn depth_smoothing_ramps_monotonically_without_jumps() {
    let cfg = AutoPanConfig {
        sample_rate_hz: 48_000.0,
        rate_hz: 1.0,
        phase_offset_deg: 90.0,
        depth: 0.0,
        depth_smooth_ms: 10.0,
        stereo_width: 1.0,
        pan_law: PanLaw::ConstantPowerNeg3Db,
        waveform: LfoWaveform::Sine,
    };
    let res = QuadratureLfoAutoPan::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut panner) = res {
        assert_eq!(panner.set_depth(1.0), Ok(()));
        let mut prev = panner.current_smoothed_depth();
        assert!(prev.abs() < EPS);
        for _ in 0..2400 {
            let frame = panner.process_sample(0.5, 0.5);
            assert!(frame.smoothed_depth >= prev);
            assert!(frame.smoothed_depth <= 1.0);
            assert!(frame.smoothed_depth - prev < 0.01);
            prev = frame.smoothed_depth;
        }
        assert!(prev > 0.99);
    }
}

#[test]
fn zero_depth_is_unity_passthrough_for_all_pan_laws() {
    let laws = [
        PanLaw::ConstantPowerNeg3Db,
        PanLaw::ConstantPowerNeg4p5Db,
        PanLaw::Linear,
    ];
    for law in laws {
        let cfg = AutoPanConfig {
            depth: 0.0,
            depth_smooth_ms: 0.0,
            pan_law: law,
            ..AutoPanConfig::default()
        };
        let res = QuadratureLfoAutoPan::new(cfg);
        assert!(res.is_ok());
        if let Ok(mut panner) = res {
            let frame = panner.process_sample(0.6, -0.4);
            assert!((frame.left - 0.6).abs() < EPS);
            assert!((frame.right + 0.4).abs() < EPS);
        }
    }
}

#[test]
fn stereo_width_zero_folds_to_mono() {
    let cfg = AutoPanConfig {
        depth: 1.0,
        depth_smooth_ms: 0.0,
        stereo_width: 0.0,
        ..AutoPanConfig::default()
    };
    let res = QuadratureLfoAutoPan::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut panner) = res {
        panner.reset_with_phase(0.125);
        let frame = panner.process_sample(0.8, 0.2);
        assert!((frame.left - frame.right).abs() < EPS);
    }
}

#[test]
fn mono_to_stereo_preserves_constant_power_energy() {
    let cfg = AutoPanConfig {
        sample_rate_hz: 48_000.0,
        rate_hz: 10.0,
        depth: 1.0,
        depth_smooth_ms: 0.0,
        stereo_width: 1.0,
        pan_law: PanLaw::ConstantPowerNeg3Db,
        waveform: LfoWaveform::Triangle,
        phase_offset_deg: 90.0,
    };
    let res = QuadratureLfoAutoPan::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut panner) = res {
        let mono = [0.7_f32; 256];
        let mut left = [0.0_f32; 256];
        let mut right = [0.0_f32; 256];
        assert_eq!(
            panner.process_mono_to_stereo(&mono, &mut left, &mut right),
            Ok(())
        );
        for i in 0..256 {
            let energy = left[i] * left[i] + right[i] * right[i];
            assert!((energy - 0.49).abs() < 1e-3);
        }
    }
}

#[test]
fn block_processing_validates_mismatched_lengths() {
    let res = QuadratureLfoAutoPan::new(AutoPanConfig::default());
    assert!(res.is_ok());
    if let Ok(mut panner) = res {
        let mut l = [0.0_f32; 8];
        let mut r = [0.0_f32; 4];
        assert_eq!(
            panner.process_stereo_block(&mut l, &mut r),
            Err(AutoPanError::InvalidBufferLength)
        );
        let m = [0.0_f32; 8];
        assert_eq!(
            panner.process_mono_to_stereo(&m, &mut l, &mut r),
            Err(AutoPanError::InvalidBufferLength)
        );
    }
}

#[test]
fn waveforms_stay_within_unit_bounds() {
    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::SmoothSquare,
    ];
    for wf in waveforms {
        for i in 0..100 {
            let phase = (i as f64) / 100.0;
            let v = evaluate_lfo(phase, wf);
            assert!(v.is_finite());
            assert!(v >= -1.0 && v <= 1.0);
        }
    }
    assert!((evaluate_lfo(0.25, LfoWaveform::Triangle) - 1.0).abs() < EPS);
    assert!((evaluate_lfo(0.75, LfoWaveform::Triangle) + 1.0).abs() < EPS);
    assert!(evaluate_lfo(0.25, LfoWaveform::SmoothSquare) > 0.99);
    assert!(evaluate_lfo(0.75, LfoWaveform::SmoothSquare) < -0.99);
}

#[test]
fn non_finite_input_samples_are_sanitized_to_zero() {
    let res = QuadratureLfoAutoPan::new(AutoPanConfig::default());
    assert!(res.is_ok());
    if let Ok(mut panner) = res {
        let frame = panner.process_sample(f32::NAN, f32::INFINITY);
        assert!(frame.left.is_finite() && frame.left.abs() < EPS);
        assert!(frame.right.is_finite() && frame.right.abs() < EPS);
    }
}
