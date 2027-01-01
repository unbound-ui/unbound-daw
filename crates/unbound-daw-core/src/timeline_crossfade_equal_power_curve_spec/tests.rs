use super::{
    ClipBoundary, CrossfadeCurveConfig, CrossfadeCurveKind, CrossfadeEntry, CrossfadeSpecError,
    OverlapAlignment, TimelineCrossfadePlanner, audit_curve_energy, db_to_linear,
    evaluate_gain_pair, linear_to_db, ms_to_samples, render_crossfade_buffers,
    resolve_overlap_boundary, sample_curve_lut, samples_to_ms,
};

#[test]
fn equal_power_curves_maintain_unit_energy() -> Result<(), Box<dyn std::error::Error>> {
    let curves = [
        CrossfadeCurveKind::EqualPowerSineCosine,
        CrossfadeCurveKind::EqualPowerSqrt,
        CrossfadeCurveKind::EqualPowerSmoothStep,
        CrossfadeCurveKind::CustomPowerLaw,
    ];
    for kind in curves {
        let cfg = CrossfadeCurveConfig {
            curve_kind: kind,
            curvature: 1.5,
            ..CrossfadeCurveConfig::default()
        };
        let report = audit_curve_energy(&cfg, 129)?;
        assert!(report.satisfies_equal_power);
        assert!(report.max_power_deviation_db < 1e-6);
        assert!((report.min_power_sum - 1.0).abs() < 1e-9);
        assert!((report.max_power_sum - 1.0).abs() < 1e-9);
        assert!(report.fade_out_monotonic);
        assert!(report.fade_in_monotonic);
        assert!(kind.is_equal_power());
    }
    Ok(())
}

#[test]
fn equal_gain_curves_maintain_unit_linear_sum() -> Result<(), Box<dyn std::error::Error>> {
    let curves = [
        CrossfadeCurveKind::Linear,
        CrossfadeCurveKind::EqualGainCosine,
    ];
    for kind in curves {
        let cfg = CrossfadeCurveConfig {
            curve_kind: kind,
            ..CrossfadeCurveConfig::default()
        };
        let report = audit_curve_energy(&cfg, 65)?;
        assert!(report.satisfies_equal_gain);
        assert!(!report.satisfies_equal_power);
        assert!(kind.is_equal_gain());
        let mid = evaluate_gain_pair(&cfg, 0.5)?;
        assert!((mid.fade_out - 0.5).abs() < 1e-12);
        assert!((mid.fade_in - 0.5).abs() < 1e-12);
        assert!((mid.power_sum - 0.5).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn asymmetric_curves_and_compensation_validate_correctly() -> Result<(), Box<dyn std::error::Error>>
{
    let fast_cfg = CrossfadeCurveConfig {
        curve_kind: CrossfadeCurveKind::FastAttackSlowRelease,
        curvature: 2.0,
        fade_out_compensation_db: -3.0,
        fade_in_compensation_db: 3.0,
        ..CrossfadeCurveConfig::default()
    };
    let slow_cfg = CrossfadeCurveConfig {
        curve_kind: CrossfadeCurveKind::SlowAttackFastRelease,
        curvature: 2.0,
        ..CrossfadeCurveConfig::default()
    };
    let fast_mid = evaluate_gain_pair(&fast_cfg, 0.25)?;
    let slow_mid = evaluate_gain_pair(&slow_cfg, 0.25)?;
    assert!(fast_mid.fade_in > slow_mid.fade_in);
    assert!(fast_mid.fade_out < slow_mid.fade_out);

    let lut = sample_curve_lut(&slow_cfg, 17)?;
    assert_eq!(lut.len(), 17);
    assert!((lut[0].fade_out - 1.0).abs() < 1e-12);
    assert!((lut[0].fade_in - 0.0).abs() < 1e-12);
    assert!((lut[16].fade_out - 0.0).abs() < 1e-12);
    assert!((lut[16].fade_in - 1.0).abs() < 1e-12);

    let lin = db_to_linear(6.0)?;
    let back_db = linear_to_db(lin)?;
    assert!((back_db - 6.0).abs() < 1e-9);
    assert!((linear_to_db(0.0)? - (-180.0)).abs() < 1e-12);
    Ok(())
}

#[test]
fn overlap_boundary_alignment_and_handle_clamping() -> Result<(), Box<dyn std::error::Error>> {
    let left = ClipBoundary {
        clip_id: 1,
        timeline_start_sample: 1000,
        timeline_end_sample: 5000,
        head_handle_samples: 500,
        tail_handle_samples: 400,
        gain_linear: 1.0,
    };
    let right = ClipBoundary {
        clip_id: 2,
        timeline_start_sample: 5000,
        timeline_end_sample: 9000,
        head_handle_samples: 300,
        tail_handle_samples: 500,
        gain_linear: 1.0,
    };

    let strict_cfg = CrossfadeCurveConfig {
        alignment: OverlapAlignment::Centered,
        clamp_handles: false,
        ..CrossfadeCurveConfig::default()
    };
    let err = resolve_overlap_boundary(&left, &right, 800, &strict_cfg);
    assert!(matches!(
        err,
        Err(CrossfadeSpecError::InsufficientHeadHandle {
            clip_id: 2,
            required: 400,
            available: 300
        })
    ));

    let clamp_cfg = CrossfadeCurveConfig {
        alignment: OverlapAlignment::Centered,
        clamp_handles: true,
        sample_rate_hz: 48_000,
        ..CrossfadeCurveConfig::default()
    };
    let spec = resolve_overlap_boundary(&left, &right, 800, &clamp_cfg)?;
    assert!(spec.was_clamped);
    assert_eq!(spec.start_sample, 4700);
    assert_eq!(spec.end_sample, 5400);
    assert_eq!(spec.length_samples, 700);
    assert_eq!(spec.left_extension_samples, 300);
    assert_eq!(spec.right_extension_samples, 400);

    let pre_cfg = CrossfadeCurveConfig {
        alignment: OverlapAlignment::PreRoll,
        clamp_handles: false,
        ..CrossfadeCurveConfig::default()
    };
    let pre_spec = resolve_overlap_boundary(&left, &right, 200, &pre_cfg)?;
    assert_eq!(pre_spec.start_sample, 4800);
    assert_eq!(pre_spec.end_sample, 5000);
    assert!(!pre_spec.was_clamped);

    let post_cfg = CrossfadeCurveConfig {
        alignment: OverlapAlignment::PostRoll,
        clamp_handles: false,
        ..CrossfadeCurveConfig::default()
    };
    let post_spec = resolve_overlap_boundary(&left, &right, 200, &post_cfg)?;
    assert_eq!(post_spec.start_sample, 5000);
    assert_eq!(post_spec.end_sample, 5200);
    assert!(!post_spec.was_clamped);

    let ms = samples_to_ms(480, 48_000)?;
    assert!((ms - 10.0).abs() < 1e-12);
    assert_eq!(ms_to_samples(10.0, 48_000)?, 480);
    Ok(())
}

#[test]
fn render_crossfade_buffers_and_planner_conflicts() -> Result<(), Box<dyn std::error::Error>> {
    let left = ClipBoundary {
        clip_id: 10,
        timeline_start_sample: 0,
        timeline_end_sample: 2000,
        head_handle_samples: 0,
        tail_handle_samples: 1000,
        gain_linear: 1.0,
    };
    let right = ClipBoundary {
        clip_id: 11,
        timeline_start_sample: 1984,
        timeline_end_sample: 4000,
        head_handle_samples: 1000,
        tail_handle_samples: 0,
        gain_linear: 1.0,
    };
    let cfg = CrossfadeCurveConfig::default();
    let boundary = resolve_overlap_boundary(&left, &right, 16, &cfg)?;
    let entry_a = CrossfadeEntry {
        crossfade_id: 1,
        boundary,
        config: cfg,
    };

    let fade_out = vec![1.0_f64; 16];
    let fade_in = vec![1.0_f64; 16];
    let mut output = vec![0.0_f64; 16];
    let stats = render_crossfade_buffers(&entry_a, &fade_out, &fade_in, &mut output)?;
    assert_eq!(stats.frames_rendered, 16);
    assert!(stats.peak_abs <= 2.0_f64.sqrt() + 1e-9);
    assert!(stats.rms > 1.0);

    let mut planner = TimelineCrossfadePlanner::new();
    assert!(matches!(
        planner.validate_non_overlapping(),
        Err(CrossfadeSpecError::EmptyPlan)
    ));
    planner.insert_entry(entry_a)?;
    let dup = planner.insert_entry(entry_a);
    assert!(matches!(
        dup,
        Err(CrossfadeSpecError::DuplicateCrossfadeId(1))
    ));

    let mut overlap_boundary = boundary;
    overlap_boundary.start_sample = boundary.start_sample + 4;
    overlap_boundary.end_sample = boundary.end_sample + 4;
    let entry_b = CrossfadeEntry {
        crossfade_id: 2,
        boundary: overlap_boundary,
        config: cfg,
    };
    planner.insert_entry(entry_b)?;
    assert_eq!(planner.len(), 2);
    assert_eq!(planner.total_crossfade_samples(), 32);
    let conflicts = planner.detect_conflicts();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].overlap_samples, 12);
    assert!(matches!(
        planner.validate_non_overlapping(),
        Err(CrossfadeSpecError::OverlappingCrossfades {
            first_id: 1,
            second_id: 2
        })
    ));

    let removed = planner.remove_entry(2)?;
    assert_eq!(removed.crossfade_id, 2);
    assert!(planner.validate_non_overlapping().is_ok());
    assert_ne!(planner.digest_fnv1a64(), 0);
    Ok(())
}

#[test]
fn validation_and_chinese_messages_cover_errors() {
    let bad_cfg = CrossfadeCurveConfig {
        sample_rate_hz: 4000,
        ..CrossfadeCurveConfig::default()
    };
    let res = evaluate_gain_pair(&bad_cfg, 0.5);
    assert!(matches!(
        res,
        Err(CrossfadeSpecError::InvalidSampleRate(4000))
    ));
    if let Err(err) = res {
        let msg = err.to_string();
        assert!(msg.contains("采样率"));
        assert!(msg.contains("4000"));
    }

    let ok_cfg = CrossfadeCurveConfig::default();
    let bad_t = evaluate_gain_pair(&ok_cfg, f64::NAN);
    assert!(matches!(bad_t, Err(CrossfadeSpecError::NonFiniteValue(_))));
    let oob_t = evaluate_gain_pair(&ok_cfg, 1.5);
    assert!(matches!(oob_t, Err(CrossfadeSpecError::InvalidProgress(_))));
    assert!(
        CrossfadeCurveKind::EqualPowerSineCosine
            .to_string()
            .contains("等功率")
    );
    assert!(OverlapAlignment::Centered.to_string().contains("居中"));
}
