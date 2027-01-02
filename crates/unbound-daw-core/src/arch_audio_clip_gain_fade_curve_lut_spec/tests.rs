use super::{
    AudioClipGainEnvelopeSpec, FadeCurveKind, FadeCurveLut, FadeLutKey, FadeLutRegistry,
    GainAutomationPoint, GainFadeLutError, audit_crossfade_power_conservation, db_to_linear,
    enforce_crossfade_power_conservation,
};
use std::collections::BTreeSet;

#[test]
fn all_five_fade_curves_generate_monotonic_luts_with_zero_click_endpoints()
-> Result<(), GainFadeLutError> {
    for kind in FadeCurveKind::all_kinds() {
        let lut = FadeCurveLut::build_default(kind)?;
        assert_eq!(lut.curve_kind(), kind);
        assert_eq!(lut.resolution(), 512);
        assert_eq!(lut.samples().len(), 512);
        assert!(!kind.display_name().is_empty());
        lut.verify_zero_click_endpoints()?;

        let mut previous = -1.0_f64;
        for &sample in lut.samples() {
            assert!(sample >= 0.0 && sample <= 1.0);
            assert!(sample >= previous);
            previous = sample;
        }

        assert_eq!(lut.evaluate_fade_in(-0.5)?, 0.0);
        assert_eq!(lut.evaluate_fade_in(0.0)?, 0.0);
        assert_eq!(lut.evaluate_fade_in(1.0)?, 1.0);
        assert_eq!(lut.evaluate_fade_in(1.5)?, 1.0);

        assert_eq!(lut.evaluate_fade_out(-0.5)?, 1.0);
        assert_eq!(lut.evaluate_fade_out(0.0)?, 1.0);
        assert_eq!(lut.evaluate_fade_out(1.0)?, 0.0);
        assert_eq!(lut.evaluate_fade_out(1.5)?, 0.0);
    }
    Ok(())
}

#[test]
fn curve_shapes_preserve_distinct_midpoint_characteristics() -> Result<(), GainFadeLutError> {
    let linear = FadeCurveLut::build(FadeCurveKind::Linear, 512, 9.0)?;
    let equal_power = FadeCurveLut::build(FadeCurveKind::EqualPower, 512, 9.0)?;
    let log_lut = FadeCurveLut::build(FadeCurveKind::Logarithmic, 512, 9.0)?;
    let exp_lut = FadeCurveLut::build(FadeCurveKind::Exponential, 512, 9.0)?;
    let s_curve = FadeCurveLut::build(FadeCurveKind::SCurve, 512, 9.0)?;

    let linear_mid = linear.evaluate_fade_in(0.5)?;
    let ep_mid = equal_power.evaluate_fade_in(0.5)?;
    let log_mid = log_lut.evaluate_fade_in(0.5)?;
    let exp_mid = exp_lut.evaluate_fade_in(0.5)?;
    let s_mid = s_curve.evaluate_fade_in(0.5)?;

    assert!((linear_mid - 0.5).abs() < 1.0e-6);
    assert!((ep_mid - std::f64::consts::FRAC_1_SQRT_2).abs() < 1.0e-4);
    assert!(log_mid > 0.65);
    assert!(exp_mid < 0.25);
    assert!((s_mid - 0.5).abs() < 1.0e-6);

    let s_quarter = s_curve.evaluate_fade_in(0.25)?;
    let s_three_quarter = s_curve.evaluate_fade_in(0.75)?;
    assert!(s_quarter < 0.25);
    assert!(s_three_quarter > 0.75);
    assert!(((s_quarter + s_three_quarter) - 1.0).abs() < 1.0e-5);
    Ok(())
}

#[test]
fn equal_power_crossfade_meets_power_conservation_bound() -> Result<(), GainFadeLutError> {
    let lut = FadeCurveLut::build(FadeCurveKind::EqualPower, 512, 9.0)?;
    let audit = enforce_crossfade_power_conservation(&lut, &lut, 1025)?;
    assert!(audit.passed);
    assert_eq!(audit.fade_out_curve, FadeCurveKind::EqualPower);
    assert_eq!(audit.fade_in_curve, FadeCurveKind::EqualPower);
    assert_eq!(audit.probe_count, 1025);
    assert!(audit.max_power_error <= 1.0e-4);
    assert!(audit.rms_power_error <= 1.0e-4);
    assert!(audit.diagnostic_summary.contains("通过"));
    Ok(())
}

#[test]
fn coarse_lut_or_linear_crossfade_fails_power_conservation_audit() -> Result<(), GainFadeLutError> {
    let coarse_ep = FadeCurveLut::build(FadeCurveKind::EqualPower, 8, 9.0)?;
    let coarse_result = enforce_crossfade_power_conservation(&coarse_ep, &coarse_ep, 257);
    assert!(matches!(
        coarse_result,
        Err(GainFadeLutError::PowerConservationExceeded { .. })
    ));

    let linear = FadeCurveLut::build(FadeCurveKind::Linear, 512, 9.0)?;
    let linear_audit = audit_crossfade_power_conservation(&linear, &linear, 257, 1.0e-4)?;
    assert!(!linear_audit.passed);
    assert!((linear_audit.max_power_error - 0.5).abs() < 1.0e-4);
    assert!(linear_audit.max_amplitude_sum_error < 1.0e-6);
    assert!(linear_audit.diagnostic_summary.contains("未通过"));
    Ok(())
}

#[test]
fn short_clip_proportionally_clamps_fades_and_preserves_zero_click_edges()
-> Result<(), GainFadeLutError> {
    let mut registry = FadeLutRegistry::new();
    assert!(registry.is_empty());
    let count = registry.prewarm_standard_curves(512, 9.0)?;
    assert_eq!(count, 5);
    assert_eq!(registry.len(), 5);
    assert!(!registry.is_empty());

    let cached_kinds = registry.cached_curve_kinds();
    let target_kinds: BTreeSet<FadeCurveKind> = FadeCurveKind::all_kinds().into_iter().collect();
    assert_eq!(cached_kinds, target_kinds);

    let spec = AudioClipGainEnvelopeSpec {
        clip_duration_samples: 100,
        clip_gain_db: 0.0,
        fade_in_samples: 120,
        fade_out_samples: 80,
        fade_in_curve: FadeCurveKind::EqualPower,
        fade_out_curve: FadeCurveKind::SCurve,
        automation_points: Vec::new(),
    };

    let window = spec.resolve_fade_window()?;
    assert!(window.was_clamped);
    assert!((window.compression_ratio - 0.5).abs() < 1.0e-9);
    assert_eq!(window.effective_fade_in_samples, 60);
    assert_eq!(window.effective_fade_out_samples, 40);
    assert_eq!(
        window.effective_fade_in_samples + window.effective_fade_out_samples,
        100
    );
    assert_eq!(window.fade_out_start_sample, 60);

    spec.verify_clip_zero_click_boundaries(&registry, 512, 9.0)?;
    assert_eq!(spec.evaluate_gain_at(0, &registry, 512, 9.0)?, 0.0);
    assert_eq!(spec.evaluate_gain_at(59, &registry, 512, 9.0)?, 1.0);
    assert_eq!(spec.evaluate_gain_at(60, &registry, 512, 9.0)?, 1.0);
    assert_eq!(spec.evaluate_gain_at(99, &registry, 512, 9.0)?, 0.0);
    Ok(())
}

#[test]
fn single_sided_fade_clamping_and_automation_interpolation_work() -> Result<(), GainFadeLutError> {
    let registry = FadeLutRegistry::new();
    let only_in = AudioClipGainEnvelopeSpec {
        clip_duration_samples: 40,
        clip_gain_db: -6.0,
        fade_in_samples: 100,
        fade_out_samples: 0,
        fade_in_curve: FadeCurveKind::Linear,
        fade_out_curve: FadeCurveKind::Linear,
        automation_points: vec![
            GainAutomationPoint {
                sample_offset: 10,
                gain_db: 0.0,
            },
            GainAutomationPoint {
                sample_offset: 30,
                gain_db: 6.0,
            },
        ],
    };
    let in_window = only_in.resolve_fade_window()?;
    assert!(in_window.was_clamped);
    assert_eq!(in_window.effective_fade_in_samples, 40);
    assert_eq!(in_window.effective_fade_out_samples, 0);
    only_in.verify_clip_zero_click_boundaries(&registry, 256, 9.0)?;

    let end_gain = only_in.evaluate_gain_at(39, &registry, 256, 9.0)?;
    let target_end = db_to_linear(-6.0) * db_to_linear(6.0);
    assert!((end_gain - target_end).abs() < 1.0e-6);

    let only_out = AudioClipGainEnvelopeSpec {
        clip_duration_samples: 40,
        clip_gain_db: 0.0,
        fade_in_samples: 0,
        fade_out_samples: 100,
        fade_in_curve: FadeCurveKind::Linear,
        fade_out_curve: FadeCurveKind::EqualPower,
        automation_points: Vec::new(),
    };
    let out_window = only_out.resolve_fade_window()?;
    assert!(out_window.was_clamped);
    assert_eq!(out_window.effective_fade_in_samples, 0);
    assert_eq!(out_window.effective_fade_out_samples, 40);
    assert_eq!(only_out.evaluate_gain_at(0, &registry, 256, 9.0)?, 1.0);
    assert_eq!(only_out.evaluate_gain_at(39, &registry, 256, 9.0)?, 0.0);
    Ok(())
}

#[test]
fn registry_lookup_and_error_diagnostics_are_chinese() -> Result<(), GainFadeLutError> {
    let mut registry = FadeLutRegistry::new();
    registry.prewarm_standard_curves(256, 9.0)?;
    let key = FadeLutKey::from_params(FadeCurveKind::Logarithmic, 256, 9.0)?;
    let found = registry.get(&key);
    assert!(found.is_some());
    if let Some(lut) = found {
        assert!((lut.curvature() - 9.0).abs() < 1.0e-9);
    }

    let errors = [
        FadeCurveLut::build(FadeCurveKind::Linear, 1, 9.0).err(),
        FadeCurveLut::build(FadeCurveKind::Logarithmic, 64, f64::NAN).err(),
        FadeCurveLut::build_default(FadeCurveKind::Linear)?
            .evaluate_fade_in(f64::INFINITY)
            .err(),
        FadeCurveLut::build_default(FadeCurveKind::Linear)?
            .evaluate_fade_out(f64::NAN)
            .err(),
        audit_crossfade_power_conservation(
            &FadeCurveLut::build_default(FadeCurveKind::EqualPower)?,
            &FadeCurveLut::build_default(FadeCurveKind::EqualPower)?,
            1,
            1.0e-4,
        )
        .err(),
        audit_crossfade_power_conservation(
            &FadeCurveLut::build_default(FadeCurveKind::EqualPower)?,
            &FadeCurveLut::build_default(FadeCurveKind::EqualPower)?,
            16,
            0.0,
        )
        .err(),
        AudioClipGainEnvelopeSpec {
            clip_duration_samples: 0,
            clip_gain_db: 0.0,
            fade_in_samples: 0,
            fade_out_samples: 0,
            fade_in_curve: FadeCurveKind::Linear,
            fade_out_curve: FadeCurveKind::Linear,
            automation_points: Vec::new(),
        }
        .validate()
        .err(),
        AudioClipGainEnvelopeSpec {
            clip_duration_samples: 10,
            clip_gain_db: 40.0,
            fade_in_samples: 0,
            fade_out_samples: 0,
            fade_in_curve: FadeCurveKind::Linear,
            fade_out_curve: FadeCurveKind::Linear,
            automation_points: Vec::new(),
        }
        .validate()
        .err(),
        AudioClipGainEnvelopeSpec {
            clip_duration_samples: 10,
            clip_gain_db: 0.0,
            fade_in_samples: 0,
            fade_out_samples: 0,
            fade_in_curve: FadeCurveKind::Linear,
            fade_out_curve: FadeCurveKind::Linear,
            automation_points: vec![GainAutomationPoint {
                sample_offset: 10,
                gain_db: 0.0,
            }],
        }
        .validate()
        .err(),
        AudioClipGainEnvelopeSpec {
            clip_duration_samples: 20,
            clip_gain_db: 0.0,
            fade_in_samples: 0,
            fade_out_samples: 0,
            fade_in_curve: FadeCurveKind::Linear,
            fade_out_curve: FadeCurveKind::Linear,
            automation_points: vec![
                GainAutomationPoint {
                    sample_offset: 8,
                    gain_db: 0.0,
                },
                GainAutomationPoint {
                    sample_offset: 8,
                    gain_db: -3.0,
                },
            ],
        }
        .validate()
        .err(),
        AudioClipGainEnvelopeSpec {
            clip_duration_samples: 10,
            clip_gain_db: 0.0,
            fade_in_samples: 0,
            fade_out_samples: 0,
            fade_in_curve: FadeCurveKind::Linear,
            fade_out_curve: FadeCurveKind::Linear,
            automation_points: Vec::new(),
        }
        .evaluate_gain_at(10, &registry, 256, 9.0)
        .err(),
    ];

    for err_opt in errors {
        assert!(err_opt.is_some());
        if let Some(err) = err_opt {
            let msg = err.to_string();
            assert!(!msg.is_empty());
            assert!(
                msg.chars()
                    .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
            );
        }
    }
    assert_eq!(db_to_linear(-120.0), 0.0);
    assert_eq!(db_to_linear(f64::NAN), 0.0);
    Ok(())
}
