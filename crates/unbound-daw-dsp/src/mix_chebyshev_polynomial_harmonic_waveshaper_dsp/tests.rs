use super::*;

#[test]
fn chebyshev_polynomial_values_match_trig_identity() {
    let angles = [0.0, 0.3, 0.7, 1.2, 2.0, 2.8];
    for &theta in &angles {
        let x = cos_approx(theta);
        let mut order = 0;
        while order <= 8 {
            let poly = eval_chebyshev_t(order, x);
            let trig = cos_approx((order as f64) * theta);
            assert!((poly - trig).abs() < 1.0e-9);
            order += 1;
        }
    }
}

#[test]
fn clenshaw_series_matches_direct_sum() {
    let weights = [
        0.7, -0.35, 0.25, 0.15, -0.1, 0.08, 0.05, -0.04, 0.03, 0.02, -0.01, 0.01,
    ];
    let xs = [-0.95, -0.5, -0.1, 0.0, 0.25, 0.65, 0.99];
    for &x in &xs {
        let clenshaw = eval_chebyshev_series(&weights, x);
        let mut direct = 0.0;
        let mut idx = 0;
        while idx < MAX_HARMONIC_ORDER {
            direct += weights[idx] * eval_chebyshev_t(idx + 1, x);
            idx += 1;
        }
        assert!((clenshaw - direct).abs() < 1.0e-11);
    }
}

#[test]
fn antiderivative_numerical_derivative_matches_series() {
    let weights = [
        0.8, 0.3, -0.2, 0.15, 0.1, -0.05, 0.03, 0.0, 0.0, 0.0, 0.0, 0.0,
    ];
    let h = 1.0e-6;
    let xs = [-0.8, -0.35, 0.0, 0.4, 0.75];
    for &x in &xs {
        let ad_plus = eval_chebyshev_antiderivative_series(&weights, x + h);
        let ad_minus = eval_chebyshev_antiderivative_series(&weights, x - h);
        let num_deriv = (ad_plus - ad_minus) / (2.0 * h);
        let exact = eval_chebyshev_series(&weights, x);
        assert!((num_deriv - exact).abs() < 1.0e-7);
    }
}

#[test]
fn single_harmonic_t3_produces_pure_third_harmonic() {
    let mut weights = [0.0; MAX_HARMONIC_ORDER];
    weights[2] = 1.0;
    let params = ChebyshevParams {
        sample_rate: 48000.0,
        drive_db: 0.0,
        output_trim_db: 0.0,
        mix: 1.0,
        harmonic_weights: weights,
        dc_block_enabled: false,
        dc_block_cutoff_hz: 15.0,
        smoothing_ms: 0.0,
        input_clip_mode: InputClipMode::HardClamp,
        normalization_mode: NormalizationMode::SumOfAbs,
        anti_alias_mode: AntiAliasMode::Direct,
        channel_mode: ChannelMode::StereoLinked,
        remove_even_dc_bias: true,
    };
    let mut shaper = match ChebyshevWaveshaper::new(params) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let n = 128;
    let mut fund_acc = 0.0;
    let mut h3_acc = 0.0;
    let mut i = 0;
    while i < n {
        let phase = 2.0 * PI * (i as f64) / (n as f64);
        let input = cos_approx(phase);
        let output = shaper.process_sample_mono(input);
        fund_acc += output * cos_approx(phase);
        h3_acc += output * cos_approx(3.0 * phase);
        i += 1;
    }
    let fund_mag = (2.0 * fund_acc / (n as f64)).abs();
    let h3_mag = (2.0 * h3_acc / (n as f64)).abs();
    assert!(fund_mag < 1.0e-9);
    assert!((h3_mag - 1.0).abs() < 1.0e-9);
}

#[test]
fn even_dc_bias_removal_centers_zero_input() {
    let mut weights = [0.0; MAX_HARMONIC_ORDER];
    weights[1] = 1.0;
    let raw_bias = compute_dc_bias_at_zero(&weights);
    assert!((raw_bias + 1.0).abs() < 1.0e-12);

    let params = ChebyshevParams {
        harmonic_weights: weights,
        dc_block_enabled: false,
        smoothing_ms: 0.0,
        input_clip_mode: InputClipMode::HardClamp,
        normalization_mode: NormalizationMode::None,
        anti_alias_mode: AntiAliasMode::Direct,
        remove_even_dc_bias: true,
        ..ChebyshevParams::default()
    };
    let mut shaper = match ChebyshevWaveshaper::new(params) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(shaper.process_sample_mono(0.0).abs() < 1.0e-12);
    assert!(shaper.evaluate_transfer_curve(0.0).abs() < 1.0e-12);
}

#[test]
fn validation_rejects_invalid_parameters_with_chinese_messages() {
    let mut p = ChebyshevParams::default();
    p.sample_rate = 100.0;
    assert_eq!(
        ChebyshevWaveshaper::new(p).err(),
        Some(ChebyshevError::InvalidSampleRate)
    );
    assert!(!ChebyshevError::InvalidSampleRate.as_str().is_ascii());

    let mut p = ChebyshevParams::default();
    p.drive_db = 99.0;
    assert_eq!(p.validate(), Err(ChebyshevError::InvalidDriveDb));

    let mut p = ChebyshevParams::default();
    p.output_trim_db = -99.0;
    assert_eq!(p.validate(), Err(ChebyshevError::InvalidOutputTrimDb));

    let mut p = ChebyshevParams::default();
    p.mix = 1.5;
    assert_eq!(p.validate(), Err(ChebyshevError::InvalidMix));

    let mut p = ChebyshevParams::default();
    assert_eq!(
        p.set_harmonic_weight(0, 0.5),
        Err(ChebyshevError::InvalidHarmonicOrder)
    );
    assert_eq!(
        p.set_harmonic_weight(13, 0.5),
        Err(ChebyshevError::InvalidHarmonicOrder)
    );
    assert_eq!(
        p.set_harmonic_weight(2, 2.0),
        Err(ChebyshevError::InvalidHarmonicWeight)
    );

    let mut p = ChebyshevParams::default();
    p.dc_block_cutoff_hz = p.sample_rate * 0.5;
    assert_eq!(p.validate(), Err(ChebyshevError::InvalidDcCutoffHz));

    let mut p = ChebyshevParams::default();
    p.smoothing_ms = -1.0;
    assert_eq!(p.validate(), Err(ChebyshevError::InvalidSmoothingMs));
}

#[test]
fn presets_balance_and_tilt_produce_valid_reports() {
    let mut p = match ChebyshevParams::from_preset(HarmonicPreset::WarmTube, 48000.0) {
        Ok(val) => val,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(p.apply_even_odd_balance(-0.5).is_ok());
    assert!(p.apply_spectral_tilt(-3.0).is_ok());
    assert!(p.validate().is_ok());

    let shaper = match ChebyshevWaveshaper::new(p) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let report = shaper.analyze_harmonics();
    assert!(report.total_harmonic_distortion_ratio > 0.0);
    assert!(report.thd_db.is_finite());
    assert!(report.normalization_scale > 0.0);
}

#[test]
fn stereo_mid_side_and_f32_blocks_process_cleanly() {
    let mut p = match ChebyshevParams::from_preset(HarmonicPreset::TapeSaturation, 48000.0) {
        Ok(val) => val,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    p.channel_mode = ChannelMode::MidSide;
    p.anti_alias_mode = AntiAliasMode::AdaaFirstOrder;
    let mut shaper = match ChebyshevWaveshaper::new(p) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut left = [0.1f64, 0.3, -0.2, 0.5, -0.4, 0.25, 0.0, -0.15];
    let mut right = [0.1f64, -0.3, -0.2, 0.1, 0.4, -0.25, 0.0, 0.15];
    assert!(shaper.process_block_stereo(&mut left, &mut right).is_ok());
    let mut i = 0;
    while i < left.len() {
        assert!(left[i].is_finite());
        assert!(right[i].is_finite());
        i += 1;
    }

    let mut short_right = [0.0f64; 4];
    assert_eq!(
        shaper.process_block_stereo(&mut left, &mut short_right),
        Err(ChebyshevError::BufferLengthMismatch)
    );

    shaper.reset();
    let mut left32 = [0.2f32, -0.2, 0.4, -0.4];
    let mut right32 = [0.2f32, -0.2, 0.4, -0.4];
    assert!(
        shaper
            .process_block_stereo_f32(&mut left32, &mut right32)
            .is_ok()
    );
    let mut j = 0;
    while j < left32.len() {
        assert!((left32[j] - right32[j]).abs() < 1.0e-6);
        j += 1;
    }
}

#[test]
fn non_finite_input_block_returns_error() {
    let mut shaper = match ChebyshevWaveshaper::new(ChebyshevParams::default()) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut buf = [0.0, 0.2, f64::NAN, 0.1];
    assert_eq!(
        shaper.process_block_mono(&mut buf),
        Err(ChebyshevError::NonFiniteSample)
    );
    let mut buf32 = [0.0f32, f32::INFINITY];
    assert_eq!(
        shaper.process_block_mono_f32(&mut buf32),
        Err(ChebyshevError::NonFiniteSample)
    );
}
