use super::*;

#[test]
fn fade_curve_endpoints_and_monotonicity() {
    let shapes = [
        FadeCurveShape::Linear,
        FadeCurveShape::EqualPower,
        FadeCurveShape::Logarithmic,
        FadeCurveShape::Exponential,
        FadeCurveShape::SCurve,
    ];
    let tensions = [-1.0, -0.5, 0.0, 0.5, 1.0];

    for shape in shapes {
        for tension in tensions {
            let spec = match FadeCurveSpec::new(shape, tension) {
                Ok(v) => v,
                Err(e) => return assert_eq!(e.to_string(), ""),
            };
            let start_in = spec.eval_normalized(0.0, FadeDirection::FadeIn);
            let end_in = spec.eval_normalized(1.0, FadeDirection::FadeIn);
            let start_out = spec.eval_normalized(0.0, FadeDirection::FadeOut);
            let end_out = spec.eval_normalized(1.0, FadeDirection::FadeOut);

            assert_eq!(start_in, Ok(0.0));
            assert_eq!(end_in, Ok(1.0));
            assert_eq!(start_out, Ok(1.0));
            assert_eq!(end_out, Ok(0.0));

            let mut prev_in = -1.0_f64;
            let mut prev_out = 2.0_f64;
            for step in 0..=20 {
                let p = step as f64 / 20.0;
                let (out_g, in_g) = match spec.eval_pair(p) {
                    Ok(pair) => pair,
                    Err(e) => return assert_eq!(e.to_string(), ""),
                };
                assert!(in_g >= prev_in - 1.0e-12);
                assert!(out_g <= prev_out + 1.0e-12);
                prev_in = in_g;
                prev_out = out_g;
            }
        }
    }
}

#[test]
fn equal_power_conserves_energy_for_all_tensions() {
    for tension in [-1.0, -0.75, 0.0, 0.4, 1.0] {
        let spec = match FadeCurveSpec::new(FadeCurveShape::EqualPower, tension) {
            Ok(v) => v,
            Err(e) => return assert_eq!(e.to_string(), ""),
        };
        let report = match validate_energy_conservation(&spec, 129, 1.0e-9, 0) {
            Ok(r) => r,
            Err(e) => return assert_eq!(e.to_string(), ""),
        };
        assert!(report.conserved);
        assert!(report.max_abs_deviation < 1.0e-9);
        assert!((report.mean_energy - 1.0).abs() < 1.0e-9);
        assert!(report.max_linear_sum > 1.4);
    }
}

#[test]
fn linear_and_scurve_energy_dip_fails_strict_tolerance() {
    let linear = FadeCurveSpec::neutral(FadeCurveShape::Linear);
    let report = match evaluate_energy_conservation(&linear, 65, 1.0e-4) {
        Ok(r) => r,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };
    assert!(!report.conserved);
    assert!((report.min_energy - 0.5).abs() < 1.0e-9);

    let err = validate_energy_conservation(&linear, 65, 1.0e-4, 2);
    assert!(matches!(
        err,
        Err(FadeError::EnergyConservationViolated {
            junction_index: 2,
            ..
        })
    ));

    let scurve = FadeCurveSpec::neutral(FadeCurveShape::SCurve);
    let s_report = match evaluate_energy_conservation(&scurve, 65, 1.0e-4) {
        Ok(r) => r,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };
    assert!(!s_report.conserved);
    assert!((s_report.min_linear_sum - 1.0).abs() < 1.0e-9);
    assert!((s_report.max_linear_sum - 1.0).abs() < 1.0e-9);
}

#[test]
fn tension_parameter_shapes_midpoint() {
    let low = match FadeCurveSpec::new(FadeCurveShape::Linear, -1.0) {
        Ok(v) => v,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };
    let mid = FadeCurveSpec::neutral(FadeCurveShape::Linear);
    let high = match FadeCurveSpec::new(FadeCurveShape::Linear, 1.0) {
        Ok(v) => v,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };

    let low_v = match low.eval_normalized(0.5, FadeDirection::FadeIn) {
        Ok(v) => v,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };
    let mid_v = match mid.eval_normalized(0.5, FadeDirection::FadeIn) {
        Ok(v) => v,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };
    let high_v = match high.eval_normalized(0.5, FadeDirection::FadeIn) {
        Ok(v) => v,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };
    assert!(low_v < mid_v);
    assert!(mid_v < high_v);
}

#[test]
fn logarithmic_and_exponential_curvature_behavior() {
    let log_spec = FadeCurveSpec::neutral(FadeCurveShape::Logarithmic);
    let exp_spec = FadeCurveSpec::neutral(FadeCurveShape::Exponential);

    let log_mid = match log_spec.eval_normalized(0.5, FadeDirection::FadeIn) {
        Ok(v) => v,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };
    let exp_mid = match exp_spec.eval_normalized(0.5, FadeDirection::FadeIn) {
        Ok(v) => v,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };
    assert!(log_mid > 0.5);
    assert!(exp_mid < 0.5);
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let bad_tension = FadeCurveSpec::new(FadeCurveShape::EqualPower, 1.5);
    assert!(matches!(bad_tension, Err(FadeError::InvalidTension { .. })));
    if let Err(err) = bad_tension {
        assert!(err.to_string().contains("曲率张力"));
    }

    let bad_progress =
        FadeCurveSpec::neutral(FadeCurveShape::Linear).eval_normalized(-0.1, FadeDirection::FadeIn);
    assert!(matches!(
        bad_progress,
        Err(FadeError::InvalidProgress { .. })
    ));
    if let Err(err) = bad_progress {
        assert!(err.to_string().contains("淡化进度"));
    }

    let bad_clip = ClipFadeSegment::new(
        9,
        500,
        500,
        0,
        0,
        FadeCurveSpec::neutral(FadeCurveShape::Linear),
        FadeCurveSpec::neutral(FadeCurveShape::Linear),
    );
    assert!(matches!(bad_clip, Err(FadeError::InvalidClipRange { .. })));
    if let Err(err) = bad_clip {
        assert!(err.to_string().contains("区间非法"));
    }
}

#[test]
fn clip_fade_boundaries_are_clipped_proportionally() {
    let clip = match ClipFadeSegment::new(
        1,
        0,
        100,
        80,
        60,
        FadeCurveSpec::neutral(FadeCurveShape::EqualPower),
        FadeCurveSpec::neutral(FadeCurveShape::EqualPower),
    ) {
        Ok(c) => c,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };
    let (bounded, clipped) = clip.clip_fade_boundaries();
    assert!(clipped);
    assert_eq!(bounded.fade_in_samples + bounded.fade_out_samples, 100);
    assert!(bounded.fade_in_samples > bounded.fade_out_samples);

    let g_start = bounded.gain_at_sample(0);
    let g_end = bounded.gain_at_sample(99);
    assert_eq!(g_start, Ok(0.0));
    assert_eq!(g_end, Ok(0.0));
}

#[test]
fn junction_plan_handles_overlap_abutting_and_gap() {
    let ep = FadeCurveSpec::neutral(FadeCurveShape::EqualPower);
    let policy = match JunctionPlanPolicy::equal_power_default(48_000) {
        Ok(p) => p,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };
    let clips = [
        ClipFadeSegment {
            clip_id: 20,
            start_sample: 900,
            end_sample: 2_000,
            fade_in_samples: 300,
            fade_out_samples: 200,
            fade_in_curve: ep,
            fade_out_curve: ep,
        },
        ClipFadeSegment {
            clip_id: 10,
            start_sample: 0,
            end_sample: 1_000,
            fade_in_samples: 50,
            fade_out_samples: 300,
            fade_in_curve: ep,
            fade_out_curve: ep,
        },
        ClipFadeSegment {
            clip_id: 30,
            start_sample: 2_000,
            end_sample: 3_000,
            fade_in_samples: 100,
            fade_out_samples: 50,
            fade_in_curve: ep,
            fade_out_curve: ep,
        },
        ClipFadeSegment {
            clip_id: 40,
            start_sample: 4_500,
            end_sample: 5_000,
            fade_in_samples: 100,
            fade_out_samples: 100,
            fade_in_curve: ep,
            fade_out_curve: ep,
        },
    ];

    let plan = match build_junction_plan(&clips, &policy) {
        Ok(p) => p,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };

    assert_eq!(plan.clips.len(), 4);
    assert_eq!(plan.clip_index_by_id.get(&10), Some(&0));
    assert_eq!(plan.clip_index_by_id.get(&20), Some(&1));
    assert_eq!(plan.junctions.len(), 2);
    assert_eq!(plan.conserved_junction_count, 2);
    assert_eq!(plan.junctions[0].overlap_start, 900);
    assert_eq!(plan.junctions[0].overlap_end, 1_000);
    assert_eq!(plan.junctions[0].effective_len, 100);
    assert_eq!(plan.junctions[1].outgoing_clip_id, 20);
    assert_eq!(plan.junctions[1].incoming_clip_id, 30);
    assert_eq!(plan.junctions[1].effective_len, 200);
    assert!(plan.clipped_clip_ids.contains(&10));

    let pair = match sample_junction_gains(&plan.junctions[0], 950) {
        Ok(v) => v,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };
    let energy = pair.0 * pair.0 + pair.1 * pair.1;
    assert!((energy - 1.0).abs() < 1.0e-6);

    let out_of_range = sample_junction_gains(&plan.junctions[0], 1_000);
    assert!(matches!(
        out_of_range,
        Err(FadeError::SampleOutOfJunction { .. })
    ));
}

#[test]
fn duplicate_and_empty_clip_lists_are_rejected() {
    let policy = match JunctionPlanPolicy::equal_power_default(44_100) {
        Ok(p) => p,
        Err(e) => return assert_eq!(e.to_string(), ""),
    };
    assert!(matches!(
        build_junction_plan(&[], &policy),
        Err(FadeError::EmptyClipList)
    ));

    let ep = FadeCurveSpec::neutral(FadeCurveShape::EqualPower);
    let dup = [
        ClipFadeSegment {
            clip_id: 7,
            start_sample: 0,
            end_sample: 500,
            fade_in_samples: 10,
            fade_out_samples: 10,
            fade_in_curve: ep,
            fade_out_curve: ep,
        },
        ClipFadeSegment {
            clip_id: 7,
            start_sample: 400,
            end_sample: 900,
            fade_in_samples: 10,
            fade_out_samples: 10,
            fade_in_curve: ep,
            fade_out_curve: ep,
        },
    ];
    assert!(matches!(
        build_junction_plan(&dup, &policy),
        Err(FadeError::DuplicateClipId { clip_id: 7 })
    ));
}
