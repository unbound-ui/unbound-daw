use super::*;

#[test]
fn dynamic_marks_are_strictly_monotonic() {
    let marks = DynamicMark::all();
    for window in marks.windows(2) {
        assert!(window[0].level() < window[1].level());
        assert!(window[0].base_velocity() < window[1].base_velocity());
        assert!(window[0].base_cc11() < window[1].base_cc11());
    }
    for mark in marks {
        let parsed = DynamicMark::from_code(mark.code());
        assert_eq!(parsed, Ok(mark));
    }
    assert!(matches!(
        DynamicMark::from_code("sfz"),
        Err(DynamicSpecError::UnknownDynamicCode(_))
    ));
}

#[test]
fn default_tables_match_all_eight_marks() {
    let vel_table = default_mark_velocity_table();
    let cc11_table = default_mark_cc11_table();
    assert_eq!(vel_table.len(), 8);
    assert_eq!(cc11_table.len(), 8);
    assert_eq!(vel_table.get(&DynamicMark::Ppp), Some(&16));
    assert_eq!(vel_table.get(&DynamicMark::Fff), Some(&127));
    assert_eq!(cc11_table.get(&DynamicMark::Ppp), Some(&24));
    assert_eq!(cc11_table.get(&DynamicMark::Fff), Some(&127));
}

#[test]
fn hairpin_slopes_and_validation() {
    let cresc = HairpinSpec {
        id: 1,
        kind: HairpinKind::Crescendo,
        start_beat: 0.0,
        end_beat: 4.0,
        start_dynamic: DynamicMark::P,
        end_dynamic: DynamicMark::F,
        curve: SlopeCurve::Linear,
    };
    assert_eq!(cresc.validate(), Ok(()));
    assert_eq!(cresc.kind.label(), "渐强");
    let v_slope = cresc.velocity_slope_per_beat();
    assert!(matches!(v_slope, Ok(s) if (s - 11.75).abs() < 1e-6));
    let c_slope = cresc.cc11_slope_per_beat();
    assert!(matches!(c_slope, Ok(s) if (s - 12.0).abs() < 1e-6));

    let bad_dir = HairpinSpec {
        id: 2,
        kind: HairpinKind::Crescendo,
        start_beat: 0.0,
        end_beat: 4.0,
        start_dynamic: DynamicMark::F,
        end_dynamic: DynamicMark::P,
        curve: SlopeCurve::Linear,
    };
    assert_eq!(
        bad_dir.validate(),
        Err(DynamicSpecError::HairpinDirectionMismatch)
    );

    let bad_range = HairpinSpec {
        id: 3,
        kind: HairpinKind::Decrescendo,
        start_beat: 4.0,
        end_beat: 2.0,
        start_dynamic: DynamicMark::F,
        end_dynamic: DynamicMark::P,
        curve: SlopeCurve::Linear,
    };
    assert_eq!(
        bad_range.validate(),
        Err(DynamicSpecError::InvalidBeatRange)
    );

    let nan_beat = HairpinSpec {
        id: 4,
        kind: HairpinKind::Crescendo,
        start_beat: f64::NAN,
        end_beat: 2.0,
        start_dynamic: DynamicMark::P,
        end_dynamic: DynamicMark::F,
        curve: SlopeCurve::Linear,
    };
    assert_eq!(nan_beat.validate(), Err(DynamicSpecError::NonFiniteBeat));
}

#[test]
fn slope_curves_honor_endpoints_and_shape() {
    let curves = [
        SlopeCurve::Linear,
        SlopeCurve::EaseIn,
        SlopeCurve::EaseOut,
        SlopeCurve::SCurve,
        SlopeCurve::Exponential,
    ];
    for curve in curves {
        assert!((curve.sample(0.0) - 0.0).abs() < 1e-6);
        assert!((curve.sample(1.0) - 1.0).abs() < 1e-6);
        assert!((curve.sample(f64::NAN) - 0.0).abs() < 1e-6);
    }
    assert!(SlopeCurve::EaseIn.sample(0.5) < SlopeCurve::Linear.sample(0.5));
    assert!(SlopeCurve::EaseOut.sample(0.5) > SlopeCurve::Linear.sample(0.5));
    assert!((SlopeCurve::SCurve.sample(0.5) - 0.5).abs() < 1e-6);
}

#[test]
fn interpolate_and_build_cc11_events() {
    let config = VelocityMappingConfig {
        cc11_resolution_steps: 4,
        ..VelocityMappingConfig::default()
    };
    let decresc = HairpinSpec {
        id: 10,
        kind: HairpinKind::Decrescendo,
        start_beat: 2.0,
        end_beat: 6.0,
        start_dynamic: DynamicMark::Ff,
        end_dynamic: DynamicMark::Pp,
        curve: SlopeCurve::SCurve,
    };
    let mid = interpolate_hairpin(&decresc, 4.0, &config);
    assert!(matches!(mid, Ok(ref p) if p.velocity == 73 && p.cc11 == 78));

    let events = build_cc11_events(&decresc, &config);
    assert!(events.is_ok());
    if let Ok(list) = events {
        assert_eq!(list.len(), 17);
        assert_eq!(list.first().map(|e| e.controller), Some(11));
        assert_eq!(list.first().map(|e| e.value), Some(116));
        assert_eq!(list.last().map(|e| e.value), Some(40));
    }
}

#[test]
fn track_spec_evaluates_marks_and_rejects_overlap() {
    let mut track = match DynamicTrackSpec::new(VelocityMappingConfig::default()) {
        Ok(t) => t,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(track.evaluate_at(0.0), Err(DynamicSpecError::EmptyTrack));
    assert_eq!(track.add_mark(0.0, DynamicMark::Pp), Ok(()));
    assert_eq!(track.add_mark(8.0, DynamicMark::Ff), Ok(()));
    assert_eq!(
        track.add_hairpin(HairpinSpec {
            id: 1,
            kind: HairpinKind::Crescendo,
            start_beat: 2.0,
            end_beat: 6.0,
            start_dynamic: DynamicMark::Pp,
            end_dynamic: DynamicMark::F,
            curve: SlopeCurve::Linear,
        }),
        Ok(())
    );
    assert_eq!(
        track.add_hairpin(HairpinSpec {
            id: 1,
            kind: HairpinKind::Crescendo,
            start_beat: 6.0,
            end_beat: 8.0,
            start_dynamic: DynamicMark::F,
            end_dynamic: DynamicMark::Ff,
            curve: SlopeCurve::Linear,
        }),
        Err(DynamicSpecError::DuplicateHairpinId(1))
    );
    assert_eq!(
        track.add_hairpin(HairpinSpec {
            id: 2,
            kind: HairpinKind::Decrescendo,
            start_beat: 5.0,
            end_beat: 7.0,
            start_dynamic: DynamicMark::F,
            end_dynamic: DynamicMark::P,
            curve: SlopeCurve::Linear,
        }),
        Err(DynamicSpecError::OverlappingHairpins {
            first_id: 1,
            second_id: 2
        })
    );

    let p0 = track.evaluate_at(1.0);
    assert!(matches!(p0, Ok(ref p) if p.velocity == 33 && p.cc11 == 40));
    let p_mid = track.evaluate_at(4.0);
    assert!(matches!(p_mid, Ok(ref p) if p.velocity == 65 && p.cc11 == 72));
    let p_end = track.evaluate_at(8.5);
    assert!(matches!(p_end, Ok(ref p) if p.velocity == 112 && p.cc11 == 116));

    let usage = track.summarize_dynamic_usage();
    assert_eq!(usage.get(&DynamicMark::Pp), Some(&2));
    assert_eq!(usage.get(&DynamicMark::F), Some(&1));
    assert_eq!(usage.get(&DynamicMark::Ff), Some(&1));
    let ids = track.affected_hairpin_ids();
    assert_eq!(ids.len(), 1);
    assert!(ids.contains(&1));
}

#[test]
fn config_validation_and_error_messages_are_chinese() {
    let bad_vel = VelocityMappingConfig {
        min_velocity: 0,
        ..VelocityMappingConfig::default()
    };
    assert_eq!(
        bad_vel.validate(),
        Err(DynamicSpecError::InvalidVelocityBounds)
    );
    let bad_cc11 = VelocityMappingConfig {
        min_cc11: 100,
        max_cc11: 50,
        ..VelocityMappingConfig::default()
    };
    assert_eq!(
        bad_cc11.validate(),
        Err(DynamicSpecError::InvalidCc11Bounds)
    );
    let bad_steps = VelocityMappingConfig {
        cc11_resolution_steps: 0,
        ..VelocityMappingConfig::default()
    };
    assert_eq!(
        bad_steps.validate(),
        Err(DynamicSpecError::InvalidResolutionSteps)
    );

    let errors = [
        DynamicSpecError::InvalidBeatRange,
        DynamicSpecError::NonFiniteBeat,
        DynamicSpecError::HairpinDirectionMismatch,
        DynamicSpecError::UnknownDynamicCode("xx".to_string()),
        DynamicSpecError::InvalidVelocityBounds,
        DynamicSpecError::InvalidCc11Bounds,
        DynamicSpecError::InvalidResolutionSteps,
        DynamicSpecError::DuplicateHairpinId(7),
        DynamicSpecError::OverlappingHairpins {
            first_id: 1,
            second_id: 2,
        },
        DynamicSpecError::EmptyTrack,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
