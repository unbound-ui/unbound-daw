use super::*;

fn close(a: f64, b: f64, tol: f64) -> bool {
    abs_f64(a - b) <= tol
}

#[test]
fn bypass_zero_db_is_bit_exact_unity() {
    let params = ShelfParams {
        mode: ShelfMode::LowShelf,
        sample_rate: 48_000.0,
        freq_hz: 200.0,
        gain_db: 0.0,
        slope_s: 1.0,
    };
    let mut filter = match StereoShelvingBiquad::new(params) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(filter.is_bypassed());
    let mut left = [0.0f32, 0.25, -0.5, 0.75, -0.125];
    let mut right = [-0.25f32, 0.5, -0.75, 0.125, 0.0];
    let target_l = left;
    let target_r = right;
    assert!(filter.process_stereo_f32(&mut left, &mut right).is_ok());
    assert_eq!(left, target_l);
    assert_eq!(right, target_r);
}

#[test]
fn low_shelf_boost_and_cut_match_dc_and_nyquist_targets() {
    let sr = 48_000.0;
    let gain_db = 6.0;
    let target_linear = pow10_f64(gain_db / 20.0);
    let params = ShelfParams {
        mode: ShelfMode::LowShelf,
        sample_rate: sr,
        freq_hz: 250.0,
        gain_db,
        slope_s: 1.0,
    };
    let coeffs = match BiquadCoeffs::from_params(params) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(coeffs.is_stable());
    let dc_mag = match coeffs.magnitude_at(0.0, sr) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let nyq_mag = match coeffs.magnitude_at(sr * 0.5, sr) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(close(dc_mag, target_linear, 1.0e-6));
    assert!(close(nyq_mag, 1.0, 1.0e-6));
}

#[test]
fn high_shelf_boost_matches_dc_and_nyquist_targets() {
    let sr = 48_000.0;
    let gain_db = -9.0;
    let target_linear = pow10_f64(gain_db / 20.0);
    let params = ShelfParams {
        mode: ShelfMode::HighShelf,
        sample_rate: sr,
        freq_hz: 4_000.0,
        gain_db,
        slope_s: 0.85,
    };
    let coeffs = match BiquadCoeffs::from_params(params) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(coeffs.is_stable());
    let dc_mag = match coeffs.magnitude_at(0.0, sr) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let nyq_mag = match coeffs.magnitude_at(sr * 0.5, sr) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(close(dc_mag, 1.0, 1.0e-6));
    assert!(close(nyq_mag, target_linear, 1.0e-6));
}

#[test]
fn slope_s_changes_transition_steepness() {
    let sr = 48_000.0;
    let gentle = ShelfParams {
        mode: ShelfMode::LowShelf,
        sample_rate: sr,
        freq_hz: 500.0,
        gain_db: 12.0,
        slope_s: 0.5,
    };
    let steep = ShelfParams {
        mode: ShelfMode::LowShelf,
        sample_rate: sr,
        freq_hz: 500.0,
        gain_db: 12.0,
        slope_s: 1.0,
    };
    let c_gentle = match BiquadCoeffs::from_params(gentle) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let c_steep = match BiquadCoeffs::from_params(steep) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let m_gentle_low = match c_gentle.magnitude_at(250.0, sr) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let m_steep_low = match c_steep.magnitude_at(250.0, sr) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(m_steep_low > m_gentle_low);
}

#[test]
fn stereo_processing_preserves_channel_independence() {
    let params = ShelfParams {
        mode: ShelfMode::HighShelf,
        sample_rate: 44_100.0,
        freq_hz: 3_000.0,
        gain_db: 6.0,
        slope_s: 1.0,
    };
    let mut filter = match StereoShelvingBiquad::new(params) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut left = [1.0f64, 0.0, 0.0, 0.0, 0.0];
    let mut right = [0.0f64, 0.0, 0.0, 0.0, 0.0];
    assert!(filter.process_stereo_f64(&mut left, &mut right).is_ok());
    assert!(abs_f64(left[0]) > 0.0);
    for sample in right {
        assert!(close(sample, 0.0, 1.0e-12));
    }
    filter.reset();
    let (l0, r0) = filter.process_sample(1.0, -1.0);
    assert!(close(l0, -r0, 1.0e-12));
}

#[test]
fn invalid_parameters_return_chinese_errors() {
    let bad_sr = ShelfParams {
        mode: ShelfMode::LowShelf,
        sample_rate: 100.0,
        freq_hz: 20.0,
        gain_db: 3.0,
        slope_s: 1.0,
    };
    let err_sr = match StereoShelvingBiquad::new(bad_sr) {
        Ok(_) => {
            assert!(false);
            return;
        }
        Err(e) => format!("{e}"),
    };
    assert!(err_sr.contains("采样率"));

    let bad_freq = ShelfParams {
        mode: ShelfMode::LowShelf,
        sample_rate: 48_000.0,
        freq_hz: 25_000.0,
        gain_db: 3.0,
        slope_s: 1.0,
    };
    let err_freq = match StereoShelvingBiquad::new(bad_freq) {
        Ok(_) => {
            assert!(false);
            return;
        }
        Err(e) => format!("{e}"),
    };
    assert!(err_freq.contains("截止频率"));

    let bad_slope = ShelfParams {
        mode: ShelfMode::HighShelf,
        sample_rate: 48_000.0,
        freq_hz: 2_000.0,
        gain_db: 12.0,
        slope_s: 6.0,
    };
    let err_slope = match StereoShelvingBiquad::new(bad_slope) {
        Ok(_) => {
            assert!(false);
            return;
        }
        Err(e) => format!("{e}"),
    };
    assert!(err_slope.contains("斜率"));
}

#[test]
fn buffer_length_mismatch_returns_error() {
    let params = ShelfParams {
        mode: ShelfMode::LowShelf,
        sample_rate: 48_000.0,
        freq_hz: 120.0,
        gain_db: 4.0,
        slope_s: 1.0,
    };
    let mut filter = match StereoShelvingBiquad::new(params) {
        Ok(f) => f,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut left = [0.1f32, 0.2, 0.3];
    let mut right = [0.1f32, 0.2];
    let err = match filter.process_stereo_f32(&mut left, &mut right) {
        Ok(_) => {
            assert!(false);
            return;
        }
        Err(e) => format!("{e}"),
    };
    assert!(err.contains("立体声缓冲区长度不一致"));
}
