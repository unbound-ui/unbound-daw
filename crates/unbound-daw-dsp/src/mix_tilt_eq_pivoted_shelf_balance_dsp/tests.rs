use super::*;

#[test]
fn zero_tilt_passthrough_is_exact() {
    let config = TiltEqConfig::default_with_sample_rate(48000.0);
    let mut eq = PivotedTiltEqDsp::new(config).ok();
    assert!(eq.is_some());
    if let Some(ref mut proc_eq) = eq {
        let mut left = [0.0_f32, 0.25, -0.5, 0.75, -0.125, 0.99];
        let mut right = [0.5_f32, -0.25, 0.1, -0.8, 0.33, -0.44];
        let orig_l = left;
        let orig_r = right;
        let res = proc_eq.process_stereo_block(&mut left, &mut right);
        assert!(res.is_ok());
        assert_eq!(left, orig_l);
        assert_eq!(right, orig_r);
        let m = proc_eq.metrics();
        assert!(m.is_passthrough);
        assert_eq!(m.processed_frames, 6);
        assert!((m.low_shelf_db + m.high_shelf_db).abs() < 1.0e-12);
    }
    let conserved = verify_zero_tilt_conservation(48000.0, 1000.0, 12.0);
    assert_eq!(conserved, Ok(true));
}

#[test]
fn complementary_shelf_gains_sum_to_zero() {
    let coeffs = compute_tilt_coefficients(48000.0, 1200.0, 6.0, 6.0);
    assert!(coeffs.is_ok());
    if let Ok(c) = coeffs {
        assert!(!c.is_bypass);
        assert!((c.high_shelf_db - 3.0).abs() < 1.0e-9);
        assert!((c.low_shelf_db + 3.0).abs() < 1.0e-9);
        assert!((c.low_shelf_db + c.high_shelf_db).abs() < 1.0e-12);
        assert!(c.a1.abs() < 1.0);
    }
}

#[test]
fn pivot_frequency_stays_near_unity_gain() {
    let config = TiltEqConfig {
        sample_rate_hz: 48000.0,
        pivot_freq_hz: 1000.0,
        tilt_gain_db: 8.0,
        max_gain_db: 12.0,
        slope_db_per_oct: 6.0,
        smoothing_time_ms: 0.0,
    };
    let eq = PivotedTiltEqDsp::new(config);
    assert!(eq.is_ok());
    if let Ok(proc_eq) = eq {
        let resp = proc_eq.evaluate_response(1000.0);
        assert!(resp.is_ok());
        if let Ok(r) = resp {
            assert!(r.magnitude_db.abs() < 0.02);
        }
        let dc = proc_eq.evaluate_response(0.0);
        let nyq = proc_eq.evaluate_response(24000.0);
        if let (Ok(r_dc), Ok(r_nyq)) = (dc, nyq) {
            assert!((r_dc.magnitude_db + 4.0).abs() < 0.05);
            assert!((r_nyq.magnitude_db - 4.0).abs() < 0.05);
        }
    }
}

#[test]
fn phase_and_magnitude_symmetry_around_pivot() {
    let config_pos = TiltEqConfig {
        sample_rate_hz: 96000.0,
        pivot_freq_hz: 1000.0,
        tilt_gain_db: 6.0,
        max_gain_db: 12.0,
        slope_db_per_oct: 6.0,
        smoothing_time_ms: 0.0,
    };
    let config_neg = TiltEqConfig {
        tilt_gain_db: -6.0,
        ..config_pos
    };
    let eq_pos = PivotedTiltEqDsp::new(config_pos);
    let eq_neg = PivotedTiltEqDsp::new(config_neg);
    assert!(eq_pos.is_ok());
    assert!(eq_neg.is_ok());
    if let (Ok(p), Ok(n)) = (eq_pos, eq_neg) {
        let phase_err = p.compute_phase_symmetry_error(1.0);
        assert!(phase_err.is_ok());
        if let Ok(e) = phase_err {
            assert!(e < 0.02);
        }
        let mag_err = p.compute_magnitude_antisymmetry_error_db(1.0);
        assert!(mag_err.is_ok());
        if let Ok(e) = mag_err {
            assert!(e < 0.05);
        }
        let r_pos = p.evaluate_response(2000.0);
        let r_neg = n.evaluate_response(2000.0);
        if let (Ok(rp), Ok(rn)) = (r_pos, r_neg) {
            assert!((rp.phase_rad + rn.phase_rad).abs() < 0.01);
            assert!((rp.magnitude_db + rn.magnitude_db).abs() < 0.02);
        }
    }
}

#[test]
fn parameter_validation_and_chinese_errors() {
    let bad_sr = TiltEqConfig {
        sample_rate_hz: 4000.0,
        ..TiltEqConfig::default()
    };
    assert_eq!(
        PivotedTiltEqDsp::new(bad_sr).err(),
        Some(TiltEqError::InvalidSampleRate)
    );
    let bad_pivot = TiltEqConfig {
        pivot_freq_hz: 23000.0,
        ..TiltEqConfig::default()
    };
    assert_eq!(
        PivotedTiltEqDsp::new(bad_pivot).err(),
        Some(TiltEqError::PivotOutOfRange)
    );
    let bad_slope = TiltEqConfig {
        slope_db_per_oct: 24.0,
        ..TiltEqConfig::default()
    };
    assert_eq!(
        PivotedTiltEqDsp::new(bad_slope).err(),
        Some(TiltEqError::SlopeOutOfRange)
    );
    let bad_gain = TiltEqConfig {
        tilt_gain_db: 15.0,
        max_gain_db: 12.0,
        ..TiltEqConfig::default()
    };
    assert_eq!(
        PivotedTiltEqDsp::new(bad_gain).err(),
        Some(TiltEqError::TiltGainOutOfRange)
    );
    let bad_nan = TiltEqConfig {
        tilt_gain_db: f64::NAN,
        ..TiltEqConfig::default()
    };
    assert_eq!(
        PivotedTiltEqDsp::new(bad_nan).err(),
        Some(TiltEqError::NonFiniteParameter)
    );
    let msg = format!("{}", TiltEqError::PivotOutOfRange);
    assert!(msg.contains("支点频率"));
}

#[test]
fn clamping_and_buffer_mismatch_checks() {
    let config = TiltEqConfig {
        max_gain_db: 9.0,
        ..TiltEqConfig::default()
    };
    let eq = PivotedTiltEqDsp::new(config);
    assert!(eq.is_ok());
    if let Ok(mut proc_eq) = eq {
        assert_eq!(proc_eq.set_tilt_gain_db(14.0), Ok(9.0));
        assert_eq!(proc_eq.set_tilt_gain_db(-14.0), Ok(-9.0));
        assert_eq!(proc_eq.set_slope_db_per_oct(18.0), Ok(12.0));
        assert_eq!(proc_eq.set_slope_db_per_oct(0.25), Ok(1.0));
        assert_eq!(proc_eq.set_max_gain_db(6.0), Ok(-6.0));
        let mut l = [0.1_f32; 4];
        let mut r = [0.1_f32; 3];
        assert_eq!(
            proc_eq.process_stereo_block(&mut l, &mut r).err(),
            Some(TiltEqError::BufferLengthMismatch)
        );
    }
}

#[test]
fn smoothing_transitions_without_step_jump() {
    let config = TiltEqConfig {
        sample_rate_hz: 48000.0,
        pivot_freq_hz: 1000.0,
        tilt_gain_db: 0.0,
        max_gain_db: 12.0,
        slope_db_per_oct: 6.0,
        smoothing_time_ms: 15.0,
    };
    let eq = PivotedTiltEqDsp::new(config);
    assert!(eq.is_ok());
    if let Ok(mut proc_eq) = eq {
        assert_eq!(proc_eq.set_tilt_gain_db(10.0), Ok(10.0));
        let (first_l, _) = proc_eq.process_sample_pair(0.5, 0.5);
        assert!(first_l.is_finite());
        let first_tilt = proc_eq.metrics().current_tilt_db;
        assert!(first_tilt > 0.0 && first_tilt < 1.0);
        let mut idx = 0;
        while idx < 6000 {
            let _ = proc_eq.process_sample_pair(0.25, -0.25);
            idx += 1;
        }
        let settled_tilt = proc_eq.metrics().current_tilt_db;
        assert!((settled_tilt - 10.0).abs() < 0.05);
        assert_eq!(proc_eq.snap_parameters(), Ok(()));
        assert!((proc_eq.metrics().current_tilt_db - 10.0).abs() < 1.0e-9);
    }
}
