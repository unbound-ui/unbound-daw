use super::{
    BinauralCrossfeedPreset, BiquadFilter, DEFAULT_HEAD_RADIUS_M, DEFAULT_SAMPLE_RATE_HZ,
    DENORMAL_THRESHOLD_F64, FirstOrderHeadShadow, FixedItdDelayLine, ITD_DELAY_CAPACITY,
    ParamSmoother, SAFETY_CEILING_F64, SpatialBinauralConfig, SpatialBinauralHrtfError,
    SpatialBinauralHrtfProcessor, compute_binaural_itd_samples, compute_woodworth_itd_seconds,
    sanitize_f32, sanitize_f64,
};

#[test]
fn config_validation_reports_chinese_errors() {
    let invalid_sr = SpatialBinauralConfig {
        sample_rate_hz: 1_000.0,
        ..BinauralCrossfeedPreset::StandardNearfield.to_config(DEFAULT_SAMPLE_RATE_HZ)
    };
    let err = SpatialBinauralHrtfProcessor::new(invalid_sr).err();
    assert!(matches!(
        err,
        Some(SpatialBinauralHrtfError::InvalidSampleRate { .. })
    ));
    if let Some(error) = err {
        let msg = error.to_string();
        assert!(msg.contains("采样率"));
        assert!(!msg.is_empty());
    }

    let nan_az = SpatialBinauralConfig {
        speaker_azimuth_deg: f64::NAN,
        ..BinauralCrossfeedPreset::StandardNearfield.to_config(DEFAULT_SAMPLE_RATE_HZ)
    };
    let err_nan = SpatialBinauralHrtfProcessor::new(nan_az).err();
    assert!(matches!(
        err_nan,
        Some(SpatialBinauralHrtfError::NonFiniteParameter {
            field: "azimuth_deg"
        })
    ));
    if let Some(error) = err_nan {
        assert!(error.to_string().contains("NaN"));
    }

    let bad_cf = SpatialBinauralConfig {
        crossfeed_amount: 1.5,
        ..BinauralCrossfeedPreset::WideStudio.to_config(DEFAULT_SAMPLE_RATE_HZ)
    };
    assert!(matches!(
        SpatialBinauralHrtfProcessor::new(bad_cf).err(),
        Some(SpatialBinauralHrtfError::InvalidCrossfeedAmount { .. })
    ));
}

#[test]
fn woodworth_itd_increases_with_azimuth_and_head_radius() {
    let zero_itd = compute_woodworth_itd_seconds(DEFAULT_HEAD_RADIUS_M, 0.0);
    let side_itd = compute_woodworth_itd_seconds(DEFAULT_HEAD_RADIUS_M, 90.0_f64.to_radians());
    let wide_head = compute_woodworth_itd_seconds(0.11, 90.0_f64.to_radians());

    assert!(zero_itd.abs() < 1.0e-12);
    assert!(side_itd > 0.0005 && side_itd < 0.0008);
    assert!(wide_head > side_itd);

    let (l_pos, r_pos) = compute_binaural_itd_samples(48_000.0, DEFAULT_HEAD_RADIUS_M, 45.0, 0.0);
    let (l_neg, r_neg) = compute_binaural_itd_samples(48_000.0, DEFAULT_HEAD_RADIUS_M, -45.0, 0.0);
    assert!(l_pos > r_pos);
    assert!(r_neg > l_neg);
    assert!((l_pos - r_neg).abs() < 1.0e-9);
}

#[test]
fn fixed_itd_delay_line_preserves_impulse_timing() {
    let mut delay = FixedItdDelayLine::new();
    let target_delay = 12.0;
    let mut peak_index = 0usize;
    let mut peak_value = 0.0_f64;

    for i in 0..64 {
        let input = if i == 0 { 1.0 } else { 0.0 };
        let out = delay.push_and_read(input, target_delay);
        if out.abs() > peak_value {
            peak_value = out.abs();
            peak_index = i;
        }
    }

    assert_eq!(peak_index, 12);
    assert!((peak_value - 1.0).abs() < 1.0e-6);

    delay.reset();
    for _ in 0..ITD_DELAY_CAPACITY {
        let out = delay.push_and_read(0.0, 50.0);
        assert_eq!(out, 0.0);
    }
}

#[test]
fn head_shadow_and_biquad_attenuate_high_frequencies() {
    let sample_rate = 48_000.0;
    let mut shadow = FirstOrderHeadShadow::identity();
    shadow.update_brown_duda(sample_rate, DEFAULT_HEAD_RADIUS_M, 2.2, 700.0);

    let mut shelf = BiquadFilter::identity();
    shelf.configure_high_shelf(sample_rate, 1_200.0, 0.707, -9.0);

    let mut low_energy = 0.0_f64;
    let mut high_energy = 0.0_f64;
    for i in 0..1024 {
        let t = i as f64 / sample_rate;
        let low = (2.0 * core::f64::consts::PI * 200.0 * t).sin();
        let y = shelf.process(shadow.process(low));
        if i >= 256 {
            low_energy += y * y;
        }
    }

    shadow.reset();
    shelf.reset();
    for i in 0..1024 {
        let t = i as f64 / sample_rate;
        let high = (2.0 * core::f64::consts::PI * 8_000.0 * t).sin();
        let y = shelf.process(shadow.process(high));
        if i >= 256 {
            high_energy += y * y;
        }
    }

    assert!(low_energy > high_energy * 2.0);
}

#[test]
fn parameter_smoother_converges_without_step_jump() {
    let mut smoother = ParamSmoother::new(0.0, 48_000.0, 5.0);
    smoother.set_target(1.0);
    let first = smoother.next_sample();
    assert!(first > 0.0 && first < 0.05);

    for _ in 0..4_800 {
        let _ = smoother.next_sample();
    }
    assert!(smoother.is_settled());
    assert!((smoother.current() - 1.0).abs() < 1.0e-5);
}

#[test]
fn nan_inf_and_denormal_inputs_are_sanitized() {
    assert_eq!(sanitize_f64(f64::NAN), 0.0);
    assert_eq!(sanitize_f64(f64::INFINITY), 0.0);
    assert_eq!(sanitize_f64(f64::NEG_INFINITY), 0.0);
    assert_eq!(sanitize_f64(-0.0), 0.0);
    assert_eq!(sanitize_f64(DENORMAL_THRESHOLD_F64 * 0.1), 0.0);
    assert_eq!(sanitize_f64(100.0), SAFETY_CEILING_F64);
    assert_eq!(sanitize_f32(f32::NAN), 0.0);

    let mut processor = SpatialBinauralHrtfProcessor::from_preset(
        DEFAULT_SAMPLE_RATE_HZ,
        BinauralCrossfeedPreset::StandardNearfield,
    )
    .ok();
    assert!(processor.is_some());
    if let Some(ref mut proc_ref) = processor {
        let bad_inputs = [
            (f64::NAN, 0.25),
            (f64::INFINITY, f64::NEG_INFINITY),
            (1.0e-30, -1.0e-30),
            (-0.0, 0.0),
            (0.5, -0.5),
        ];
        for (l, r) in bad_inputs {
            let (out_l, out_r) = proc_ref.process_sample_f64(l, r);
            assert!(out_l.is_finite());
            assert!(out_r.is_finite());
        }
        assert!(proc_ref.telemetry().sanitized_sample_count > 0);
    }
}

#[test]
fn crossfeed_produces_delayed_contralateral_energy_and_bypass_restores_dry() {
    let mut processor = SpatialBinauralHrtfProcessor::from_preset(
        DEFAULT_SAMPLE_RATE_HZ,
        BinauralCrossfeedPreset::StandardNearfield,
    )
    .ok();
    assert!(processor.is_some());
    if let Some(ref mut proc_ref) = processor {
        let mut right_energy = 0.0_f64;
        for i in 0..256 {
            let in_l = if i == 0 { 1.0 } else { 0.0 };
            let (out_l, out_r) = proc_ref.process_sample_f64(in_l, 0.0);
            assert!(out_l.is_finite() && out_r.is_finite());
            right_energy += out_r * out_r;
        }
        assert!(right_energy > 1.0e-4);

        proc_ref.reset();
        proc_ref.set_bypass(true);
        for _ in 0..4_800 {
            let _ = proc_ref.process_sample_f64(0.0, 0.0);
        }
        let (dry_l, dry_r) = proc_ref.process_sample_f64(0.42, -0.17);
        assert!((dry_l - 0.42).abs() < 1.0e-5);
        assert!((dry_r + 0.17).abs() < 1.0e-5);
    }
}

#[test]
fn block_and_interleaved_apis_validate_lengths_and_match_sample_processing() {
    let p_a = SpatialBinauralHrtfProcessor::from_preset(
        DEFAULT_SAMPLE_RATE_HZ,
        BinauralCrossfeedPreset::NaturalHeadphone,
    )
    .ok();
    let p_b = SpatialBinauralHrtfProcessor::from_preset(
        DEFAULT_SAMPLE_RATE_HZ,
        BinauralCrossfeedPreset::NaturalHeadphone,
    )
    .ok();
    assert!(p_a.is_some() && p_b.is_some());
    if let (Some(mut proc_a), Some(mut proc_b)) = (p_a, p_b) {
        let mut short_l = [0.1_f32; 4];
        let mut long_r = [0.1_f32; 6];
        assert!(matches!(
            proc_a.process_stereo_block_f32(&mut short_l, &mut long_r),
            Err(SpatialBinauralHrtfError::StereoBufferLengthMismatch {
                left_len: 4,
                right_len: 6
            })
        ));

        let mut odd = [0.0_f32; 5];
        assert!(matches!(
            proc_a.process_interleaved_stereo_f32(&mut odd),
            Err(SpatialBinauralHrtfError::OddInterleavedLength { length: 5 })
        ));

        let mut left_block = [0.2_f32, -0.1, 0.3, -0.4];
        let mut right_block = [0.0_f32, 0.15, -0.25, 0.35];
        let mut interleaved = [
            left_block[0],
            right_block[0],
            left_block[1],
            right_block[1],
            left_block[2],
            right_block[2],
            left_block[3],
            right_block[3],
        ];
        assert!(
            proc_a
                .process_stereo_block_f32(&mut left_block, &mut right_block)
                .is_ok()
        );
        assert!(
            proc_b
                .process_interleaved_stereo_f32(&mut interleaved)
                .is_ok()
        );

        for i in 0..4 {
            assert!((left_block[i] - interleaved[i * 2]).abs() < 1.0e-7);
            assert!((right_block[i] - interleaved[i * 2 + 1]).abs() < 1.0e-7);
        }
    }
}

#[test]
fn azimuth_and_elevation_updates_remain_stable_across_block_transitions() {
    let maybe_proc =
        SpatialBinauralHrtfProcessor::from_preset(96_000.0, BinauralCrossfeedPreset::WideStudio)
            .ok();
    assert!(maybe_proc.is_some());
    if let Some(mut processor) = maybe_proc {
        assert!(processor.set_azimuth_deg(-60.0).is_ok());
        assert!(processor.set_elevation_deg(35.0).is_ok());
        assert!(processor.set_crossfeed_amount(0.6).is_ok());
        assert!(processor.set_shadow_cutoff_hz(1_200.0).is_ok());

        let mut left = [0.25_f64; 512];
        let mut right = [-0.25_f64; 512];
        assert!(
            processor
                .process_stereo_block_f64(&mut left, &mut right)
                .is_ok()
        );
        assert!(left.iter().all(|s| s.is_finite()));
        assert!(right.iter().all(|s| s.is_finite()));
        assert!(processor.telemetry().peak_abs_output > 0.0);
        assert!(processor.telemetry().peak_abs_output <= SAFETY_CEILING_F64);
    }
}
