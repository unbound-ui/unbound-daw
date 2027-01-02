use std::collections::BTreeSet;

use super::{
    NoteRepeatDivision, NoteRepeatRatchetError, NoteRepeatRatchetSpec, PressureBreakpoint,
    PressureCurve, PressureSample, PressureSource, RatchetPattern, RepeatPlanEngine,
    SpecPresetRegistry, VelocityCurveKind,
};

#[test]
fn division_pulses_and_triplet_flags() {
    assert_eq!(NoteRepeatDivision::Quarter.pulses_per_repeat(480), Ok(480));
    assert_eq!(NoteRepeatDivision::Eighth.pulses_per_repeat(480), Ok(240));
    assert_eq!(
        NoteRepeatDivision::Sixteenth.pulses_per_repeat(480),
        Ok(120)
    );
    assert_eq!(
        NoteRepeatDivision::TripletEighth.pulses_per_repeat(480),
        Ok(160)
    );
    assert!(NoteRepeatDivision::TripletSixteenth.is_triplet());
    assert!(!NoteRepeatDivision::Sixteenth.is_triplet());
    assert_eq!(
        NoteRepeatDivision::Custom(16).pulses_per_repeat(480),
        Ok(120)
    );
    assert_eq!(
        NoteRepeatDivision::Custom(0).pulses_per_repeat(480),
        Err(NoteRepeatRatchetError::InvalidSubdivision(0))
    );
    assert_eq!(
        NoteRepeatDivision::Quarter.pulses_per_repeat(12),
        Err(NoteRepeatRatchetError::InvalidPpq(12))
    );
}

#[test]
fn pressure_source_resolution_and_clamping() {
    assert_eq!(
        PressureSource::ChannelAftertouch.resolve(80, 10, 20, 30),
        80
    );
    assert_eq!(PressureSource::PolyAftertouch.resolve(80, 105, 20, 30), 105);
    assert_eq!(PressureSource::ModWheelCc1.resolve(80, 10, 120, 30), 120);
    assert_eq!(PressureSource::ExpressionCc11.resolve(80, 10, 20, 99), 99);
    assert_eq!(PressureSource::CombinedMax.resolve(40, 127, 60, 100), 127);
    assert_eq!(PressureSource::CombinedMax.resolve(200, 10, 20, 30), 127);
}

#[test]
fn pressure_curve_interpolation_and_validation() {
    let curve = PressureCurve::linear_default();
    let low = curve.evaluate(0);
    assert!(low.is_ok());
    if let Ok(eval) = low {
        assert!((eval.velocity_scale - 0.65).abs() < 1e-6);
        assert_eq!(eval.extra_ratchet, 0);
    }

    let mid = curve.evaluate(64);
    assert!(mid.is_ok());
    if let Ok(eval) = mid {
        assert!((eval.velocity_scale - 1.0).abs() < 1e-6);
        assert!((eval.gate_scale - 1.0).abs() < 1e-6);
    }

    let high = curve.evaluate(127);
    assert!(high.is_ok());
    if let Ok(eval) = high {
        assert!((eval.velocity_scale - 1.35).abs() < 1e-6);
        assert_eq!(eval.extra_ratchet, 2);
    }

    assert_eq!(
        PressureCurve::new(Vec::new()),
        Err(NoteRepeatRatchetError::EmptyPressureCurve)
    );

    let bp1 = PressureBreakpoint::new(60, 1.0, 1.0, 0);
    let bp2 = PressureBreakpoint::new(60, 1.2, 1.0, 1);
    assert!(bp1.is_ok());
    assert!(bp2.is_ok());
    if let (Ok(a), Ok(b)) = (bp1, bp2) {
        assert_eq!(
            PressureCurve::new(vec![a, b]),
            Err(NoteRepeatRatchetError::InvalidCurveOrder)
        );
    }
}

#[test]
fn velocity_curve_mapping_and_gate_clamping() {
    let spec_res = NoteRepeatRatchetSpec::default_spec(9, 42, 90);
    assert!(spec_res.is_ok());
    if let Ok(mut spec) = spec_res {
        let low_vel = spec.map_velocity(0, 0, false);
        let high_vel = spec.map_velocity(127, 0, true);
        assert!(low_vel.is_ok());
        assert!(high_vel.is_ok());
        if let (Ok(lv), Ok(hv)) = (low_vel, high_vel) {
            assert!(hv > lv);
        }

        let gate_low = spec.map_gate_ratio(0);
        let gate_high = spec.map_gate_ratio(127);
        assert!(gate_low.is_ok());
        assert!(gate_high.is_ok());
        if let (Ok(gl), Ok(gh)) = (gate_low, gate_high) {
            assert!(gl >= spec.min_gate_ratio);
            assert!(gh <= spec.max_gate_ratio);
            assert!(gh >= gl);
        }

        spec.velocity_curve = VelocityCurveKind::Fixed(100);
        let fixed_vel = spec.map_velocity(64, 0, false);
        assert_eq!(fixed_vel, Ok(100));
    }
}

#[test]
fn plan_window_generates_ratchet_events_and_summary() {
    let spec_res = NoteRepeatRatchetSpec::default_spec(9, 38, 100);
    assert!(spec_res.is_ok());
    if let Ok(mut spec) = spec_res {
        spec.division = NoteRepeatDivision::Eighth;
        spec.ratchet_pattern = RatchetPattern {
            subdivisions: 2,
            gate_ratio: 0.70,
            swing_ratio: 0.54,
            velocity_decay: 0.85,
            accent_mask: BTreeSet::from([0]),
            muted_mask: BTreeSet::new(),
        };
        let samples = vec![
            PressureSample {
                tick: 0,
                pressure: 20,
            },
            PressureSample {
                tick: 480,
                pressure: 125,
            },
        ];
        let plan_res = RepeatPlanEngine::plan_window(&spec, 480, 0, 960, &samples, 64);
        assert!(plan_res.is_ok());
        if let Ok(events) = plan_res {
            assert!(!events.is_empty());
            for ev in &events {
                assert!(ev.duration_ticks >= 1);
                assert!(ev.end_tick > ev.start_tick);
                assert!(ev.velocity >= 1 && ev.velocity <= 127);
                assert!(
                    ev.gate_ratio >= spec.min_gate_ratio && ev.gate_ratio <= spec.max_gate_ratio
                );
            }
            let summary = RepeatPlanEngine::summarize(&events);
            assert_eq!(summary.event_count, events.len());
            assert!(summary.ratchet_peak >= 2);
            assert!(summary.span_ticks > 0);
        }
    }
}

#[test]
fn preset_registry_lifecycle_and_chinese_errors() {
    let reg_res = SpecPresetRegistry::with_standard_presets();
    assert!(reg_res.is_ok());
    if let Ok(mut registry) = reg_res {
        assert_eq!(registry.len(), 4);
        assert!(!registry.is_empty());
        assert!(registry.get("hihat_roll").is_ok());
        assert_eq!(
            registry.get("unknown_preset").err(),
            Some(NoteRepeatRatchetError::ProfileNotFound(
                "unknown_preset".to_string()
            ))
        );
        if let Ok(err) = registry.get("unknown_preset").err().ok_or(()) {
            let text = err.to_string();
            assert!(text.contains("未找到"));
        }
        let removed = registry.remove("pad_pulse");
        assert!(removed.is_ok());
        assert_eq!(registry.len(), 3);
    }
}

#[test]
fn ticks_to_millis_and_sample_order_validation() {
    let ms = RepeatPlanEngine::ticks_to_millis(480, 480, 120.0);
    assert!(ms.is_ok());
    if let Ok(value) = ms {
        assert!((value - 500.0).abs() < 1e-6);
    }
    assert_eq!(
        RepeatPlanEngine::ticks_to_millis(480, 480, 10.0),
        Err(NoteRepeatRatchetError::InvalidBpm(10.0))
    );
    let bad_samples = vec![
        PressureSample {
            tick: 240,
            pressure: 40,
        },
        PressureSample {
            tick: 120,
            pressure: 60,
        },
    ];
    assert_eq!(
        RepeatPlanEngine::validate_samples(&bad_samples),
        Err(NoteRepeatRatchetError::InvalidSampleOrder)
    );
}
