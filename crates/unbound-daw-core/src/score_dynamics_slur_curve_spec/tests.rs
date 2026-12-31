use super::{
    CubicBezierCurve, CurvePoint, DynamicMark, DynamicsSlurSpecError, HairpinKind, HairpinSpanSpec,
    SlurCurveSpec, SlurDirection, SlurEndpointSpec, SlurSplitResult, build_slur_curve,
    compute_slur_height_sp, default_ppq_ticks, default_slur_direction, interpolate_hairpin_cc11,
    interpolate_hairpin_velocity, validate_bezier_geometry, validate_dynamic_placement,
    validate_hairpin_span,
};

#[test]
fn dynamics_marks_are_strictly_monotonic() {
    let marks = [
        DynamicMark::Pp,
        DynamicMark::P,
        DynamicMark::Mp,
        DynamicMark::Mf,
        DynamicMark::F,
        DynamicMark::Ff,
        DynamicMark::Fff,
    ];
    let symbols = ["pp", "p", "mp", "mf", "f", "ff", "fff"];
    for idx in 0..marks.len() {
        assert_eq!(marks[idx].as_symbol(), symbols[idx]);
        let pt = marks[idx].default_expression_point();
        assert_eq!(pt.cc11, marks[idx].cc11_value());
        assert_eq!(pt.velocity, marks[idx].velocity_value());
        if idx > 0 {
            assert!(marks[idx].cc11_value() > marks[idx - 1].cc11_value());
            assert!(marks[idx].velocity_value() > marks[idx - 1].velocity_value());
            assert!(marks[idx].rank() > marks[idx - 1].rank());
        }
    }
    assert_eq!(default_ppq_ticks(), 960);
}

#[test]
fn dynamic_placement_validation_checks_bounds_and_gap() {
    assert!(validate_dynamic_placement(80, 82, 0.40).is_ok());
    assert_eq!(
        validate_dynamic_placement(128, 82, 0.50),
        Err(DynamicsSlurSpecError::InvalidCc11Value { value: 128 })
    );
    assert_eq!(
        validate_dynamic_placement(80, 0, 0.50),
        Err(DynamicsSlurSpecError::InvalidVelocityValue { value: 0 })
    );
    assert_eq!(
        validate_dynamic_placement(80, 82, 0.20),
        Err(DynamicsSlurSpecError::InsufficientDynamicGap {
            gap_sp: 0.20,
            min_gap_sp: 0.40,
        })
    );
}

#[test]
fn hairpin_crescendo_and_diminuendo_constraints_work() {
    let cresc = HairpinSpanSpec {
        kind: HairpinKind::Crescendo,
        start_tick: 0,
        end_tick: 960,
        start_mark: DynamicMark::P,
        end_mark: DynamicMark::F,
        system_index_start: 0,
        system_index_end: 0,
    };
    assert!(validate_hairpin_span(&cresc).is_ok());
    assert_eq!(interpolate_hairpin_cc11(&cresc, 0), Ok(44));
    assert_eq!(interpolate_hairpin_cc11(&cresc, 480), Ok(71));
    assert_eq!(interpolate_hairpin_cc11(&cresc, 960), Ok(98));
    assert_eq!(interpolate_hairpin_velocity(&cresc, 480), Ok(74));

    let dim = HairpinSpanSpec {
        kind: HairpinKind::Diminuendo,
        start_tick: 960,
        end_tick: 1920,
        start_mark: DynamicMark::Ff,
        end_mark: DynamicMark::Mp,
        system_index_start: 0,
        system_index_end: 1,
    };
    assert!(validate_hairpin_span(&dim).is_ok());
    assert_eq!(interpolate_hairpin_cc11(&dim, 1440), Ok(88));
    assert_eq!(interpolate_hairpin_velocity(&dim, 1440), Ok(89));

    let bad_cresc = HairpinSpanSpec {
        kind: HairpinKind::Crescendo,
        start_tick: 0,
        end_tick: 480,
        start_mark: DynamicMark::F,
        end_mark: DynamicMark::F,
        system_index_start: 0,
        system_index_end: 0,
    };
    assert!(matches!(
        validate_hairpin_span(&bad_cresc),
        Err(DynamicsSlurSpecError::CrescendoNotIncreasing { .. })
    ));

    let bad_dim = HairpinSpanSpec {
        kind: HairpinKind::Diminuendo,
        start_tick: 0,
        end_tick: 480,
        start_mark: DynamicMark::Mp,
        end_mark: DynamicMark::F,
        system_index_start: 0,
        system_index_end: 0,
    };
    assert!(matches!(
        validate_hairpin_span(&bad_dim),
        Err(DynamicsSlurSpecError::DiminuendoNotDecreasing { .. })
    ));

    let too_short = HairpinSpanSpec {
        kind: HairpinKind::Crescendo,
        start_tick: 100,
        end_tick: 150,
        start_mark: DynamicMark::P,
        end_mark: DynamicMark::Mp,
        system_index_start: 0,
        system_index_end: 0,
    };
    assert!(matches!(
        validate_hairpin_span(&too_short),
        Err(DynamicsSlurSpecError::HairpinTooShort { .. })
    ));

    assert!(matches!(
        interpolate_hairpin_cc11(&cresc, 1000),
        Err(DynamicsSlurSpecError::TickOutsideHairpin { .. })
    ));
}

#[test]
fn single_system_slur_curve_and_eval_work() {
    assert_eq!(default_slur_direction(true), SlurDirection::Below);
    assert_eq!(default_slur_direction(false), SlurDirection::Above);
    assert_eq!(SlurDirection::Above.flipped(), SlurDirection::Below);

    let spec = SlurCurveSpec {
        start: SlurEndpointSpec {
            system_index: 0,
            anchor_x_sp: 10.0,
            anchor_y_sp: 4.0,
            has_dot: true,
        },
        end: SlurEndpointSpec {
            system_index: 0,
            anchor_x_sp: 20.0,
            anchor_y_sp: 4.0,
            has_dot: false,
        },
        direction: SlurDirection::Above,
        stem_up: false,
        lift_iterations: 1,
    };
    let result = build_slur_curve(&spec, 40.0, 6.0);
    assert!(matches!(result, Ok(SlurSplitResult::Single(_))));
    if let Ok(SlurSplitResult::Single(curve)) = result {
        assert!(validate_bezier_geometry(&curve, SlurDirection::Above).is_ok());
        assert!((curve.p0.x_sp - 10.25).abs() < 1e-9);
        let mid = curve.midpoint();
        assert!(mid.is_ok());
        if let Ok(pt) = mid {
            assert!(pt.y_sp < curve.p0.y_sp);
            assert!(pt.x_sp > curve.p0.x_sp && pt.x_sp < curve.p3.x_sp);
        }
    }
}

#[test]
fn cross_system_slur_splits_into_leading_and_trailing_curves() {
    let spec = SlurCurveSpec {
        start: SlurEndpointSpec {
            system_index: 0,
            anchor_x_sp: 34.0,
            anchor_y_sp: 3.0,
            has_dot: false,
        },
        end: SlurEndpointSpec {
            system_index: 1,
            anchor_x_sp: 14.0,
            anchor_y_sp: 5.0,
            has_dot: true,
        },
        direction: SlurDirection::Below,
        stem_up: true,
        lift_iterations: 2,
    };
    let result = build_slur_curve(&spec, 40.0, 6.0);
    assert!(matches!(result, Ok(SlurSplitResult::CrossSystem { .. })));
    if let Ok(SlurSplitResult::CrossSystem { leading, trailing }) = result {
        assert!(validate_bezier_geometry(&leading, SlurDirection::Below).is_ok());
        assert!(validate_bezier_geometry(&trailing, SlurDirection::Below).is_ok());
        assert!((leading.p3.x_sp - 40.60).abs() < 1e-9);
        assert!((trailing.p0.x_sp - 5.50).abs() < 1e-9);
        assert!((trailing.p3.x_sp - 13.75).abs() < 1e-9);
    }

    let multi = SlurCurveSpec {
        end: SlurEndpointSpec {
            system_index: 2,
            ..spec.end
        },
        ..spec
    };
    assert!(matches!(
        build_slur_curve(&multi, 40.0, 6.0),
        Err(DynamicsSlurSpecError::UnsupportedMultiSystemSlur { .. })
    ));
}

#[test]
fn invalid_bezier_and_error_messages_are_chinese() {
    assert!(compute_slur_height_sp(10.0, 4).is_err());
    assert!(compute_slur_height_sp(0.1, 0).is_err());

    let bad_curve = CubicBezierCurve {
        p0: CurvePoint {
            x_sp: 1.0,
            y_sp: 4.0,
        },
        p1: CurvePoint {
            x_sp: 2.0,
            y_sp: 6.0,
        },
        p2: CurvePoint {
            x_sp: 8.0,
            y_sp: 6.0,
        },
        p3: CurvePoint {
            x_sp: 9.0,
            y_sp: 4.0,
        },
    };
    let err = validate_bezier_geometry(&bad_curve, SlurDirection::Above);
    assert_eq!(
        err,
        Err(DynamicsSlurSpecError::ArcDirectionMismatch {
            direction: SlurDirection::Above,
        })
    );
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("上弧连音线"));
    }
    let bad_eval = bad_curve.eval(1.5);
    assert!(bad_eval.is_err());
}
