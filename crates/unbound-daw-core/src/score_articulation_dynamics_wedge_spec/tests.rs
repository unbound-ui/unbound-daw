use super::{
    ArticulationKind, ArticulationMark, BoundingBox, DynamicAnchor, DynamicLevel, ObstacleBox,
    StaffSide, SystemHorizontalSpan, WedgeKind, WedgeLayoutConfig, WedgeSpec, WedgeSpecError,
    compute_wedge_segments, layout_wedge_batch, layout_wedge_with_avoidance,
    resolve_articulation_stack, validate_zero_overlap,
};

#[test]
fn articulation_stack_orders_by_engraving_rank_below_and_above() -> Result<(), WedgeSpecError> {
    let config = WedgeLayoutConfig::default();
    let marks_below = vec![
        ArticulationMark {
            id: "m_fermata".to_string(),
            column_index: 1,
            kind: ArticulationKind::Fermata,
            side: StaffSide::Below,
            anchor_x: 10.0,
            anchor_y: 5.0,
            bounds: BoundingBox::new("m_fermata", 9.2, 4.8, 10.8, 5.8)?,
        },
        ArticulationMark {
            id: "m_staccato".to_string(),
            column_index: 1,
            kind: ArticulationKind::Staccato,
            side: StaffSide::Below,
            anchor_x: 10.0,
            anchor_y: 5.0,
            bounds: BoundingBox::new("m_staccato", 9.8, 4.8, 10.2, 5.2)?,
        },
        ArticulationMark {
            id: "m_accent".to_string(),
            column_index: 1,
            kind: ArticulationKind::Accent,
            side: StaffSide::Below,
            anchor_x: 10.0,
            anchor_y: 5.0,
            bounds: BoundingBox::new("m_accent", 9.4, 4.8, 10.6, 5.6)?,
        },
    ];
    let placed = resolve_articulation_stack(&marks_below, &[], &config)?;
    assert_eq!(placed.len(), 3);
    let staccato = placed.iter().find(|m| m.id == "m_staccato");
    let accent = placed.iter().find(|m| m.id == "m_accent");
    let fermata = placed.iter().find(|m| m.id == "m_fermata");
    if let (Some(s), Some(a), Some(f)) = (staccato, accent, fermata) {
        assert_eq!(s.stack_index, 0);
        assert_eq!(a.stack_index, 1);
        assert_eq!(f.stack_index, 2);
        assert!(
            a.placed_bounds.min_y
                >= s.placed_bounds.max_y + config.articulation_stack_gap_sp - 1e-6
        );
        assert!(
            f.placed_bounds.min_y
                >= a.placed_bounds.max_y + config.articulation_stack_gap_sp - 1e-6
        );
    } else {
        return Err(WedgeSpecError::EmptyIdentifier {
            field: "test_lookup",
        });
    }

    let marks_above = vec![
        ArticulationMark {
            id: "a_accent".to_string(),
            column_index: 2,
            kind: ArticulationKind::Accent,
            side: StaffSide::Above,
            anchor_x: 14.0,
            anchor_y: -1.0,
            bounds: BoundingBox::new("a_accent", 13.4, -1.6, 14.6, -0.8)?,
        },
        ArticulationMark {
            id: "a_tenuto".to_string(),
            column_index: 2,
            kind: ArticulationKind::Tenuto,
            side: StaffSide::Above,
            anchor_x: 14.0,
            anchor_y: -1.0,
            bounds: BoundingBox::new("a_tenuto", 13.5, -1.2, 14.5, -0.9)?,
        },
    ];
    let placed_above = resolve_articulation_stack(&marks_above, &[], &config)?;
    let tenuto = placed_above.iter().find(|m| m.id == "a_tenuto");
    let accent_a = placed_above.iter().find(|m| m.id == "a_accent");
    if let (Some(t), Some(a)) = (tenuto, accent_a) {
        assert_eq!(t.stack_index, 0);
        assert_eq!(a.stack_index, 1);
        assert!(
            a.placed_bounds.max_y
                <= t.placed_bounds.min_y - config.articulation_stack_gap_sp + 1e-6
        );
    } else {
        return Err(WedgeSpecError::EmptyIdentifier {
            field: "test_lookup",
        });
    }
    Ok(())
}

#[test]
fn wedge_avoids_articulations_and_lyrics_below_staff() -> Result<(), WedgeSpecError> {
    let config = WedgeLayoutConfig::default();
    let spec = WedgeSpec {
        id: "w_cresc_1".to_string(),
        kind: WedgeKind::Crescendo,
        side: StaffSide::Below,
        start_system: 0,
        end_system: 0,
        start_x: 4.0,
        end_x: 20.0,
        baseline_y: 5.5,
        start_opening_sp: None,
        end_opening_sp: None,
        start_dynamic: Some(DynamicLevel::P),
        end_dynamic: Some(DynamicLevel::F),
    };
    let arts = vec![ArticulationMark {
        id: "art_1".to_string(),
        column_index: 1,
        kind: ArticulationKind::Accent,
        side: StaffSide::Below,
        anchor_x: 8.0,
        anchor_y: 5.2,
        bounds: BoundingBox::new("art_1", 7.4, 4.9, 8.6, 5.7)?,
    }];
    let obstacles = vec![ObstacleBox {
        id: "lyric_1".to_string(),
        system_index: 0,
        side: StaffSide::Below,
        is_lyric: true,
        bounds: BoundingBox::new("lyric_1", 11.0, 5.1, 15.0, 6.4)?,
    }];
    let report = layout_wedge_with_avoidance(&spec, &[], &arts, &obstacles, &[], &config)?;
    assert!(report.collision_count_before > 0);
    assert_eq!(report.collision_count_after, 0);
    assert!(report.total_shift_y_sp > 0.5);
    assert!(!report.clipped_to_max_shift);
    assert!(validate_zero_overlap(&report, &obstacles, &config)?);
    if let Some(clearance) = report.min_observed_clearance_sp {
        assert!(clearance >= config.min_clearance_from_articulation_sp - 1e-6);
    } else {
        return Err(WedgeSpecError::EmptyIdentifier {
            field: "min_observed_clearance_sp",
        });
    }
    Ok(())
}

#[test]
fn wedge_trims_around_adjacent_dynamic_anchors() -> Result<(), WedgeSpecError> {
    let config = WedgeLayoutConfig::default();
    let spec = WedgeSpec {
        id: "w_trim".to_string(),
        kind: WedgeKind::Decrescendo,
        side: StaffSide::Below,
        start_system: 0,
        end_system: 0,
        start_x: 2.0,
        end_x: 18.0,
        baseline_y: 6.0,
        start_opening_sp: Some(1.1),
        end_opening_sp: Some(0.0),
        start_dynamic: Some(DynamicLevel::Ff),
        end_dynamic: Some(DynamicLevel::P),
    };
    let dynamics = vec![
        DynamicAnchor {
            id: "dyn_ff".to_string(),
            system_index: 0,
            level: DynamicLevel::Ff,
            side: StaffSide::Below,
            bounds: BoundingBox::new("dyn_ff", 1.5, 5.4, 3.6, 6.6)?,
        },
        DynamicAnchor {
            id: "dyn_p".to_string(),
            system_index: 0,
            level: DynamicLevel::P,
            side: StaffSide::Below,
            bounds: BoundingBox::new("dyn_p", 16.4, 5.4, 18.5, 6.6)?,
        },
    ];
    let report = layout_wedge_with_avoidance(&spec, &[], &[], &[], &dynamics, &config)?;
    assert_eq!(report.segments.len(), 1);
    let seg = &report.segments[0];
    assert!(seg.start_x >= 3.6 + config.min_gap_to_dynamic_text_sp - 1e-6);
    assert!(seg.end_x <= 16.4 - config.min_gap_to_dynamic_text_sp + 1e-6);
    Ok(())
}

#[test]
fn cross_system_wedge_splits_and_interpolates_openings() -> Result<(), WedgeSpecError> {
    let config = WedgeLayoutConfig::default();
    let spec = WedgeSpec {
        id: "w_niente".to_string(),
        kind: WedgeKind::NienteCrescendo,
        side: StaffSide::Below,
        start_system: 1,
        end_system: 3,
        start_x: 20.0,
        end_x: 12.0,
        baseline_y: 6.2,
        start_opening_sp: None,
        end_opening_sp: Some(1.5),
        start_dynamic: Some(DynamicLevel::Niente),
        end_dynamic: Some(DynamicLevel::Ff),
    };
    let spans = vec![
        SystemHorizontalSpan {
            system_index: 1,
            content_start_x: 6.0,
            content_end_x: 40.0,
        },
        SystemHorizontalSpan {
            system_index: 2,
            content_start_x: 6.0,
            content_end_x: 40.0,
        },
        SystemHorizontalSpan {
            system_index: 3,
            content_start_x: 6.0,
            content_end_x: 40.0,
        },
    ];
    let segments = compute_wedge_segments(&spec, &spans, &config)?;
    assert_eq!(segments.len(), 3);
    assert!(segments[0].niente_start);
    assert!(!segments[0].is_continuation_left);
    assert!(segments[0].is_continuation_right);
    assert!(segments[1].is_continuation_left);
    assert!(segments[1].is_continuation_right);
    assert!(segments[2].is_continuation_left);
    assert!(!segments[2].is_continuation_right);
    assert!((segments[0].start_opening_sp - 0.0).abs() < 1e-6);
    assert!((segments[2].end_opening_sp - 1.5).abs() < 1e-6);
    assert!(segments[0].end_opening_sp < segments[1].end_opening_sp);
    assert!(segments[1].end_opening_sp < segments[2].end_opening_sp);
    assert!((segments[0].end_x - (40.0 + config.system_break_overhang_sp)).abs() < 1e-6);
    Ok(())
}

#[test]
fn wedge_above_staff_shifts_upward_and_respects_max_shift_cap() -> Result<(), WedgeSpecError> {
    let mut config = WedgeLayoutConfig::default();
    config.max_avoidance_shift_sp = 2.0;
    let spec = WedgeSpec {
        id: "w_above".to_string(),
        kind: WedgeKind::NienteDecrescendo,
        side: StaffSide::Above,
        start_system: 0,
        end_system: 0,
        start_x: 5.0,
        end_x: 19.0,
        baseline_y: -1.5,
        start_opening_sp: None,
        end_opening_sp: None,
        start_dynamic: Some(DynamicLevel::Mf),
        end_dynamic: Some(DynamicLevel::Niente),
    };
    let obstacles = vec![ObstacleBox {
        id: "tall_stem".to_string(),
        system_index: 0,
        side: StaffSide::Above,
        is_lyric: false,
        bounds: BoundingBox::new("tall_stem", 9.0, -5.0, 10.0, 0.0)?,
    }];
    let report = layout_wedge_with_avoidance(&spec, &[], &[], &obstacles, &[], &config)?;
    assert!(report.clipped_to_max_shift);
    assert!(report.total_shift_y_sp <= 2.0 + 1e-6);
    assert!(report.segments[0].start_y < spec.baseline_y);
    assert!(report.segments[0].niente_end);
    Ok(())
}

#[test]
fn batch_layout_is_deterministic_and_reports_chinese_errors() -> Result<(), WedgeSpecError> {
    let config = WedgeLayoutConfig::default();
    let specs_a = vec![
        WedgeSpec {
            id: "w_b".to_string(),
            kind: WedgeKind::Decrescendo,
            side: StaffSide::Below,
            start_system: 0,
            end_system: 0,
            start_x: 14.0,
            end_x: 24.0,
            baseline_y: 6.0,
            start_opening_sp: None,
            end_opening_sp: None,
            start_dynamic: None,
            end_dynamic: None,
        },
        WedgeSpec {
            id: "w_a".to_string(),
            kind: WedgeKind::Crescendo,
            side: StaffSide::Below,
            start_system: 0,
            end_system: 0,
            start_x: 2.0,
            end_x: 12.0,
            baseline_y: 6.0,
            start_opening_sp: None,
            end_opening_sp: None,
            start_dynamic: None,
            end_dynamic: None,
        },
    ];
    let specs_b = vec![specs_a[1].clone(), specs_a[0].clone()];
    let summary_a = layout_wedge_batch(&specs_a, &[], &[], &[], &[], &config)?;
    let summary_b = layout_wedge_batch(&specs_b, &[], &[], &[], &[], &config)?;
    assert_eq!(summary_a.total_wedges, 2);
    assert_eq!(summary_a.deterministic_hash, summary_b.deterministic_hash);
    assert_eq!(summary_a.reports[0].wedge_id, "w_a");
    assert_eq!(summary_a.reports[1].wedge_id, "w_b");

    let short_spec = WedgeSpec {
        id: "w_short".to_string(),
        kind: WedgeKind::Crescendo,
        side: StaffSide::Below,
        start_system: 0,
        end_system: 0,
        start_x: 1.0,
        end_x: 1.5,
        baseline_y: 5.5,
        start_opening_sp: None,
        end_opening_sp: None,
        start_dynamic: None,
        end_dynamic: None,
    };
    let err = layout_wedge_with_avoidance(&short_spec, &[], &[], &[], &[], &config);
    assert!(matches!(err, Err(WedgeSpecError::WedgeTooShort { .. })));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("最小允许长度"));
        assert!(!msg.is_ascii());
    }
    Ok(())
}
