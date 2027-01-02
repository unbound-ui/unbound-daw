use super::*;

#[test]
fn rejects_invalid_parameters_with_chinese_messages() {
    let bad_sr = ShelfParams::new(ShelfKind::High, 4000.0, 1000.0, 6.0, 0.707);
    let err = design_orfanidis_shelf(&bad_sr).err();
    assert_eq!(err, Some(ShelfError::InvalidSampleRate));
    assert!(ShelfError::InvalidSampleRate.message().contains("采样率"));

    let bad_freq = ShelfParams::new(ShelfKind::High, 48_000.0, 24_000.0, 6.0, 0.707);
    assert_eq!(
        design_orfanidis_shelf(&bad_freq).err(),
        Some(ShelfError::InvalidFrequency)
    );
    assert!(ShelfError::InvalidFrequency.message().contains("频率"));

    let bad_gain = ShelfParams::new(ShelfKind::Low, 48_000.0, 200.0, 30.0, 0.707);
    assert_eq!(
        design_orfanidis_shelf(&bad_gain).err(),
        Some(ShelfError::InvalidGainDb)
    );
    assert!(ShelfError::InvalidGainDb.message().contains("增益"));

    let bad_q = ShelfParams::new(ShelfKind::Low, 48_000.0, 200.0, 6.0, 0.05);
    assert_eq!(
        design_orfanidis_shelf(&bad_q).err(),
        Some(ShelfError::InvalidQ)
    );
    assert!(ShelfError::InvalidQ.message().contains("品质因数"));

    let bad_nyq = ShelfParams::new(ShelfKind::High, 48_000.0, 16_000.0, 6.0, 0.707)
        .with_nyquist_mode(NyquistMode::ManualGainDb(-40.0));
    assert_eq!(
        design_orfanidis_shelf(&bad_nyq).err(),
        Some(ShelfError::InvalidNyquistGainDb)
    );
    assert!(
        ShelfError::InvalidNyquistGainDb
            .message()
            .contains("奈奎斯特")
    );
}

#[test]
fn zero_gain_returns_exact_bypass() {
    let low = ShelfParams::new(ShelfKind::Low, 48_000.0, 500.0, 0.0, 0.707);
    let high = ShelfParams::new(ShelfKind::High, 48_000.0, 12_000.0, 0.0, 0.707);
    assert_eq!(design_orfanidis_shelf(&low), Ok(BiquadCoeffs::bypass()));
    assert_eq!(design_orfanidis_shelf(&high), Ok(BiquadCoeffs::bypass()));
}

#[test]
fn high_shelf_de_cramping_matches_dc_cutoff_and_nyquist() {
    let params = ShelfParams::new(ShelfKind::High, 48_000.0, 16_000.0, 6.0, 0.70710678);
    let report = design_orfanidis_shelf_with_report(&params);
    assert!(report.is_ok());
    let report = match report {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(report.coeffs.is_stable());
    assert!(abs_f64(report.digital_dc_gain_db - report.analog_dc_gain_db) < 1.0e-6);
    assert!(abs_f64(report.cutoff_error_db) < 1.0e-4);
    assert!(abs_f64(report.nyquist_error_db) < 1.0e-6);

    let cramped = match design_cramped_bilinear_shelf(&params) {
        Ok(c) => c,
        Err(_) => return,
    };
    let cramped_nyq_err =
        abs_f64(lin_to_db(cramped.nyquist_gain()) - report.analog_nyquist_gain_db);
    assert!(cramped_nyq_err > 0.25);
    assert!(abs_f64(report.nyquist_error_db) < cramped_nyq_err);
}

#[test]
fn low_shelf_boost_and_cut_match_anchor_points() {
    let gains = [-12.0, -6.0, 6.0, 12.0];
    let mut i = 0;
    while i < gains.len() {
        let params = ShelfParams::new(ShelfKind::Low, 48_000.0, 300.0, gains[i], 0.70710678);
        let report = match design_orfanidis_shelf_with_report(&params) {
            Ok(r) => r,
            Err(_) => return,
        };
        assert!(report.coeffs.is_stable());
        assert!(abs_f64(report.digital_dc_gain_db - gains[i]) < 1.0e-6);
        assert!(abs_f64(report.cutoff_error_db) < 1.0e-3);
        assert!(abs_f64(report.nyquist_error_db) < 1.0e-6);
        i += 1;
    }
}

#[test]
fn stability_holds_across_extreme_grid() {
    let rates = [44_100.0, 48_000.0, 96_000.0];
    let freqs = [25.0, 400.0, 4_000.0, 18_000.0];
    let gains = [-18.0, -3.0, 3.0, 18.0];
    let qs = [0.25, 0.707, 2.5];
    let kinds = [ShelfKind::Low, ShelfKind::High];

    for &sr in &rates {
        for &f0 in &freqs {
            if f0 >= sr * 0.49 {
                continue;
            }
            for &g in &gains {
                for &q in &qs {
                    for &kind in &kinds {
                        let p = ShelfParams::new(kind, sr, f0, g, q);
                        let c = match design_orfanidis_shelf(&p) {
                            Ok(v) => v,
                            Err(_) => {
                                assert!(false);
                                return;
                            }
                        };
                        assert!(c.is_stable());
                    }
                }
            }
        }
    }
}

#[test]
fn manual_nyquist_gain_override_is_exact() {
    let params = ShelfParams::new(ShelfKind::High, 48_000.0, 14_000.0, 9.0, 0.707)
        .with_nyquist_mode(NyquistMode::ManualGainDb(3.5));
    let coeffs = match design_orfanidis_shelf(&params) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!(coeffs.is_stable());
    assert!(abs_f64(lin_to_db(coeffs.nyquist_gain()) - 3.5) < 1.0e-6);
    assert!(abs_f64(lin_to_db(coeffs.dc_gain())) < 1.0e-6);
}

#[test]
fn stereo_processing_and_buffer_validation() {
    let params = ShelfParams::new(ShelfKind::High, 48_000.0, 12_000.0, 6.0, 0.707);
    let mut filter = match OrfanidisShelfFilter::new(params) {
        Ok(f) => f,
        Err(_) => return,
    };
    let in_l = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let in_r = [0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let mut out_l = [0.0; 8];
    let mut out_r = [0.0; 8];
    assert_eq!(
        filter.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Ok(())
    );
    assert!(abs_f64(out_l[0] - 2.0 * out_r[0]) < 1.0e-12);
    assert!(out_l[0] > 1.0);

    let mut short_out = [0.0; 4];
    assert_eq!(
        filter.process_mono_block(&in_l, &mut short_out),
        Err(ShelfError::BufferLengthMismatch)
    );
}
