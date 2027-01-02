use super::*;

fn sample_anchor(offset: u64, radius: u64, residual: f64) -> ZeroCrossingAnchor {
    ZeroCrossingAnchor {
        sample_offset: offset,
        search_radius_samples: radius,
        residual_amplitude: residual,
        polarity_positive_going: true,
    }
}

fn sample_clip(clip_id: u64, length: u64) -> ClipFadeSpec {
    ClipFadeSpec {
        clip_id,
        track_id: 1,
        start_sample: 0,
        end_sample: length,
        sample_rate_hz: 48_000,
        fade_in: Some(FadeSegmentSpec {
            direction: FadeDirection::FadeIn,
            shape: FadeCurveShape::EqualPower,
            duration_samples: 240,
            curvature: 0.0,
            anchor: Some(sample_anchor(0, 64, 0.0002)),
        }),
        fade_out: Some(FadeSegmentSpec {
            direction: FadeDirection::FadeOut,
            shape: FadeCurveShape::SCurve,
            duration_samples: 480,
            curvature: 0.0,
            anchor: Some(sample_anchor(length, 64, -0.0003)),
        }),
    }
}

#[test]
fn valid_clip_and_batch_report() {
    let policy = FadePolicyConfig::default();
    let clips = vec![sample_clip(10, 4800), sample_clip(20, 9600)];
    let report = validate_clip_fade_batch(&clips, &policy);
    assert!(report.is_ok());
    if let Ok(summary) = report {
        assert_eq!(summary.total_clips, 2);
        assert_eq!(summary.tracks_checked.len(), 1);
        assert_eq!(summary.anchored_fade_count, 4);
        assert_eq!(summary.total_fade_in_samples, 480);
        assert_eq!(summary.total_fade_out_samples, 960);
        assert_eq!(
            summary.curve_shape_counts.get(&FadeCurveShape::EqualPower),
            Some(&2)
        );
        assert_eq!(
            summary.curve_shape_counts.get(&FadeCurveShape::SCurve),
            Some(&2)
        );
    }
}

#[test]
fn rejects_overlapping_fades_when_sum_exceeds_clip() {
    let policy = FadePolicyConfig::default();
    let mut clip = sample_clip(1, 500);
    clip.fade_in = Some(FadeSegmentSpec {
        direction: FadeDirection::FadeIn,
        shape: FadeCurveShape::Linear,
        duration_samples: 300,
        curvature: 0.0,
        anchor: None,
    });
    clip.fade_out = Some(FadeSegmentSpec {
        direction: FadeDirection::FadeOut,
        shape: FadeCurveShape::Linear,
        duration_samples: 300,
        curvature: 0.0,
        anchor: None,
    });
    let err = validate_clip_fade_spec(&clip, &policy);
    assert_eq!(
        err,
        Err(FadeSpecError::FadeDurationsOverlap {
            clip_id: 1,
            fade_in_samples: 300,
            fade_out_samples: 300,
            clip_length_samples: 500,
        })
    );
}

#[test]
fn touching_boundary_respects_policy_flag() {
    let mut clip = sample_clip(2, 600);
    clip.fade_in = Some(FadeSegmentSpec {
        direction: FadeDirection::FadeIn,
        shape: FadeCurveShape::Linear,
        duration_samples: 300,
        curvature: 0.0,
        anchor: None,
    });
    clip.fade_out = Some(FadeSegmentSpec {
        direction: FadeDirection::FadeOut,
        shape: FadeCurveShape::Linear,
        duration_samples: 300,
        curvature: 0.0,
        anchor: None,
    });

    let allow_policy = FadePolicyConfig {
        allow_touching_boundary: true,
        ..FadePolicyConfig::default()
    };
    assert!(validate_clip_fade_spec(&clip, &allow_policy).is_ok());

    let strict_policy = FadePolicyConfig {
        allow_touching_boundary: false,
        ..FadePolicyConfig::default()
    };
    assert!(matches!(
        validate_clip_fade_spec(&clip, &strict_policy),
        Err(FadeSpecError::FadeDurationsOverlap { .. })
    ));
}

#[test]
fn rejects_zero_crossing_violations_and_missing_anchor() {
    let policy = FadePolicyConfig {
        require_zero_crossing_anchor: true,
        max_zero_crossing_residual: 0.001,
        max_zero_crossing_radius_samples: 128,
        ..FadePolicyConfig::default()
    };

    let mut missing = sample_clip(3, 2000);
    if let Some(seg) = &mut missing.fade_in {
        seg.anchor = None;
    }
    assert_eq!(
        validate_clip_fade_spec(&missing, &policy),
        Err(FadeSpecError::MissingZeroCrossingAnchor {
            clip_id: 3,
            direction: FadeDirection::FadeIn,
        })
    );

    let mut high_residual = sample_clip(4, 2000);
    if let Some(seg) = &mut high_residual.fade_out {
        seg.anchor = Some(sample_anchor(2000, 64, 0.05));
    }
    assert!(matches!(
        validate_clip_fade_spec(&high_residual, &policy),
        Err(FadeSpecError::ZeroCrossingResidualExceeded { .. })
    ));

    let mut bad_radius = sample_clip(5, 2000);
    if let Some(seg) = &mut bad_radius.fade_in {
        seg.anchor = Some(sample_anchor(0, 256, 0.0001));
    }
    assert!(matches!(
        validate_clip_fade_spec(&bad_radius, &policy),
        Err(FadeSpecError::ZeroCrossingRadiusExceeded { .. })
    ));

    let mut out_of_bounds = sample_clip(6, 2000);
    if let Some(seg) = &mut out_of_bounds.fade_out {
        seg.anchor = Some(sample_anchor(2500, 32, 0.0));
    }
    assert!(matches!(
        validate_clip_fade_spec(&out_of_bounds, &policy),
        Err(FadeSpecError::ZeroCrossingOutOfBounds { .. })
    ));
}

#[test]
fn rejects_non_finite_and_invalid_parameters() {
    let policy = FadePolicyConfig::default();
    let mut bad_curv = sample_clip(7, 2000);
    if let Some(seg) = &mut bad_curv.fade_in {
        seg.curvature = f64::NAN;
    }
    assert_eq!(
        validate_clip_fade_spec(&bad_curv, &policy),
        Err(FadeSpecError::NonFiniteCurvature {
            clip_id: 7,
            direction: FadeDirection::FadeIn,
        })
    );

    let mut bad_dir = sample_clip(8, 2000);
    if let Some(seg) = &mut bad_dir.fade_in {
        seg.direction = FadeDirection::FadeOut;
    }
    assert_eq!(
        validate_clip_fade_spec(&bad_dir, &policy),
        Err(FadeSpecError::DirectionMismatch {
            clip_id: 8,
            expected: FadeDirection::FadeIn,
            actual: FadeDirection::FadeOut,
        })
    );

    let mut bad_rate = sample_clip(9, 2000);
    bad_rate.sample_rate_hz = 0;
    assert_eq!(
        validate_clip_fade_spec(&bad_rate, &policy),
        Err(FadeSpecError::InvalidSampleRate(0))
    );
}

#[test]
fn equal_power_curve_preserves_unit_energy_sum() {
    for step in 0..=100 {
        let t = step as f64 / 100.0;
        let g_in = evaluate_curve_gain(FadeCurveShape::EqualPower, FadeDirection::FadeIn, t, 0.0);
        let g_out = evaluate_curve_gain(FadeCurveShape::EqualPower, FadeDirection::FadeOut, t, 0.0);
        let energy = g_in * g_in + g_out * g_out;
        assert!((energy - 1.0).abs() <= 1e-6);
    }
}

#[test]
fn registry_and_envelope_evaluation_behave_deterministically() {
    let policy = FadePolicyConfig::default();
    let registry_res = ClipFadeSpecRegistry::new(policy);
    assert!(registry_res.is_ok());
    if let Ok(mut registry) = registry_res {
        let clip = sample_clip(100, 2000);
        assert!(registry.register(clip.clone()).is_ok());
        assert_eq!(
            registry.register(clip),
            Err(FadeSpecError::DuplicateClipId(100))
        );
        assert_eq!(registry.len(), 1);
        assert!(!registry.is_empty());

        let start_gain = registry.evaluate_clip_gain(100, 0);
        assert_eq!(start_gain, Ok(0.0));
        let mid_gain = registry.evaluate_clip_gain(100, 1000);
        assert_eq!(mid_gain, Ok(1.0));
        let tail_gain = registry.evaluate_clip_gain(100, 2500);
        assert_eq!(tail_gain, Ok(0.0));
        assert!(registry.remove(100).is_some());
        assert!(registry.is_empty());
    }
}

#[test]
fn error_display_uses_chinese_messages() {
    let err = FadeSpecError::FadeDurationsOverlap {
        clip_id: 42,
        fade_in_samples: 300,
        fade_out_samples: 300,
        clip_length_samples: 500,
    };
    let text = err.to_string();
    assert!(text.contains("淡入"));
    assert!(text.contains("淡出"));
    assert!(text.contains("重叠"));
    assert_eq!(FadeCurveShape::EqualPower.label_zh(), "等功率曲线");
    assert_eq!(FadeCurveShape::SCurve.label_zh(), "S型平滑曲线");
}
