use super::{
    DcBlockerConfig, DcBlockerError, DcBlockerStereo, NormalizationMode, compute_pole_radius,
    db_to_linear_f64, exp_f64, linear_to_db_f64, ln_f64, sin_cos_f64, sqrt_f64,
};

const PI: f64 = 3.141_592_653_589_793;
const TWO_PI: f64 = 6.283_185_307_179_586;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    let diff = if a > b { a - b } else { b - a };
    diff <= tol
}

#[test]
fn test_math_primitives_accuracy() {
    assert!(approx_eq(exp_f64(0.0), 1.0, 1.0e-15));
    assert!(approx_eq(exp_f64(1.0), 2.718_281_828_459_045, 1.0e-14));
    assert!(approx_eq(exp_f64(-1.0), 0.367_879_441_171_442_33, 1.0e-14));
    assert!(approx_eq(ln_f64(1.0), 0.0, 1.0e-15));
    assert!(approx_eq(ln_f64(exp_f64(2.5)), 2.5, 1.0e-13));
    assert!(approx_eq(sqrt_f64(0.0), 0.0, 1.0e-15));
    assert!(approx_eq(sqrt_f64(2.0), 1.414_213_562_373_095_1, 1.0e-14));
    assert!(approx_eq(sqrt_f64(16.0), 4.0, 1.0e-14));

    let (s0, c0) = sin_cos_f64(0.0);
    assert!(approx_eq(s0, 0.0, 1.0e-15));
    assert!(approx_eq(c0, 1.0, 1.0e-15));

    let (sp, cp) = sin_cos_f64(PI * 0.5);
    assert!(approx_eq(sp, 1.0, 1.0e-14));
    assert!(approx_eq(cp, 0.0, 1.0e-14));

    let (s1, c1) = sin_cos_f64(1.23);
    assert!(approx_eq(s1 * s1 + c1 * c1, 1.0, 1.0e-14));

    let lin = db_to_linear_f64(-6.0);
    assert!(approx_eq(linear_to_db_f64(lin), -6.0, 1.0e-12));
}

#[test]
fn test_config_validation_chinese_errors() {
    let e_sr = DcBlockerConfig::new(1_000.0, 10.0);
    assert_eq!(e_sr, Err(DcBlockerError::InvalidSampleRate));
    if let Err(err) = e_sr {
        assert!(err.message().contains("采样率"));
    }

    let e_fc = DcBlockerConfig::new(48_000.0, 0.2);
    assert_eq!(e_fc, Err(DcBlockerError::InvalidCutoffFrequency));
    if let Err(err) = e_fc {
        assert!(err.message().contains("截止频率"));
    }

    let e_hi = DcBlockerConfig::new(48_000.0, 20_000.0);
    assert_eq!(e_hi, Err(DcBlockerError::InvalidCutoffFrequency));

    let e_shelf = DcBlockerConfig::default().with_low_shelf_db(18.0);
    assert_eq!(e_shelf, Err(DcBlockerError::InvalidLowShelfGain));
    if let Err(err) = e_shelf {
        assert!(err.message().contains("搁架"));
    }

    let e_sm = DcBlockerConfig::default().with_smoothing_ms(-1.0);
    assert_eq!(e_sm, Err(DcBlockerError::InvalidSmoothingTime));
    if let Err(err) = e_sm {
        assert!(err.message().contains("平滑时间"));
    }
}

#[test]
fn test_pole_radius_sample_rate_adaptation() {
    let r_44k = compute_pole_radius(10.0, 44_100.0);
    let r_48k = compute_pole_radius(10.0, 48_000.0);
    let r_96k = compute_pole_radius(10.0, 96_000.0);
    let r_192k = compute_pole_radius(10.0, 192_000.0);

    assert!(r_44k < r_48k);
    assert!(r_48k < r_96k);
    assert!(r_96k < r_192k);
    assert!(r_192k < 1.0);

    let tc_44k = -1.0 / (44_100.0 * ln_f64(r_44k));
    let tc_48k = -1.0 / (48_000.0 * ln_f64(r_48k));
    let tc_96k = -1.0 / (96_000.0 * ln_f64(r_96k));
    let tc_192k = -1.0 / (192_000.0 * ln_f64(r_192k));

    let expected_tc = 1.0 / (TWO_PI * 10.0);
    assert!(approx_eq(tc_44k, expected_tc, 1.0e-6));
    assert!(approx_eq(tc_48k, expected_tc, 1.0e-6));
    assert!(approx_eq(tc_96k, expected_tc, 1.0e-6));
    assert!(approx_eq(tc_192k, expected_tc, 1.0e-6));
}

#[test]
fn test_dc_offset_removal_and_zero_stereo_drift() {
    let cfg = match DcBlockerConfig::new(48_000.0, 15.0) {
        Ok(c) => match c.with_smoothing_ms(0.0) {
            Ok(c2) => c2,
            Err(_) => {
                assert!(false);
                return;
            }
        },
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut filter = match DcBlockerStereo::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut last_l = 0.0;
    let mut last_r = 0.0;
    let mut i = 0;
    while i < 20_000 {
        let (yl, yr) = filter.process_sample_f64(0.35, 0.35);
        last_l = yl;
        last_r = yr;
        assert_eq!(yl.to_bits(), yr.to_bits());
        i += 1;
    }

    assert!(last_l.abs() < 1.0e-6);
    assert!(last_r.abs() < 1.0e-6);
    let tel = filter.telemetry();
    assert!(approx_eq(tel.estimated_dc_left, 0.35, 1.0e-3));
    assert_eq!(
        tel.estimated_dc_left.to_bits(),
        tel.estimated_dc_right.to_bits()
    );
    assert_eq!(tel.processed_frames, 20_000);
}

#[test]
fn test_audio_band_preservation_and_nyquist_unity() {
    let cfg = match DcBlockerConfig::new(48_000.0, 10.0) {
        Ok(c) => c.with_normalization(NormalizationMode::UnityNyquist),
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let filter = match DcBlockerStereo::new(cfg) {
        Ok(f) => f,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let dc_mag = match filter.magnitude_response_at(0.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let nyq_mag = match filter.magnitude_response_at(24_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mid_db = match filter.magnitude_db_at(1_000.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let sub_db = match filter.magnitude_db_at(2.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    assert!(approx_eq(dc_mag, 0.0, 1.0e-12));
    assert!(approx_eq(nyq_mag, 1.0, 1.0e-12));
    assert!(mid_db.abs() < 0.02);
    assert!(sub_db < -12.0);
}

#[test]
fn test_block_and_interleaved_processing_and_errors() {
    let mut filter = DcBlockerStereo::with_default_48k();
    let mut l = [0.25f32; 8];
    let mut r = [-0.25f32; 8];
    let mut short_r = [0.0f32; 4];

    assert_eq!(
        filter.process_block_f32(&mut l, &mut short_r),
        Err(DcBlockerError::ChannelLengthMismatch)
    );
    let processed = filter.process_block_f32(&mut l, &mut r);
    assert_eq!(processed, Ok(8));

    let mut odd = [0.1f32; 5];
    assert_eq!(
        filter.process_interleaved_f32(&mut odd),
        Err(DcBlockerError::OddInterleavedLength)
    );

    let mut bad = [0.0f32, f32::NAN];
    assert_eq!(
        filter.process_interleaved_f32(&mut bad),
        Err(DcBlockerError::NonFiniteInput)
    );

    let mut interleaved = [0.2f32, -0.2, 0.2, -0.2, 0.2, -0.2];
    assert_eq!(filter.process_interleaved_f32(&mut interleaved), Ok(3));
}

#[test]
fn test_bypass_and_shelf_and_runtime_reconfig() {
    let mut filter = DcBlockerStereo::with_default_48k();
    filter.set_bypass(true);
    assert!(filter.is_bypassed());
    let (yl, yr) = filter.process_sample_f64(0.42, -0.42);
    assert_eq!(yl, 0.42);
    assert_eq!(yr, -0.42);

    filter.set_bypass(false);
    assert!(filter.set_sample_rate_hz(96_000.0).is_ok());
    assert!(filter.set_cutoff_hz(20.0).is_ok());
    assert!(filter.set_low_shelf_db(3.0).is_ok());
    assert_eq!(filter.sample_rate_hz(), 96_000.0);
    assert_eq!(filter.cutoff_hz(), 20.0);
    assert_eq!(filter.low_shelf_db(), 3.0);

    let r_expected = compute_pole_radius(20.0, 96_000.0);
    assert!(approx_eq(filter.target_pole_radius(), r_expected, 1.0e-12));

    let mut i = 0;
    while i < 4096 {
        let _ = filter.process_sample_f64(0.0, 0.0);
        i += 1;
    }
    assert!(approx_eq(filter.pole_radius(), r_expected, 1.0e-6));

    filter.reset();
    let tel = filter.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert_eq!(tel.peak_out_left, 0.0);
    assert_eq!(tel.peak_out_right, 0.0);
}
