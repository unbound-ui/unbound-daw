use super::{FoldbackDriveConfig, FoldbackDriveDsp, FoldbackDriveError};

fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
    let diff = a - b;
    let abs = if diff < 0.0 { -diff } else { diff };
    abs <= eps
}

#[test]
fn config_validation_rejects_invalid_params() {
    let bad_sr = FoldbackDriveConfig {
        sample_rate_hz: 1_000.0,
        ..FoldbackDriveConfig::default()
    };
    assert_eq!(
        bad_sr.validate(),
        Err(FoldbackDriveError::InvalidSampleRate)
    );

    let bad_drive = FoldbackDriveConfig {
        drive_linear: f32::NAN,
        ..FoldbackDriveConfig::default()
    };
    assert_eq!(bad_drive.validate(), Err(FoldbackDriveError::InvalidDrive));

    let bad_threshold = FoldbackDriveConfig {
        threshold: 0.001,
        ..FoldbackDriveConfig::default()
    };
    assert_eq!(
        bad_threshold.validate(),
        Err(FoldbackDriveError::InvalidThreshold)
    );

    let bad_mix = FoldbackDriveConfig {
        wet_mix: 1.5,
        ..FoldbackDriveConfig::default()
    };
    assert_eq!(bad_mix.validate(), Err(FoldbackDriveError::InvalidMix));

    let bad_trim = FoldbackDriveConfig {
        output_trim_linear: -0.1,
        ..FoldbackDriveConfig::default()
    };
    assert_eq!(
        bad_trim.validate(),
        Err(FoldbackDriveError::InvalidOutputTrim)
    );

    let bad_smooth = FoldbackDriveConfig {
        smoothing_ms: 500.0,
        ..FoldbackDriveConfig::default()
    };
    assert_eq!(
        bad_smooth.validate(),
        Err(FoldbackDriveError::InvalidSmoothingMs)
    );

    let bad_folds = FoldbackDriveConfig {
        max_folds: 0,
        ..FoldbackDriveConfig::default()
    };
    assert_eq!(
        bad_folds.validate(),
        Err(FoldbackDriveError::InvalidFoldLimit)
    );
}

#[test]
fn error_messages_are_non_empty_simplified_chinese() {
    let errors = [
        FoldbackDriveError::InvalidSampleRate,
        FoldbackDriveError::InvalidDrive,
        FoldbackDriveError::InvalidThreshold,
        FoldbackDriveError::InvalidMix,
        FoldbackDriveError::InvalidOutputTrim,
        FoldbackDriveError::InvalidSmoothingMs,
        FoldbackDriveError::InvalidFoldLimit,
        FoldbackDriveError::MismatchedChannelBuffers,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn foldback_is_linear_inside_threshold_and_odd_symmetric_outside() {
    let threshold = 0.5;
    let (y_in, f_in) = FoldbackDriveDsp::fold_sample(0.25, threshold, 16);
    assert!(approx_eq(y_in, 0.25, 1.0e-6));
    assert_eq!(f_in, 0);

    let (y_pos, f_pos) = FoldbackDriveDsp::fold_sample(0.8, threshold, 16);
    let (y_neg, f_neg) = FoldbackDriveDsp::fold_sample(-0.8, threshold, 16);
    assert!(approx_eq(y_pos, 0.2, 1.0e-6));
    assert!(approx_eq(y_neg, -0.2, 1.0e-6));
    assert_eq!(f_pos, 1);
    assert_eq!(f_neg, 1);

    let (y_multi_pos, f_multi_pos) = FoldbackDriveDsp::fold_sample(1.75, threshold, 16);
    let (y_multi_neg, f_multi_neg) = FoldbackDriveDsp::fold_sample(-1.75, threshold, 16);
    assert!(approx_eq(y_multi_pos, -0.25, 1.0e-6));
    assert!(approx_eq(y_multi_neg, 0.25, 1.0e-6));
    assert_eq!(f_multi_pos, 2);
    assert_eq!(f_multi_neg, 2);
}

#[test]
fn fold_limit_clamps_extreme_input_and_tracks_telemetry() {
    let cfg = FoldbackDriveConfig {
        drive_linear: 10.0,
        threshold: 0.25,
        wet_mix: 1.0,
        smoothing_ms: 0.0,
        max_folds: 2,
        ..FoldbackDriveConfig::default()
    };
    let created = FoldbackDriveDsp::new(cfg);
    assert!(created.is_ok());
    if let Ok(mut dsp) = created {
        let out = dsp.process_sample(1.0);
        assert!(out.is_finite());
        assert!(out >= -0.25 && out <= 0.25);
        let tel = dsp.telemetry();
        assert_eq!(tel.processed_samples, 1);
        assert_eq!(tel.last_folds, 2);
        assert_eq!(tel.max_folds_hit, 2);
        assert_eq!(tel.clamped_samples, 1);
    }
}

#[test]
fn wet_dry_mix_and_bypass_behave_accurately() {
    let dry_cfg = FoldbackDriveConfig {
        drive_linear: 4.0,
        threshold: 0.3,
        wet_mix: 0.0,
        output_trim_linear: 0.5,
        smoothing_ms: 0.0,
        ..FoldbackDriveConfig::default()
    };
    let created = FoldbackDriveDsp::new(dry_cfg);
    assert!(created.is_ok());
    if let Ok(mut dsp) = created {
        assert!(approx_eq(dsp.process_sample(0.6), 0.6, 1.0e-6));

        let set_mix_res = dsp.set_wet_mix(0.5);
        assert!(set_mix_res.is_ok());
        let set_trim_res = dsp.set_output_trim_linear(1.0);
        assert!(set_trim_res.is_ok());
        let (folded, _) = FoldbackDriveDsp::fold_sample(0.6 * 4.0, 0.3, 16);
        let expected = 0.6 * 0.5 + folded * 0.5;
        assert!(approx_eq(dsp.process_sample(0.6), expected, 1.0e-6));

        dsp.set_bypassed(true);
        assert!(approx_eq(dsp.process_sample(-0.75), -0.75, 1.0e-6));
        assert_eq!(dsp.telemetry().last_folds, 0);
    }
}

#[test]
fn smoothing_ramps_without_stepping() {
    let cfg = FoldbackDriveConfig {
        sample_rate_hz: 48_000.0,
        drive_linear: 1.0,
        threshold: 0.5,
        wet_mix: 0.0,
        smoothing_ms: 10.0,
        ..FoldbackDriveConfig::default()
    };
    let created = FoldbackDriveDsp::new(cfg);
    assert!(created.is_ok());
    if let Ok(mut dsp) = created {
        let res = dsp.set_wet_mix(1.0);
        assert!(res.is_ok());
        let first = dsp.process_sample(0.8);
        assert!(first > 0.2 && first < 0.8);
        let mut last = first;
        for _ in 0..4_000 {
            last = dsp.process_sample(0.8);
        }
        assert!(approx_eq(last, 0.2, 1.0e-3));
    }
}

#[test]
fn non_finite_inputs_sanitize_to_zero() {
    let created = FoldbackDriveDsp::new(FoldbackDriveConfig::default());
    assert!(created.is_ok());
    if let Ok(mut dsp) = created {
        assert_eq!(dsp.process_sample(f32::NAN), 0.0);
        assert_eq!(dsp.process_sample(f32::INFINITY), 0.0);
        assert_eq!(dsp.process_sample(f32::NEG_INFINITY), 0.0);
    }
}

#[test]
fn block_and_stereo_processing_preserve_symmetry_and_check_lengths() {
    let cfg = FoldbackDriveConfig {
        drive_linear: 2.0,
        threshold: 0.4,
        wet_mix: 1.0,
        smoothing_ms: 0.0,
        ..FoldbackDriveConfig::default()
    };
    let created = FoldbackDriveDsp::new(cfg);
    assert!(created.is_ok());
    if let Ok(mut dsp) = created {
        let input = [0.1, 0.3, -0.3, 0.7, -0.7];
        let mut output = [0.0; 5];
        assert_eq!(dsp.process_block(&input, &mut output), Ok(()));
        assert!(approx_eq(output[1], -output[2], 1.0e-6));
        assert!(approx_eq(output[3], -output[4], 1.0e-6));

        let mut short_out = [0.0; 4];
        assert_eq!(
            dsp.process_block(&input, &mut short_out),
            Err(FoldbackDriveError::MismatchedChannelBuffers)
        );

        let mut left = [0.3, -0.6, 0.9];
        let mut right = [-0.3, 0.6, -0.9];
        assert_eq!(dsp.process_stereo_in_place(&mut left, &mut right), Ok(()));
        for idx in 0..3 {
            assert!(approx_eq(left[idx], -right[idx], 1.0e-6));
        }

        let bad_r = [0.0; 2];
        assert_eq!(
            dsp.process_stereo(&[0.1, 0.2, 0.3], &bad_r, &mut [0.0; 3], &mut [0.0; 3]),
            Err(FoldbackDriveError::MismatchedChannelBuffers)
        );

        dsp.reset();
        assert_eq!(dsp.telemetry().processed_samples, 0);
    }
}
