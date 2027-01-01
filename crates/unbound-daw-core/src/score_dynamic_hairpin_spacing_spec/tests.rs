use super::{
    AnchorMode, DynamicHairpinSpacingConfig, DynamicHairpinSpacingError, DynamicLevel,
    DynamicMarkInput, HairpinInput, HairpinKind, LyricObstacle, StaffPlacement, StemObstacle,
    SystemSpan, align_dynamic_mark, build_layout_plan, calculate_hairpin_geometry,
    pad_hairpin_against_dynamics, resolve_continuous_hairpin_pair, resolve_vertical_avoidance,
    split_and_validate_cross_system_hairpin,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn test_all_dynamic_levels_metrics_and_optical_alignment() -> Result<(), DynamicHairpinSpacingError>
{
    let config = DynamicHairpinSpacingConfig::default();
    let levels = DynamicLevel::all_levels();
    assert_eq!(levels.len(), 8);
    assert_eq!(levels[0].as_str(), "ppp");
    assert_eq!(levels[7].as_str(), "fff");

    for level in levels {
        assert!(level.glyph_width_sp() > 0.0);
        assert!(level.optical_center_ratio() > 0.3 && level.optical_center_ratio() < 0.7);
        let input = DynamicMarkInput {
            id: format!("dyn_{}", level.as_str()),
            level,
            notehead_center_x_sp: 10.0,
            stem_axis_x_sp: Some(10.6),
            anchor_mode: AnchorMode::OpticalCenter,
            placement: StaffPlacement::Below,
        };
        let aligned = align_dynamic_mark(&input, &config)?;
        assert!(approx_eq(aligned.anchor_x_sp, 10.0, 1e-6));
        assert!(approx_eq(
            aligned.left_x_sp + level.optical_center_offset_sp(),
            10.0,
            1e-6
        ));
        assert!(approx_eq(
            aligned.right_x_sp - aligned.left_x_sp,
            level.glyph_width_sp(),
            1e-6
        ));
    }
    Ok(())
}

#[test]
fn test_leading_edge_and_stem_axis_alignment() -> Result<(), DynamicHairpinSpacingError> {
    let config = DynamicHairpinSpacingConfig::default();
    let leading = align_dynamic_mark(
        &DynamicMarkInput {
            id: "d_lead".to_string(),
            level: DynamicLevel::Pp,
            notehead_center_x_sp: 8.0,
            stem_axis_x_sp: None,
            anchor_mode: AnchorMode::LeadingEdge,
            placement: StaffPlacement::Below,
        },
        &config,
    )?;
    assert!(approx_eq(leading.left_x_sp, 8.0, 1e-6));
    assert!(approx_eq(
        leading.right_x_sp,
        8.0 + DynamicLevel::Pp.glyph_width_sp(),
        1e-6
    ));

    let stem_aligned = align_dynamic_mark(
        &DynamicMarkInput {
            id: "d_stem_ok".to_string(),
            level: DynamicLevel::Mf,
            notehead_center_x_sp: 5.0,
            stem_axis_x_sp: Some(5.8),
            anchor_mode: AnchorMode::StemAxis,
            placement: StaffPlacement::Above,
        },
        &config,
    )?;
    assert!(approx_eq(stem_aligned.anchor_x_sp, 5.8, 1e-6));
    assert!(stem_aligned.baseline_y_sp > 0.0);

    let missing = DynamicMarkInput {
        id: "d_stem".to_string(),
        level: DynamicLevel::Mf,
        notehead_center_x_sp: 5.0,
        stem_axis_x_sp: None,
        anchor_mode: AnchorMode::StemAxis,
        placement: StaffPlacement::Above,
    };
    let err = align_dynamic_mark(&missing, &config);
    assert!(matches!(
        err,
        Err(DynamicHairpinSpacingError::MissingStemAxis(ref id)) if id == "d_stem"
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("符干"));
    }
    Ok(())
}

#[test]
fn test_hairpin_geometry_angle_and_bounds() -> Result<(), DynamicHairpinSpacingError> {
    let config = DynamicHairpinSpacingConfig::default();
    let cresc = HairpinInput {
        id: "hp_1".to_string(),
        kind: HairpinKind::Crescendo,
        start_x_sp: 2.0,
        end_x_sp: 12.0,
        start_aperture_sp: None,
        end_aperture_sp: Some(1.6),
        placement: StaffPlacement::Below,
    };
    let geo = calculate_hairpin_geometry(&cresc, &config)?;
    assert!(approx_eq(geo.length_sp, 10.0, 1e-6));
    assert!(approx_eq(geo.start_aperture_sp, 0.0, 1e-6));
    assert!(approx_eq(geo.end_aperture_sp, 1.6, 1e-6));
    assert!(geo.opening_angle_deg > 8.5 && geo.opening_angle_deg < 9.5);
    assert!(approx_eq(
        geo.half_angle_deg * 2.0,
        geo.opening_angle_deg,
        1e-6
    ));
    assert!(geo.angle_within_limits);

    let steep = HairpinInput {
        id: "hp_steep".to_string(),
        kind: HairpinKind::Decrescendo,
        start_x_sp: 0.0,
        end_x_sp: 3.0,
        start_aperture_sp: Some(2.5),
        end_aperture_sp: Some(0.0),
        placement: StaffPlacement::Below,
    };
    let err = calculate_hairpin_geometry(&steep, &config);
    assert!(matches!(
        err,
        Err(DynamicHairpinSpacingError::HairpinAngleOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn test_continuous_hairpin_break_gap_adjustment() -> Result<(), DynamicHairpinSpacingError> {
    let config = DynamicHairpinSpacingConfig::default();
    let left = HairpinInput {
        id: "hp_left".to_string(),
        kind: HairpinKind::Crescendo,
        start_x_sp: 0.0,
        end_x_sp: 8.0,
        start_aperture_sp: None,
        end_aperture_sp: None,
        placement: StaffPlacement::Below,
    };
    let right = HairpinInput {
        id: "hp_right".to_string(),
        kind: HairpinKind::Decrescendo,
        start_x_sp: 8.1,
        end_x_sp: 16.0,
        start_aperture_sp: None,
        end_aperture_sp: None,
        placement: StaffPlacement::Below,
    };

    let (adj_left, adj_right, report) = resolve_continuous_hairpin_pair(&left, &right, &config)?;
    assert!(report.gap_adjusted);
    assert!(approx_eq(
        report.applied_gap_sp,
        config.adjacent_hairpin_gap_sp,
        1e-6
    ));
    assert!(approx_eq(
        adj_right.start_x_sp - adj_left.end_x_sp,
        config.adjacent_hairpin_gap_sp,
        1e-6
    ));
    assert!(adj_left.end_x_sp - adj_left.start_x_sp >= config.min_hairpin_length_sp);
    assert!(adj_right.end_x_sp - adj_right.start_x_sp >= config.min_hairpin_length_sp);
    Ok(())
}

#[test]
fn test_pad_hairpin_against_dynamics() -> Result<(), DynamicHairpinSpacingError> {
    let config = DynamicHairpinSpacingConfig::default();
    let start_dyn = align_dynamic_mark(
        &DynamicMarkInput {
            id: "d_p".to_string(),
            level: DynamicLevel::P,
            notehead_center_x_sp: 2.0,
            stem_axis_x_sp: None,
            anchor_mode: AnchorMode::NoteheadCenter,
            placement: StaffPlacement::Below,
        },
        &config,
    )?;
    let end_dyn = align_dynamic_mark(
        &DynamicMarkInput {
            id: "d_f".to_string(),
            level: DynamicLevel::F,
            notehead_center_x_sp: 14.0,
            stem_axis_x_sp: None,
            anchor_mode: AnchorMode::NoteheadCenter,
            placement: StaffPlacement::Below,
        },
        &config,
    )?;
    let raw = HairpinInput {
        id: "hp_mid".to_string(),
        kind: HairpinKind::Crescendo,
        start_x_sp: 2.5,
        end_x_sp: 13.8,
        start_aperture_sp: None,
        end_aperture_sp: None,
        placement: StaffPlacement::Below,
    };

    let padded = pad_hairpin_against_dynamics(&raw, Some(&start_dyn), Some(&end_dyn), &config)?;
    assert!(padded.start_x_sp >= start_dyn.right_x_sp + config.hairpin_gap_to_dynamic_sp - 1e-6);
    assert!(padded.end_x_sp <= end_dyn.left_x_sp - config.hairpin_gap_to_dynamic_sp + 1e-6);
    Ok(())
}

#[test]
fn test_vertical_avoidance_lyrics_and_stems() -> Result<(), DynamicHairpinSpacingError> {
    let config = DynamicHairpinSpacingConfig::default();
    let lyrics = vec![LyricObstacle {
        id: "lyr_1".to_string(),
        start_x_sp: 3.0,
        end_x_sp: 9.0,
        top_y_sp: -1.8,
        bottom_y_sp: -3.2,
    }];
    let stems = vec![StemObstacle {
        id: "stem_1".to_string(),
        x_sp: 7.0,
        half_width_sp: 0.25,
        top_y_sp: 1.5,
        bottom_y_sp: -4.1,
    }];

    let res = resolve_vertical_avoidance(
        "hp_avoid",
        4.0,
        10.0,
        1.5,
        StaffPlacement::Below,
        &lyrics,
        &stems,
        &config,
    )?;
    assert_eq!(res.cleared_lyric_ids, vec!["lyr_1".to_string()]);
    assert_eq!(res.cleared_stem_ids, vec!["stem_1".to_string()]);
    let expected_y = -4.1 - config.stem_clearance_sp - 0.75;
    assert!(approx_eq(res.resolved_y_sp, expected_y, 1e-6));
    assert!(res.shift_sp > 0.0);
    Ok(())
}

#[test]
fn test_vertical_avoidance_above_placement() -> Result<(), DynamicHairpinSpacingError> {
    let config = DynamicHairpinSpacingConfig::default();
    let stems = vec![StemObstacle {
        id: "stem_up".to_string(),
        x_sp: 6.0,
        half_width_sp: 0.2,
        top_y_sp: 3.8,
        bottom_y_sp: 0.0,
    }];
    let res = resolve_vertical_avoidance(
        "dyn_up",
        4.5,
        7.5,
        2.0,
        StaffPlacement::Above,
        &[],
        &stems,
        &config,
    )?;
    let expected_y = 3.8 + config.stem_clearance_sp + 1.0;
    assert!(approx_eq(res.resolved_y_sp, expected_y, 1e-6));
    assert_eq!(res.cleared_stem_ids, vec!["stem_up".to_string()]);
    Ok(())
}

#[test]
fn test_cross_system_line_break_split_and_stub_check() -> Result<(), DynamicHairpinSpacingError> {
    let config = DynamicHairpinSpacingConfig::default();
    let systems = vec![
        SystemSpan {
            system_index: 1,
            start_x_sp: 0.0,
            end_x_sp: 20.0,
        },
        SystemSpan {
            system_index: 2,
            start_x_sp: 20.0,
            end_x_sp: 40.0,
        },
    ];
    let hp = HairpinInput {
        id: "hp_cross".to_string(),
        kind: HairpinKind::Crescendo,
        start_x_sp: 12.0,
        end_x_sp: 30.0,
        start_aperture_sp: None,
        end_aperture_sp: Some(1.6),
        placement: StaffPlacement::Below,
    };

    let report = split_and_validate_cross_system_hairpin(&hp, &systems, &config)?;
    assert_eq!(report.system_count, 2);
    assert_eq!(report.segments[0].system_index, 1);
    assert!(!report.segments[0].is_continuation_start);
    assert!(report.segments[0].is_continuation_end);
    assert!(report.segments[1].is_continuation_start);
    assert!(!report.segments[1].is_continuation_end);
    assert!(report.segments[0].length_sp >= config.min_continuation_stub_sp);
    assert!(report.segments[1].length_sp >= config.min_continuation_stub_sp);
    assert!(report.checksum != 0);

    let short_stub = HairpinInput {
        id: "hp_short_stub".to_string(),
        kind: HairpinKind::Crescendo,
        start_x_sp: 19.0,
        end_x_sp: 30.0,
        start_aperture_sp: None,
        end_aperture_sp: None,
        placement: StaffPlacement::Below,
    };
    let err = split_and_validate_cross_system_hairpin(&short_stub, &systems, &config);
    assert!(matches!(
        err,
        Err(DynamicHairpinSpacingError::ContinuationStubTooShort { .. })
    ));
    Ok(())
}

#[test]
fn test_build_layout_plan_determinism() -> Result<(), DynamicHairpinSpacingError> {
    let config = DynamicHairpinSpacingConfig::default();
    let dynamics = vec![
        DynamicMarkInput {
            id: "d_fff".to_string(),
            level: DynamicLevel::Fff,
            notehead_center_x_sp: 20.0,
            stem_axis_x_sp: None,
            anchor_mode: AnchorMode::OpticalCenter,
            placement: StaffPlacement::Below,
        },
        DynamicMarkInput {
            id: "d_ppp".to_string(),
            level: DynamicLevel::Ppp,
            notehead_center_x_sp: 2.0,
            stem_axis_x_sp: None,
            anchor_mode: AnchorMode::OpticalCenter,
            placement: StaffPlacement::Below,
        },
    ];
    let hairpins = vec![
        HairpinInput {
            id: "h_b".to_string(),
            kind: HairpinKind::Decrescendo,
            start_x_sp: 11.2,
            end_x_sp: 18.0,
            start_aperture_sp: None,
            end_aperture_sp: None,
            placement: StaffPlacement::Below,
        },
        HairpinInput {
            id: "h_a".to_string(),
            kind: HairpinKind::Crescendo,
            start_x_sp: 4.5,
            end_x_sp: 11.0,
            start_aperture_sp: None,
            end_aperture_sp: None,
            placement: StaffPlacement::Below,
        },
    ];
    let lyrics = vec![LyricObstacle {
        id: "l_1".to_string(),
        start_x_sp: 5.0,
        end_x_sp: 10.0,
        top_y_sp: -1.5,
        bottom_y_sp: -2.8,
    }];
    let plan1 = build_layout_plan(&dynamics, &hairpins, &lyrics, &[], &config)?;
    let mut rev_dynamics = dynamics;
    rev_dynamics.reverse();
    let mut rev_hairpins = hairpins;
    rev_hairpins.reverse();
    let plan2 = build_layout_plan(&rev_dynamics, &rev_hairpins, &lyrics, &[], &config)?;

    assert_eq!(plan1.checksum, plan2.checksum);
    assert_eq!(plan1.break_reports.len(), 1);
    assert!(plan1.break_reports[0].gap_adjusted);
    assert_eq!(plan1.vertical_results.len(), 4);
    Ok(())
}

#[test]
fn test_config_validation_chinese_errors() {
    let mut bad = DynamicHairpinSpacingConfig::default();
    bad.hairpin_min_angle_deg = 20.0;
    bad.hairpin_max_angle_deg = 10.0;
    let err = bad.validate();
    assert!(matches!(
        err,
        Err(DynamicHairpinSpacingError::InvalidConfig(_))
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("角度"));
    }

    let mut bad_ratio = DynamicHairpinSpacingConfig::default();
    bad_ratio.continuation_aperture_ratio = 1.2;
    let err2 = bad_ratio.validate();
    assert!(matches!(
        err2,
        Err(DynamicHairpinSpacingError::InvalidConfig(_))
    ));
}
