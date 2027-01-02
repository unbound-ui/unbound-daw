use super::*;

fn default_shaper() -> TriodeGridBiasWaveshaper {
    let params = match TriodeParams::default_for_sample_rate(48_000.0) {
        Ok(p) => p,
        Err(e) => {
            assert_eq!(e, TriodeError::InvalidSampleRate);
            return TriodeGridBiasWaveshaper {
                params: TriodeParams {
                    sample_rate_hz: 48_000.0,
                    model: TriodeModelKind::Ecc83Warm,
                    drive_db: 6.0,
                    grid_bias: -0.08,
                    asymmetry: 0.45,
                    grid_sag_amount: 0.35,
                    sag_attack_ms: 4.5,
                    sag_release_ms: 140.0,
                    b_plus_sag_depth: 0.22,
                    dc_block_hz: 12.0,
                    tone_hz: 18_000.0,
                    mix: 1.0,
                    output_trim_db: 0.0,
                    oversampling: OversamplingMode::X2,
                    bypass: false,
                },
                coeffs: CachedCoeffs::from_params(&TriodeParams {
                    sample_rate_hz: 48_000.0,
                    model: TriodeModelKind::Ecc83Warm,
                    drive_db: 6.0,
                    grid_bias: -0.08,
                    asymmetry: 0.45,
                    grid_sag_amount: 0.35,
                    sag_attack_ms: 4.5,
                    sag_release_ms: 140.0,
                    b_plus_sag_depth: 0.22,
                    dc_block_hz: 12.0,
                    tone_hz: 18_000.0,
                    mix: 1.0,
                    output_trim_db: 0.0,
                    oversampling: OversamplingMode::X2,
                    bypass: false,
                }),
                prev_input: 0.0,
                grid_sag_env: 0.0,
                b_plus_sag_env: 0.0,
                dc_state: 0.0,
                tone_state: 0.0,
                effective_bias: -0.08,
                last_output: 0.0,
                peak_in: 0.0,
                peak_out: 0.0,
                processed_frames: 0,
                nan_sanitized_count: 0,
            };
        }
    };
    match TriodeGridBiasWaveshaper::new(params) {
        Ok(s) => s,
        Err(_) => unreachable_fallback_shaper(),
    }
}

fn unreachable_fallback_shaper() -> TriodeGridBiasWaveshaper {
    let fallback = TriodeParams {
        sample_rate_hz: 48_000.0,
        model: TriodeModelKind::Ecc83Warm,
        drive_db: 0.0,
        grid_bias: 0.0,
        asymmetry: 0.0,
        grid_sag_amount: 0.0,
        sag_attack_ms: 5.0,
        sag_release_ms: 100.0,
        b_plus_sag_depth: 0.0,
        dc_block_hz: 10.0,
        tone_hz: 16_000.0,
        mix: 1.0,
        output_trim_db: 0.0,
        oversampling: OversamplingMode::Off,
        bypass: false,
    };
    let coeffs = CachedCoeffs::from_params(&fallback);
    TriodeGridBiasWaveshaper {
        params: fallback,
        coeffs,
        prev_input: 0.0,
        grid_sag_env: 0.0,
        b_plus_sag_env: 0.0,
        dc_state: 0.0,
        tone_state: 0.0,
        effective_bias: 0.0,
        last_output: 0.0,
        peak_in: 0.0,
        peak_out: 0.0,
        processed_frames: 0,
        nan_sanitized_count: 0,
    }
}

#[test]
fn validation_rejects_out_of_range_params_with_zh_messages() {
    let sr_err = TriodeParams::default_for_sample_rate(1_000.0);
    assert_eq!(sr_err, Err(TriodeError::InvalidSampleRate));
    assert!(
        TriodeError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut params = match TriodeParams::default_for_sample_rate(48_000.0) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    params.drive_db = 99.0;
    assert_eq!(params.validate(), Err(TriodeError::InvalidDrive));

    params.drive_db = 6.0;
    params.grid_bias = 1.5;
    assert_eq!(params.validate(), Err(TriodeError::InvalidBias));

    params.grid_bias = -0.1;
    params.asymmetry = -0.2;
    assert_eq!(params.validate(), Err(TriodeError::InvalidAsymmetry));

    params.asymmetry = 0.5;
    params.grid_sag_amount = f32::NAN;
    assert_eq!(params.validate(), Err(TriodeError::InvalidSagAmount));

    params.grid_sag_amount = 0.3;
    params.sag_attack_ms = 0.01;
    assert_eq!(params.validate(), Err(TriodeError::InvalidSagTiming));

    params.sag_attack_ms = 5.0;
    params.dc_block_hz = 250.0;
    assert_eq!(params.validate(), Err(TriodeError::InvalidDcBlockFreq));

    params.dc_block_hz = 12.0;
    params.tone_hz = 30_000.0;
    assert_eq!(params.validate(), Err(TriodeError::InvalidToneFreq));

    params.tone_hz = 16_000.0;
    params.mix = 1.2;
    assert_eq!(params.validate(), Err(TriodeError::InvalidMix));

    params.mix = 0.8;
    params.output_trim_db = -50.0;
    assert_eq!(params.validate(), Err(TriodeError::InvalidOutputTrim));
}

#[test]
fn asymmetric_curve_produces_distinct_pos_neg_magnitudes() {
    let profile = TriodeModelKind::Ecc83Warm.curve_profile();
    let pos = triode_transfer(0.6, 0.8, profile);
    let neg = triode_transfer(-0.6, 0.8, profile);
    assert!(pos > 0.0);
    assert!(neg < 0.0);
    assert!(abs_f32(pos + neg) > 0.05);
}

#[test]
fn dynamic_grid_sag_shifts_bias_negative_under_heavy_drive() {
    let params = match TriodeParams::from_model(48_000.0, TriodeModelKind::TriodePushed) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut shaper = match TriodeGridBiasWaveshaper::new(params) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let initial_bias = shaper.telemetry().effective_bias;
    for _ in 0..512 {
        let _ = shaper.process_sample(0.85);
    }
    let after_drive = shaper.telemetry();
    assert!(after_drive.grid_sag_env > 0.1);
    assert!(after_drive.b_plus_sag_env > 0.1);
    assert!(after_drive.effective_bias < initial_bias);

    for _ in 0..48_000 {
        let _ = shaper.process_sample(0.0);
    }
    let after_release = shaper.telemetry();
    assert!(after_release.grid_sag_env < after_drive.grid_sag_env);
    assert!(after_release.b_plus_sag_env < after_drive.b_plus_sag_env);
}

#[test]
fn dc_blocker_attenuates_steady_state_offset() {
    let mut params = match TriodeParams::default_for_sample_rate(48_000.0) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    params.grid_bias = 0.35;
    params.asymmetry = 0.85;
    params.dc_block_hz = 25.0;
    params.oversampling = OversamplingMode::Off;
    let mut shaper = match TriodeGridBiasWaveshaper::new(params) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut last = 0.0;
    for _ in 0..16_000 {
        last = shaper.process_sample(0.4);
    }
    assert!(abs_f32(last) < 0.02);
}

#[test]
fn bypass_and_mix_zero_preserve_input_signal() {
    let mut shaper = default_shaper();
    let mut params = *shaper.params();
    params.bypass = true;
    assert!(shaper.set_params(params).is_ok());
    let samples = [0.0, 0.25, -0.5, 0.75];
    let mut out = [0.0; 4];
    assert_eq!(shaper.process_block(&samples, &mut out), Ok(4));
    assert_eq!(out, samples);

    shaper.reset();
    params.bypass = false;
    params.mix = 0.0;
    assert!(shaper.set_params(params).is_ok());
    assert_eq!(shaper.process_block(&samples, &mut out), Ok(4));
    for i in 0..samples.len() {
        assert!(abs_f32(out[i] - samples[i]) < 1e-6);
    }
}

#[test]
fn non_finite_inputs_are_sanitized_and_counted() {
    let mut shaper = default_shaper();
    let inputs = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.2];
    let mut outputs = [0.0; 4];
    assert_eq!(shaper.process_block(&inputs, &mut outputs), Ok(4));
    for y in outputs {
        assert!(y.is_finite());
    }
    assert_eq!(shaper.telemetry().nan_sanitized_count, 3);
}

#[test]
fn block_length_mismatch_returns_error() {
    let mut shaper = default_shaper();
    let input = [0.1, 0.2, 0.3];
    let mut output = [0.0; 2];
    assert_eq!(
        shaper.process_block(&input, &mut output),
        Err(TriodeError::InvalidFrameLength)
    );
}

#[test]
fn stereo_linked_sag_matches_envelopes_across_channels() {
    let params = match TriodeParams::from_model(48_000.0, TriodeModelKind::SixSn7Fat) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut stereo = match StereoTriodeGridBiasWaveshaper::new(params, true) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let left_in = [0.9; 256];
    let right_in = [0.0; 256];
    let mut left_out = [0.0; 256];
    let mut right_out = [0.0; 256];
    assert_eq!(
        stereo.process_stereo_blocks(&left_in, &right_in, &mut left_out, &mut right_out),
        Ok(256)
    );
    let (tl, tr) = stereo.telemetry();
    assert!(abs_f32(tl.grid_sag_env - tr.grid_sag_env) < 1e-6);
    assert!(abs_f32(tl.b_plus_sag_env - tr.b_plus_sag_env) < 1e-6);
    assert!(tl.grid_sag_env > 0.05);
}

#[test]
fn in_place_processing_matches_out_of_place() {
    let mut a = default_shaper();
    let mut b = default_shaper();
    let input = [0.05, 0.3, 0.65, -0.4, -0.8, 0.2, 0.0, -0.1];
    let mut out_a = [0.0; 8];
    let mut buf_b = input;
    assert_eq!(a.process_block(&input, &mut out_a), Ok(8));
    b.process_block_in_place(&mut buf_b);
    for i in 0..input.len() {
        assert!(abs_f32(out_a[i] - buf_b[i]) < 1e-7);
    }
}

#[test]
fn pure_core_math_helpers_are_accurate() {
    assert!(abs_f32(exp_f32(0.0) - 1.0) < 1e-5);
    assert!(abs_f32(exp_f32(1.0) - 2.718_281_7) < 1e-3);
    assert!(abs_f32(tanh_f32(0.0)) < 1e-5);
    assert!(abs_f32(tanh_f32(10.0) - 1.0) < 1e-5);
    assert!(abs_f32(tanh_f32(-10.0) + 1.0) < 1e-5);
    assert!(abs_f32(db_to_linear(0.0) - 1.0) < 1e-5);
    assert!(abs_f32(db_to_linear(20.0) - 10.0) < 0.05);
    assert!(abs_f32(db_to_linear(-20.0) - 0.1) < 1e-3);
}

#[test]
fn oversampling_mode_updates_effective_sample_rate() {
    let mut shaper = default_shaper();
    assert_eq!(shaper.effective_sample_rate_hz(), 96_000.0);
    let mut params = *shaper.params();
    params.oversampling = OversamplingMode::Off;
    assert!(shaper.set_params(params).is_ok());
    assert_eq!(shaper.effective_sample_rate_hz(), 48_000.0);
}
