use std::f64::consts::FRAC_PI_2;

use super::*;

fn assert_approx(actual: f64, expected: f64, tolerance: f64) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tolerance,
        "数值偏差超出容差: actual={actual}, expected={expected}, diff={diff}, tolerance={tolerance}"
    );
}

#[test]
fn woodworth_itd_matches_canonical_adult_head_reference_values() -> Result<(), HrtfItdSpecError> {
    let head = SphericalHeadModel::standard_adult();

    let front = compute_woodworth_itd(&head, SpatialSourceDirection::new(0.0, 0.0)?)?;
    assert_eq!(front.leading_ear, LeadingEar::Center);
    assert_approx(front.itd_seconds, 0.0, 1.0e-12);
    assert_approx(front.left_delay_seconds, 0.0, 1.0e-12);
    assert_approx(front.right_delay_seconds, 0.0, 1.0e-12);

    let rear = compute_woodworth_itd(&head, SpatialSourceDirection::new(180.0, 0.0)?)?;
    assert_eq!(rear.leading_ear, LeadingEar::Center);
    assert_approx(rear.itd_seconds, 0.0, 1.0e-12);

    let right_90 = compute_woodworth_itd(&head, SpatialSourceDirection::new(90.0, 0.0)?)?;
    let expected_max = (0.0875 / 343.0) * (FRAC_PI_2 + 1.0);
    assert_eq!(right_90.leading_ear, LeadingEar::Right);
    assert_approx(right_90.itd_seconds, expected_max, 1.0e-12);
    assert_approx(
        right_90.itd_microseconds,
        expected_max * 1_000_000.0,
        1.0e-6,
    );
    assert_approx(right_90.left_delay_seconds, expected_max, 1.0e-12);
    assert_approx(right_90.right_delay_seconds, 0.0, 1.0e-12);

    let zenith = compute_woodworth_itd(&head, SpatialSourceDirection::new(90.0, 90.0)?)?;
    assert_eq!(zenith.leading_ear, LeadingEar::Center);
    assert_approx(zenith.itd_seconds, 0.0, 1.0e-12);

    let elevated = compute_woodworth_itd(&head, SpatialSourceDirection::new(90.0, 60.0)?)?;
    let expected_lat = (0.5_f64).asin();
    let expected_el_itd = (0.0875 / 343.0) * (expected_lat + expected_lat.sin());
    assert_approx(elevated.itd_seconds, expected_el_itd, 1.0e-12);
    assert!(elevated.itd_seconds < right_90.itd_seconds);

    Ok(())
}

#[test]
fn cone_of_confusion_and_azimuth_wrapping_are_consistent() -> Result<(), HrtfItdSpecError> {
    let head = SphericalHeadModel::standard_adult();

    let front_right = compute_woodworth_itd(&head, SpatialSourceDirection::new(35.0, 15.0)?)?;
    let rear_right = compute_woodworth_itd(&head, SpatialSourceDirection::new(145.0, 15.0)?)?;
    assert_approx(front_right.itd_seconds, rear_right.itd_seconds, 1.0e-12);
    assert_eq!(front_right.leading_ear, rear_right.leading_ear);

    let wrapped_pos = SpatialSourceDirection::new(405.0, 0.0)?;
    let canonical = SpatialSourceDirection::new(45.0, 0.0)?;
    assert_approx(wrapped_pos.azimuth_deg, canonical.azimuth_deg, 1.0e-12);

    let wrapped_neg_180 = SpatialSourceDirection::new(-180.0, 0.0)?;
    assert_approx(wrapped_neg_180.azimuth_deg, 180.0, 1.0e-12);

    Ok(())
}

#[test]
fn binaural_delay_spec_decomposes_integer_and_fractional_samples() -> Result<(), HrtfItdSpecError> {
    let head = SphericalHeadModel::standard_adult();
    let sample_rate = 48_000.0;

    let right_spec =
        compute_binaural_delay_spec(&head, SpatialSourceDirection::new(90.0, 0.0)?, sample_rate)?;
    let expected_samples = head.max_itd_seconds() * sample_rate;
    assert_approx(right_spec.left.total_samples, expected_samples, 1.0e-9);
    assert_approx(right_spec.right.total_samples, 0.0, 1.0e-12);
    assert_eq!(
        right_spec.left.integer_samples,
        expected_samples.floor() as u32
    );
    assert_approx(
        (right_spec.left.integer_samples as f64) + right_spec.left.fractional_samples,
        right_spec.left.total_samples,
        1.0e-12,
    );
    assert!(right_spec.left.fractional_samples >= 0.0 && right_spec.left.fractional_samples < 1.0);
    assert!(right_spec.required_buffer_samples > right_spec.left.integer_samples as usize);

    let left_spec =
        compute_binaural_delay_spec(&head, SpatialSourceDirection::new(-90.0, 0.0)?, sample_rate)?;
    assert_approx(
        left_spec.right.total_samples,
        right_spec.left.total_samples,
        1.0e-12,
    );
    assert_eq!(
        left_spec.right.integer_samples,
        right_spec.left.integer_samples
    );
    assert_approx(left_spec.left.total_samples, 0.0, 1.0e-12);

    let high_rate =
        compute_binaural_delay_spec(&head, SpatialSourceDirection::new(45.0, 0.0)?, 96_000.0)?;
    let low_rate =
        compute_binaural_delay_spec(&head, SpatialSourceDirection::new(45.0, 0.0)?, 48_000.0)?;
    assert_approx(
        high_rate.left.total_samples,
        low_rate.left.total_samples * 2.0,
        1.0e-9,
    );

    Ok(())
}

#[test]
fn brown_duda_head_shadow_filter_satisfies_pole_zero_and_response_invariants()
-> Result<(), HrtfItdSpecError> {
    let head = SphericalHeadModel::standard_adult();
    let sample_rate = 48_000.0;

    let median =
        compute_brown_duda_head_shadow(&head, SpatialSourceDirection::new(0.0, 0.0)?, sample_rate)?;
    assert!(median.left.is_stable_minimum_phase());
    assert!(median.right.is_stable_minimum_phase());
    assert_approx(median.left.b0, median.right.b0, 1.0e-12);
    assert_approx(median.left.b1, median.right.b1, 1.0e-12);
    assert_approx(median.left.a1, median.right.a1, 1.0e-12);
    assert_approx(median.left.dc_gain(), 1.0, 1.0e-12);
    assert_approx(median.left.nyquist_gain(), median.left.alpha, 1.0e-12);

    let right_source = compute_brown_duda_head_shadow(
        &head,
        SpatialSourceDirection::new(90.0, 0.0)?,
        sample_rate,
    )?;
    assert!(right_source.left.is_stable_minimum_phase());
    assert!(right_source.right.is_stable_minimum_phase());
    assert_approx(right_source.right.alpha, 2.0, 1.0e-12);
    assert!(right_source.left.alpha < 0.35);
    assert_approx(right_source.right.dc_gain(), 1.0, 1.0e-12);
    assert_approx(right_source.left.dc_gain(), 1.0, 1.0e-12);

    let hf_right_db = right_source
        .right
        .magnitude_db_at_hz(8_000.0, sample_rate)?;
    let hf_left_db = right_source.left.magnitude_db_at_hz(8_000.0, sample_rate)?;
    assert!(hf_right_db > 4.0);
    assert!(hf_left_db < -6.0);
    assert!(hf_right_db - hf_left_db > 10.0);

    let shadow_pole_azimuth = compute_brown_duda_head_shadow(
        &head,
        SpatialSourceDirection::new(60.0, 0.0)?,
        sample_rate,
    )?;
    assert_approx(shadow_pole_azimuth.left.alpha, head.alpha_min, 1.0e-12);

    Ok(())
}

#[test]
fn near_field_ild_compensation_is_monotonic_and_antisymmetric() -> Result<(), HrtfItdSpecError> {
    let head = SphericalHeadModel::standard_adult();

    let center_nf = compute_near_field_ild(&head, SpatialSourceDirection::new(0.0, 0.0)?, 0.35)?;
    assert_approx(center_nf.ild_right_minus_left_db, 0.0, 1.0e-12);
    assert_approx(
        center_nf.left_gain_linear,
        center_nf.right_gain_linear,
        1.0e-12,
    );

    let near = compute_near_field_ild(&head, SpatialSourceDirection::new(90.0, 0.0)?, 0.25)?;
    let mid = compute_near_field_ild(&head, SpatialSourceDirection::new(90.0, 0.0)?, 0.60)?;
    let far = compute_near_field_ild(&head, SpatialSourceDirection::new(90.0, 0.0)?, 5.00)?;
    assert!(near.ild_right_minus_left_db > mid.ild_right_minus_left_db);
    assert!(mid.ild_right_minus_left_db > far.ild_right_minus_left_db);
    assert!(far.ild_right_minus_left_db > 0.0);
    assert!(far.ild_right_minus_left_db < 0.35);

    let expected_near_ild = 20.0 * ((0.25_f64 + 0.0875) / (0.25_f64 - 0.0875)).log10();
    assert_approx(near.ild_right_minus_left_db, expected_near_ild, 1.0e-12);

    let near_left = compute_near_field_ild(&head, SpatialSourceDirection::new(-90.0, 0.0)?, 0.25)?;
    assert_approx(
        near_left.ild_right_minus_left_db,
        -near.ild_right_minus_left_db,
        1.0e-12,
    );
    assert_approx(near_left.left_gain_linear, near.right_gain_linear, 1.0e-12);
    assert_approx(near_left.right_gain_linear, near.left_gain_linear, 1.0e-12);

    Ok(())
}

#[test]
fn full_binaural_spec_enforces_exact_left_right_mirror_symmetry_and_determinism()
-> Result<(), HrtfItdSpecError> {
    let head = SphericalHeadModel::standard_adult();
    let sample_rate = 48_000.0;
    let test_angles = [
        (15.0, 0.0),
        (45.0, 20.0),
        (75.0, -30.0),
        (120.0, 10.0),
        (165.0, -45.0),
    ];

    for (az, el) in test_angles {
        let dir = SpatialSourceDirection::new(az, el)?;
        let mirrored = dir.mirrored_left_right();

        let spec_a = build_binaural_hrtf_cue_spec(&head, dir, sample_rate, Some(0.5))?;
        let spec_a_repeat = build_binaural_hrtf_cue_spec(&head, dir, sample_rate, Some(0.5))?;
        assert_eq!(spec_a, spec_a_repeat);

        let spec_b = build_binaural_hrtf_cue_spec(&head, mirrored, sample_rate, Some(0.5))?;
        assert_approx(
            spec_a.delay.itd.itd_seconds,
            -spec_b.delay.itd.itd_seconds,
            1.0e-12,
        );
        assert_approx(
            spec_a.delay.left.total_samples,
            spec_b.delay.right.total_samples,
            1.0e-12,
        );
        assert_approx(
            spec_a.delay.right.total_samples,
            spec_b.delay.left.total_samples,
            1.0e-12,
        );
        assert_approx(
            spec_a.head_shadow.left.b0,
            spec_b.head_shadow.right.b0,
            1.0e-12,
        );
        assert_approx(
            spec_a.head_shadow.left.b1,
            spec_b.head_shadow.right.b1,
            1.0e-12,
        );
        assert_approx(
            spec_a.head_shadow.left.a1,
            spec_b.head_shadow.right.a1,
            1.0e-12,
        );
        assert_approx(
            spec_a.head_shadow.right.b0,
            spec_b.head_shadow.left.b0,
            1.0e-12,
        );

        if let (Some(nf_a), Some(nf_b)) = (spec_a.near_field_ild, spec_b.near_field_ild) {
            assert_approx(
                nf_a.ild_right_minus_left_db,
                -nf_b.ild_right_minus_left_db,
                1.0e-12,
            );
            assert_approx(nf_a.left_gain_linear, nf_b.right_gain_linear, 1.0e-12);
        } else {
            assert!(false, "应当生成近场声级差补偿结果");
        }
    }

    let batch = [
        SpatialSourceDirection::new(-30.0, 0.0)?,
        SpatialSourceDirection::new(0.0, 0.0)?,
        SpatialSourceDirection::new(30.0, 0.0)?,
    ];
    let table_1 = build_binaural_hrtf_cue_table(&head, &batch, sample_rate, None)?;
    let table_2 = build_binaural_hrtf_cue_table(&head, &batch, sample_rate, None)?;
    assert_eq!(table_1, table_2);
    assert_eq!(table_1.len(), 3);
    assert!(table_1[1].near_field_ild.is_none());

    Ok(())
}

#[test]
fn validation_rejects_invalid_parameters_with_chinese_diagnostics() {
    let err_radius = SphericalHeadModel::new(0.01, 343.0);
    assert!(matches!(
        err_radius,
        Err(HrtfItdSpecError::HeadRadiusOutOfRange { .. })
    ));
    if let Err(err) = err_radius {
        assert!(err.to_string().contains("球形头模半径"));
    }

    let err_speed = SphericalHeadModel::new(0.0875, 100.0);
    assert!(matches!(
        err_speed,
        Err(HrtfItdSpecError::SpeedOfSoundOutOfRange { .. })
    ));
    if let Err(err) = err_speed {
        assert!(err.to_string().contains("声速"));
    }

    let err_nan = SphericalHeadModel::new(f64::NAN, 343.0);
    assert!(matches!(
        err_nan,
        Err(HrtfItdSpecError::NonFiniteParameter { .. })
    ));
    if let Err(err) = err_nan {
        assert!(err.to_string().contains("有限实数"));
    }

    let head = SphericalHeadModel::standard_adult();
    let err_alpha = head.with_head_shadow_tuning(0.0, 150.0);
    assert!(matches!(
        err_alpha,
        Err(HrtfItdSpecError::HeadShadowAlphaMinOutOfRange { .. })
    ));
    if let Err(err) = err_alpha {
        assert!(err.to_string().contains("头影最小高频增益系数"));
    }

    let err_theta = head.with_head_shadow_tuning(0.1, 45.0);
    assert!(matches!(
        err_theta,
        Err(HrtfItdSpecError::HeadShadowThetaMinOutOfRange { .. })
    ));
    if let Err(err) = err_theta {
        assert!(err.to_string().contains("头影特征角"));
    }

    let err_el = SpatialSourceDirection::new(0.0, 95.0);
    assert!(matches!(
        err_el,
        Err(HrtfItdSpecError::ElevationOutOfRange { .. })
    ));
    if let Err(err) = err_el {
        assert!(err.to_string().contains("仰角"));
    }

    let valid_dir = SpatialSourceDirection {
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
    };
    let err_sr = compute_binaural_delay_spec(&head, valid_dir, 4_000.0);
    assert!(matches!(
        err_sr,
        Err(HrtfItdSpecError::SampleRateOutOfRange { .. })
    ));
    if let Err(err) = err_sr {
        assert!(err.to_string().contains("采样率"));
    }

    let err_dist = compute_near_field_ild(&head, valid_dir, 0.09);
    assert!(matches!(
        err_dist,
        Err(HrtfItdSpecError::SourceDistanceTooClose { .. })
    ));
    if let Err(err) = err_dist {
        assert!(err.to_string().contains("声源距离"));
    }

    let err_batch = build_binaural_hrtf_cue_table(&head, &[], 48_000.0, None);
    assert!(matches!(err_batch, Err(HrtfItdSpecError::EmptySourceBatch)));
    if let Err(err) = err_batch {
        assert!(err.to_string().contains("批次不能为空"));
    }

    if let Ok(shadow) = compute_brown_duda_head_shadow(&head, valid_dir, 48_000.0) {
        let err_freq = shadow.left.magnitude_at_hz(30_000.0, 48_000.0);
        assert!(matches!(
            err_freq,
            Err(HrtfItdSpecError::FrequencyOutOfRange { .. })
        ));
        if let Err(err) = err_freq {
            assert!(err.to_string().contains("评估频率"));
        }
    } else {
        assert!(false, "有效参数的头影滤波器计算不应失败");
    }
}
