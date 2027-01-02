use super::{
    ApertureInterpolation, DynamicAnchor, DynamicMarkingKind, HairpinConfig, HairpinKind,
    HairpinSpec, HairpinSpecError, HairpinTipStyle, ObstacleKind, StaffObstacle, SystemSegmentSpan,
    align_dynamic_baselines, build_score_hairpin_layout, compute_hairpin_aperture,
    resolve_dynamic_hairpin_clearance, split_hairpin_across_systems,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn test_crescendo_diminuendo_and_niente_aperture() {
    let config = HairpinConfig::default();

    let cresc = HairpinSpec {
        id: String::from("h1"),
        kind: HairpinKind::Crescendo,
        start_beat: 0.0,
        end_beat: 4.0,
        raw_start_x_sp: 2.0,
        raw_end_x_sp: 14.0,
        start_tip: HairpinTipStyle::NienteCircle,
        end_tip: HairpinTipStyle::ClosedTip,
        start_dynamic: Some(DynamicMarkingKind::Pp),
        end_dynamic: Some(DynamicMarkingKind::Ff),
        explicit_aperture_ratio: None,
        preferred_baseline_y_sp: None,
    };
    let cresc_res = match compute_hairpin_aperture(&cresc, &config) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&err),
    };
    assert!(approx_eq(cresc_res.start_aperture_sp, 0.0, 1e-6));
    assert!(cresc_res.end_aperture_sp > config.base_aperture_sp);
    assert!(cresc_res.has_niente_start);
    assert!(!cresc_res.has_niente_end);
    assert!(approx_eq(
        cresc_res.niente_radius_sp,
        config.niente_radius_sp,
        1e-6
    ));
    assert!(cresc_res.niente_circle_center_offset_sp > config.niente_radius_sp);

    let dim = HairpinSpec {
        id: String::from("h2"),
        kind: HairpinKind::Diminuendo,
        start_beat: 4.0,
        end_beat: 8.0,
        raw_start_x_sp: 16.0,
        raw_end_x_sp: 28.0,
        start_tip: HairpinTipStyle::ClosedTip,
        end_tip: HairpinTipStyle::NienteCircle,
        start_dynamic: Some(DynamicMarkingKind::Mf),
        end_dynamic: Some(DynamicMarkingKind::Mp),
        explicit_aperture_ratio: None,
        preferred_baseline_y_sp: None,
    };
    let dim_res = match compute_hairpin_aperture(&dim, &config) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&err),
    };
    assert!(dim_res.start_aperture_sp > 0.0);
    assert!(approx_eq(dim_res.end_aperture_sp, 0.0, 1e-6));
    assert!(!dim_res.has_niente_start);
    assert!(dim_res.has_niente_end);
}

#[test]
fn test_flared_open_and_explicit_ratio_bounds() {
    let config = HairpinConfig::default();
    let flared = HairpinSpec {
        id: String::from("h_flare"),
        kind: HairpinKind::Crescendo,
        start_beat: 0.0,
        end_beat: 8.0,
        raw_start_x_sp: 0.0,
        raw_end_x_sp: 20.0,
        start_tip: HairpinTipStyle::ClosedTip,
        end_tip: HairpinTipStyle::FlaredOpen,
        start_dynamic: Some(DynamicMarkingKind::P),
        end_dynamic: Some(DynamicMarkingKind::Fff),
        explicit_aperture_ratio: Some(1.2),
        preferred_baseline_y_sp: None,
    };
    let res = match compute_hairpin_aperture(&flared, &config) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&err),
    };
    assert!(res.end_aperture_sp > config.max_aperture_sp * 0.99);
    assert!(res.end_aperture_sp <= config.max_aperture_sp * 1.25 + 1e-6);

    let bad = HairpinSpec {
        explicit_aperture_ratio: Some(3.0),
        ..flared
    };
    let err = compute_hairpin_aperture(&bad, &config).err();
    assert!(matches!(
        err,
        Some(HairpinSpecError::InvalidParameter { .. })
    ));
}

#[test]
fn test_dynamic_baseline_alignment_and_minimum_gap() {
    let config = HairpinConfig::default();
    let dynamics = vec![
        DynamicAnchor {
            id: String::from("d_pp"),
            kind: DynamicMarkingKind::Pp,
            system_index: 0,
            center_x_sp: 2.0,
            raw_baseline_y_sp: 6.0,
        },
        DynamicAnchor {
            id: String::from("d_mp"),
            kind: DynamicMarkingKind::Mp,
            system_index: 0,
            center_x_sp: 3.5,
            raw_baseline_y_sp: 7.4,
        },
        DynamicAnchor {
            id: String::from("d_mf"),
            kind: DynamicMarkingKind::Mf,
            system_index: 0,
            center_x_sp: 12.0,
            raw_baseline_y_sp: 6.5,
        },
        DynamicAnchor {
            id: String::from("d_ff"),
            kind: DynamicMarkingKind::Ff,
            system_index: 0,
            center_x_sp: 20.0,
            raw_baseline_y_sp: 6.2,
        },
    ];

    let aligned = match align_dynamic_baselines(&dynamics, &config) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&err),
    };
    assert_eq!(aligned.len(), 4);
    let base_y = aligned[0].aligned_baseline_y_sp;
    assert!(approx_eq(base_y, 7.4, 1e-6));
    for item in &aligned {
        assert!(approx_eq(item.aligned_baseline_y_sp, base_y, 1e-6));
    }
    let gap_01 = aligned[1].left_x_sp - aligned[0].right_x_sp;
    assert!(gap_01 >= config.min_dynamic_gap_sp - 1e-6);
    assert!(aligned[1].gap_adjusted_dx_sp > 0.0);
}

#[test]
fn test_dynamic_hairpin_clearance_and_insufficient_span() {
    let config = HairpinConfig::default();
    let dynamics = vec![
        DynamicAnchor {
            id: String::from("d1"),
            kind: DynamicMarkingKind::Pp,
            system_index: 0,
            center_x_sp: 2.0,
            raw_baseline_y_sp: 6.5,
        },
        DynamicAnchor {
            id: String::from("d2"),
            kind: DynamicMarkingKind::Ff,
            system_index: 0,
            center_x_sp: 16.0,
            raw_baseline_y_sp: 6.5,
        },
    ];
    let aligned = match align_dynamic_baselines(&dynamics, &config) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&err),
    };

    let spec = HairpinSpec {
        id: String::from("h_clear"),
        kind: HairpinKind::Crescendo,
        start_beat: 0.0,
        end_beat: 4.0,
        raw_start_x_sp: 2.5,
        raw_end_x_sp: 15.5,
        start_tip: HairpinTipStyle::NienteCircle,
        end_tip: HairpinTipStyle::ClosedTip,
        start_dynamic: Some(DynamicMarkingKind::Pp),
        end_dynamic: Some(DynamicMarkingKind::Ff),
        explicit_aperture_ratio: None,
        preferred_baseline_y_sp: None,
    };
    let adj = match resolve_dynamic_hairpin_clearance(
        &spec,
        Some(&aligned[0]),
        Some(&aligned[1]),
        &config,
    ) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&err),
    };
    assert!(adj.left_clearance_sp >= config.min_dynamic_gap_sp - 1e-6);
    assert!(adj.right_clearance_sp >= config.min_dynamic_gap_sp - 1e-6);
    assert!(adj.shifted_start_sp > 0.0);
    assert!(adj.shifted_end_sp < 0.0);

    let tight = HairpinSpec {
        id: String::from("h_tight"),
        raw_start_x_sp: 2.5,
        raw_end_x_sp: 5.0,
        ..spec
    };
    let tight_dyn = DynamicAnchor {
        id: String::from("d_close"),
        kind: DynamicMarkingKind::Ff,
        system_index: 0,
        center_x_sp: 5.2,
        raw_baseline_y_sp: 6.5,
    };
    let tight_aligned = match align_dynamic_baselines(&[dynamics[0].clone(), tight_dyn], &config) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&err),
    };
    let err = resolve_dynamic_hairpin_clearance(
        &tight,
        Some(&tight_aligned[0]),
        Some(&tight_aligned[1]),
        &config,
    )
    .err();
    assert!(matches!(
        err,
        Some(HairpinSpecError::InsufficientSpan { .. })
    ));
}

#[test]
fn test_cross_system_break_aperture_interpolation() {
    let mut config = HairpinConfig::default();
    config.interpolation = ApertureInterpolation::Linear;

    let systems = vec![
        SystemSegmentSpan {
            system_index: 0,
            start_beat: 0.0,
            end_beat: 4.0,
            x_start_sp: 0.0,
            x_end_sp: 20.0,
            start_bar: 1,
            end_bar: 1,
        },
        SystemSegmentSpan {
            system_index: 1,
            start_beat: 4.0,
            end_beat: 8.0,
            x_start_sp: 0.0,
            x_end_sp: 20.0,
            start_bar: 2,
            end_bar: 2,
        },
        SystemSegmentSpan {
            system_index: 2,
            start_beat: 8.0,
            end_beat: 12.0,
            x_start_sp: 0.0,
            x_end_sp: 20.0,
            start_bar: 3,
            end_bar: 3,
        },
    ];

    let spec = HairpinSpec {
        id: String::from("h_cross"),
        kind: HairpinKind::Crescendo,
        start_beat: 2.0,
        end_beat: 10.0,
        raw_start_x_sp: 10.0,
        raw_end_x_sp: 30.0,
        start_tip: HairpinTipStyle::NienteCircle,
        end_tip: HairpinTipStyle::ClosedTip,
        start_dynamic: Some(DynamicMarkingKind::Pp),
        end_dynamic: Some(DynamicMarkingKind::Ff),
        explicit_aperture_ratio: None,
        preferred_baseline_y_sp: None,
    };

    let segs = match split_hairpin_across_systems(&spec, &systems, &config) {
        Ok(v) => v,
        Err(err) => panic_free_fail(&err),
    };
    assert_eq!(segs.len(), 3);
    assert!(approx_eq(segs[0].start_ratio, 0.0, 1e-6));
    assert!(approx_eq(segs[0].end_ratio, 0.25, 1e-6));
    assert!(approx_eq(segs[1].start_ratio, 0.25, 1e-6));
    assert!(approx_eq(segs[1].end_ratio, 0.75, 1e-6));
    assert!(approx_eq(segs[2].start_ratio, 0.75, 1e-6));
    assert!(approx_eq(segs[2].end_ratio, 1.0, 1e-6));
    assert!(approx_eq(
        segs[0].end_aperture_sp,
        segs[1].start_aperture_sp,
        1e-6
    ));
    assert!(approx_eq(
        segs[1].end_aperture_sp,
        segs[2].start_aperture_sp,
        1e-6
    ));
    assert!(segs[0].has_niente_start);
    assert!(!segs[1].has_niente_start);
    assert!(!segs[2].has_niente_start);
    assert!(segs[0].continues_to_next);
    assert!(segs[1].is_continuation_from_prev);
    assert!(segs[1].continues_to_next);
    assert!(segs[2].is_continuation_from_prev);
    assert!(!segs[2].continues_to_next);
}

#[test]
fn test_ledger_line_collision_avoidance_and_fingerprint() {
    let config = HairpinConfig::default();
    let systems = vec![
        SystemSegmentSpan {
            system_index: 0,
            start_beat: 0.0,
            end_beat: 4.0,
            x_start_sp: 0.0,
            x_end_sp: 20.0,
            start_bar: 1,
            end_bar: 1,
        },
        SystemSegmentSpan {
            system_index: 1,
            start_beat: 4.0,
            end_beat: 8.0,
            x_start_sp: 0.0,
            x_end_sp: 20.0,
            start_bar: 2,
            end_bar: 2,
        },
    ];
    let hairpins = vec![HairpinSpec {
        id: String::from("h_ledger"),
        kind: HairpinKind::Diminuendo,
        start_beat: 0.0,
        end_beat: 8.0,
        raw_start_x_sp: 2.0,
        raw_end_x_sp: 18.0,
        start_tip: HairpinTipStyle::ClosedTip,
        end_tip: HairpinTipStyle::NienteCircle,
        start_dynamic: Some(DynamicMarkingKind::Ff),
        end_dynamic: Some(DynamicMarkingKind::Pp),
        explicit_aperture_ratio: None,
        preferred_baseline_y_sp: None,
    }];
    let dynamics = vec![
        DynamicAnchor {
            id: String::from("d_start"),
            kind: DynamicMarkingKind::Ff,
            system_index: 0,
            center_x_sp: 1.5,
            raw_baseline_y_sp: 6.2,
        },
        DynamicAnchor {
            id: String::from("d_end"),
            kind: DynamicMarkingKind::Pp,
            system_index: 1,
            center_x_sp: 18.5,
            raw_baseline_y_sp: 6.2,
        },
    ];
    let obstacles = vec![StaffObstacle {
        system_index: 1,
        kind: ObstacleKind::LedgerLine,
        x_start_sp: 2.0,
        x_end_sp: 12.0,
        bottom_y_sp: 7.5,
    }];

    let plan = match build_score_hairpin_layout(&hairpins, &dynamics, &systems, &obstacles, &config)
    {
        Ok(v) => v,
        Err(err) => panic_free_fail(&err),
    };
    assert_eq!(plan.summary.system_count, 2);
    assert_eq!(plan.summary.segment_count, 2);
    assert_eq!(plan.summary.dynamic_count, 2);
    assert_eq!(plan.summary.shifted_system_count, 1);
    assert!(plan.summary.max_ledger_shift_sp > 2.0);
    assert!(plan.segments[0].ledger_shift_sp < 1e-6);
    assert!(plan.segments[1].ledger_shift_sp > 2.0);
    assert!(approx_eq(
        plan.dynamics[1].aligned_baseline_y_sp,
        plan.segments[1].baseline_y_sp,
        1e-6
    ));
    assert!(plan.summary.fingerprint.starts_with("score-hairpin-v1:"));
    assert_eq!(plan.summary.fingerprint.len(), 33);
}

#[test]
fn test_chinese_error_messages_and_duplicate_checks() {
    let config = HairpinConfig::default();
    let d = DynamicAnchor {
        id: String::from("dup"),
        kind: DynamicMarkingKind::Mf,
        system_index: 0,
        center_x_sp: 4.0,
        raw_baseline_y_sp: 6.0,
    };
    let err = align_dynamic_baselines(&[d.clone(), d], &config).err();
    match err {
        Some(e) => {
            let msg = e.to_string();
            assert!(msg.contains("重复"));
            assert!(msg.contains("力度记号"));
        }
        None => assert!(false),
    }

    let empty_err = build_score_hairpin_layout(&[], &[], &[], &[], &config).err();
    match empty_err {
        Some(e) => assert!(e.to_string().contains("不能为空")),
        None => assert!(false),
    }
}

fn panic_free_fail(err: &HairpinSpecError) -> ! {
    assert!(false, "意外错误：{}", err);
    std::process::abort()
}
