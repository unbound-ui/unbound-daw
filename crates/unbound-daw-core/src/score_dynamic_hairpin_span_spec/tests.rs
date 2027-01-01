use super::{
    DynamicHairpinError, DynamicLevel, DynamicMarking, HairpinCurve, HairpinEngravingConfig,
    HairpinKind, HairpinSpanSpec, HairpinTip, ObstacleRect, SystemBreakSpec,
    align_hairpin_with_dynamics, build_dynamic_timeline_envelope, build_gain_envelope,
    db_to_linear_gain, db_to_midi_cc11, evaluate_hairpin_cc11_at, evaluate_hairpin_db_at,
    evaluate_hairpin_gain_at, layout_hairpin_geometry, linear_gain_to_db, sample_gain_envelope,
    sample_hairpin_curve, split_hairpin_across_systems, validate_unique_hairpin_ids,
};

fn sample_crescendo() -> HairpinSpanSpec {
    HairpinSpanSpec {
        id: 1,
        staff_index: 0,
        voice_index: 0,
        kind: HairpinKind::Crescendo,
        curve: HairpinCurve::Linear,
        start_tip: HairpinTip::Closed,
        end_tip: HairpinTip::Closed,
        start_tick: 960,
        end_tick: 2880,
        start_x_sp: 4.0,
        end_x_sp: 16.0,
        start_db: -18.0,
        end_db: -2.0,
        opening_aperture_sp: 1.2,
        above_staff: false,
        base_clearance_sp: 0.6,
    }
}

fn sample_diminuendo() -> HairpinSpanSpec {
    HairpinSpanSpec {
        id: 2,
        staff_index: 0,
        voice_index: 0,
        kind: HairpinKind::Diminuendo,
        curve: HairpinCurve::SCurve,
        start_tip: HairpinTip::Closed,
        end_tip: HairpinTip::NienteCircle { radius_sp: 0.3 },
        start_tick: 2880,
        end_tick: 4800,
        start_x_sp: 16.0,
        end_x_sp: 28.0,
        start_db: -2.0,
        end_db: -30.0,
        opening_aperture_sp: 1.4,
        above_staff: true,
        base_clearance_sp: 0.5,
    }
}

#[test]
fn dynamic_level_parse_and_round_trip() {
    let levels = [
        DynamicLevel::Ppp,
        DynamicLevel::Pp,
        DynamicLevel::P,
        DynamicLevel::Mp,
        DynamicLevel::Mf,
        DynamicLevel::F,
        DynamicLevel::Ff,
        DynamicLevel::Fff,
        DynamicLevel::Fp,
        DynamicLevel::Sfz,
        DynamicLevel::Rfz,
        DynamicLevel::SubitoP,
        DynamicLevel::SubitoF,
    ];
    for level in levels {
        let parsed = DynamicLevel::parse_symbol(level.symbol());
        assert_eq!(parsed, Ok(level));
        assert!(!level.label_zh().is_empty());
        assert!(level.base_width_sp() > 0.0);
        assert!(level.default_velocity() <= 127);
        assert!(level.default_midi_cc11() <= 127);
    }
    assert!(DynamicLevel::Sfz.is_instant_accent());
    assert!(!DynamicLevel::Mf.is_instant_accent());
    assert_eq!(
        DynamicLevel::parse_symbol("SUB.P"),
        Ok(DynamicLevel::SubitoP)
    );
    let err = DynamicLevel::parse_symbol("xyz");
    assert!(matches!(
        err,
        Err(DynamicHairpinError::InvalidDynamicSymbol(_))
    ));
}

#[test]
fn hairpin_validation_rejects_bad_ranges() {
    let mut bad_tick = sample_crescendo();
    bad_tick.end_tick = bad_tick.start_tick;
    assert!(matches!(
        bad_tick.validate(),
        Err(DynamicHairpinError::InvalidSpanTicks { .. })
    ));

    let mut bad_x = sample_crescendo();
    bad_x.end_x_sp = bad_x.start_x_sp;
    assert!(matches!(
        bad_x.validate(),
        Err(DynamicHairpinError::InvalidSpanX { .. })
    ));

    let mut bad_cresc = sample_crescendo();
    bad_cresc.start_db = 0.0;
    bad_cresc.end_db = -12.0;
    assert!(matches!(
        bad_cresc.validate(),
        Err(DynamicHairpinError::InvalidCrescendoRange { .. })
    ));

    let mut bad_dim = sample_diminuendo();
    bad_dim.start_db = -20.0;
    bad_dim.end_db = -4.0;
    assert!(matches!(
        bad_dim.validate(),
        Err(DynamicHairpinError::InvalidDiminuendoRange { .. })
    ));

    let mut bad_aperture = sample_crescendo();
    bad_aperture.opening_aperture_sp = 5.0;
    assert!(matches!(
        bad_aperture.validate(),
        Err(DynamicHairpinError::InvalidOpeningAperture(_))
    ));

    let dup = [sample_crescendo(), sample_crescendo()];
    assert!(matches!(
        validate_unique_hairpin_ids(&dup),
        Err(DynamicHairpinError::DuplicateSpanId(1))
    ));
}

#[test]
fn curve_and_gain_conversions_stay_bounded() {
    let lin_mid = sample_hairpin_curve(HairpinCurve::Linear, 0.5);
    assert_eq!(lin_mid, Ok(0.5));

    let exp_mid = sample_hairpin_curve(HairpinCurve::Exponential { exponent: 2.0 }, 0.5);
    assert_eq!(exp_mid, Ok(0.25));

    let log_mid = sample_hairpin_curve(HairpinCurve::Logarithmic { exponent: 2.0 }, 0.5);
    assert_eq!(log_mid, Ok(0.75));

    let s_mid = sample_hairpin_curve(HairpinCurve::SCurve, 0.5);
    assert_eq!(s_mid, Ok(0.5));

    let bad_exp = sample_hairpin_curve(HairpinCurve::Exponential { exponent: 9.0 }, 0.5);
    assert!(matches!(
        bad_exp,
        Err(DynamicHairpinError::InvalidCurveExponent(_))
    ));

    let gain = db_to_linear_gain(-6.0);
    assert!(gain.is_ok());
    if let Ok(g) = gain {
        let back = linear_gain_to_db(g);
        assert!(back.is_ok());
        if let Ok(db) = back {
            assert!((db + 6.0).abs() < 1.0e-6);
        }
    }

    assert_eq!(db_to_midi_cc11(-60.0), Ok(0));
    assert_eq!(db_to_midi_cc11(12.0), Ok(127));
}

#[test]
fn layout_lifts_above_and_below_obstacles() {
    let cfg = HairpinEngravingConfig::default();
    let cresc = sample_crescendo();
    let clear = layout_hairpin_geometry(&cresc, &[], &cfg);
    assert!(clear.is_ok());
    if let Ok(geom) = clear {
        assert_eq!(geom.lift_applied_sp, 0.0);
        assert!(!geom.collided_after_lift);
        assert!((geom.upper_line.y1_sp - geom.lower_line.y1_sp).abs() < 1.0e-9);
        assert!(
            (geom.lower_line.y2_sp - geom.upper_line.y2_sp - cresc.opening_aperture_sp).abs()
                < 1.0e-9
        );
    }

    let blocker = ObstacleRect {
        min_x_sp: 6.0,
        min_y_sp: 5.5,
        max_x_sp: 12.0,
        max_y_sp: 6.9,
    };
    let lifted = layout_hairpin_geometry(&cresc, &[blocker], &cfg);
    assert!(lifted.is_ok());
    if let Ok(geom) = lifted {
        assert!(geom.lift_applied_sp > 0.0);
        assert!(!geom.collided_after_lift);
        assert!(geom.min_y_sp >= blocker.max_y_sp);
    }

    let dim = sample_diminuendo();
    let dim_geom = layout_hairpin_geometry(&dim, &[], &cfg);
    assert!(dim_geom.is_ok());
    if let Ok(geom) = dim_geom {
        assert!(geom.niente_center.is_some());
        assert!(geom.baseline_y_sp < 0.0);
    }
}

#[test]
fn align_hairpin_respects_adjacent_dynamic_markings() {
    let cfg = HairpinEngravingConfig::default();
    let cresc = sample_crescendo();
    let start_mark = DynamicMarking {
        id: 10,
        tick: 960,
        x_sp: 4.0,
        staff_index: 0,
        voice_index: 0,
        level: DynamicLevel::P,
        custom_db: None,
        custom_cc11: None,
        above_staff: false,
    };
    let end_mark = DynamicMarking {
        id: 11,
        tick: 2880,
        x_sp: 16.0,
        staff_index: 0,
        voice_index: 0,
        level: DynamicLevel::F,
        custom_db: None,
        custom_cc11: None,
        above_staff: false,
    };
    let aligned = align_hairpin_with_dynamics(&cresc, Some(&start_mark), Some(&end_mark), &cfg);
    assert!(aligned.is_ok());
    if let Ok(a) = aligned {
        assert!(a.start_x_sp > cresc.start_x_sp);
        assert!(a.end_x_sp < cresc.end_x_sp);
    }

    let mut wrong_staff = start_mark;
    wrong_staff.staff_index = 2;
    assert_eq!(
        align_hairpin_with_dynamics(&cresc, Some(&wrong_staff), None, &cfg),
        Err(DynamicHairpinError::MismatchedStaffOrVoice)
    );
}

#[test]
fn split_across_systems_produces_open_continuations() {
    let cfg = HairpinEngravingConfig::default();
    let cresc = sample_crescendo();
    let systems = [
        SystemBreakSpec {
            system_index: 0,
            start_tick: 0,
            end_tick: 1920,
            start_x_sp: 0.0,
            end_x_sp: 40.0,
        },
        SystemBreakSpec {
            system_index: 1,
            start_tick: 1920,
            end_tick: 3840,
            start_x_sp: 0.0,
            end_x_sp: 40.0,
        },
    ];
    let segs = split_hairpin_across_systems(&cresc, &systems, &cfg);
    assert!(segs.is_ok());
    if let Ok(parts) = segs {
        assert_eq!(parts.len(), 2);
        assert!(!parts[0].continues_from_prev);
        assert!(parts[0].continues_to_next);
        assert!((parts[0].end_x_sp - (40.0 + cfg.break_tail_extend_sp)).abs() < 1.0e-9);
        assert!(parts[1].continues_from_prev);
        assert!(!parts[1].continues_to_next);
        assert!((parts[1].start_x_sp - (0.0 - cfg.break_lead_in_sp)).abs() < 1.0e-9);
        assert!((parts[0].end_aperture_sp - parts[1].start_aperture_sp).abs() < 1.0e-9);
        assert!((parts[0].end_db - parts[1].start_db).abs() < 1.0e-9);
    }
}

#[test]
fn gain_envelope_sampling_and_timeline_merge() {
    let cresc = sample_crescendo();
    let dim = sample_diminuendo();

    let mid_db = evaluate_hairpin_db_at(&cresc, 1920);
    assert_eq!(mid_db, Ok(-10.0));
    assert!(evaluate_hairpin_gain_at(&cresc, 1920).is_ok());
    assert!(evaluate_hairpin_cc11_at(&cresc, 1920).is_ok());

    let env = build_gain_envelope(&cresc, 480);
    assert!(env.is_ok());
    if let Ok(e) = env {
        assert_eq!(e.points.len(), 5);
        let sample = sample_gain_envelope(&e, 1440);
        assert!(sample.is_ok());
        if let Ok(g) = sample {
            assert!(g > 0.0 && g < 1.0);
        }
    }

    let mark = DynamicMarking {
        id: 20,
        tick: 0,
        x_sp: 0.0,
        staff_index: 0,
        voice_index: 0,
        level: DynamicLevel::Pp,
        custom_db: None,
        custom_cc11: None,
        above_staff: false,
    };
    let timeline = build_dynamic_timeline_envelope(&[mark], &[cresc, dim], 480);
    assert!(timeline.is_ok());
    if let Ok(tl) = timeline {
        assert!(tl.points.len() >= 9);
        assert_eq!(tl.points[0].tick, 0);
        assert_eq!(tl.points[tl.points.len() - 1].tick, 4800);
    }

    let err_msg = format!("{}", DynamicHairpinError::InvalidStepTicks(0));
    assert!(err_msg.contains("包络采样步长"));
}
