use super::{
    BoundingBoxSp, LineStrokeStyle, ObstacleKind, PedalActionKind, PedalCcEvent, PedalDepthLevel,
    PedalEngravingConfig, PedalGlyphKind, PedalKind, PedalNotationStyle, PedalObstacleBox,
    PedalPoint, PedalSpanSpec, PedalSpecError, SegmentRole, SystemFrame, TickXMapping,
    audit_layout_collisions, convert_cc_events_to_spans, describe_musicxml_pedal_tokens,
    export_spans_to_cc_events, layout_pedal_markings,
};

fn sample_single_system() -> SystemFrame {
    SystemFrame {
        system_index: 0,
        start_tick: 0,
        end_tick: 3840,
        bottom_staff_y_sp: 4.0,
        content_bottom_y_sp: 4.5,
        left_margin_x_sp: 0.0,
        resume_x_sp: 4.0,
        right_edge_x_sp: 80.0,
    }
}

#[test]
fn config_presets_and_validation_work() {
    let presets = [
        PedalEngravingConfig::classical_grand_staff(),
        PedalEngravingConfig::modern_bracket_only(),
        PedalEngravingConfig::romantic_expressive(),
        PedalEngravingConfig::compact_lead_sheet(),
    ];
    for cfg in presets {
        assert!(cfg.validate().is_ok());
    }

    let mut bad = PedalEngravingConfig::default();
    bad.line_thickness_sp = f64::NAN;
    let err = bad.validate().err();
    assert!(matches!(
        err,
        Some(PedalSpecError::InvalidNonFiniteValue { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("非有限"));
    }

    let mut dup_lane = PedalEngravingConfig::default();
    dup_lane.lane_order = [PedalKind::Sustain, PedalKind::Sustain, PedalKind::UnaCorda];
    let err_lane = dup_lane.validate().err();
    assert!(matches!(
        err_lane,
        Some(PedalSpecError::DuplicateLaneKind { .. })
    ));

    let mut bad_thresh = PedalEngravingConfig::default();
    bad_thresh.half_pedal_low_bps = 8000;
    bad_thresh.half_pedal_high_bps = 7000;
    assert!(bad_thresh.validate().is_err());
}

#[test]
fn depth_and_midi_cc_roundtrip_conversion() {
    assert_eq!(PedalDepthLevel::Up.to_midi_cc_value(), 0);
    assert_eq!(PedalDepthLevel::Full.to_midi_cc_value(), 127);

    let half = PedalDepthLevel::from_midi_cc_value(64);
    assert!(half.is_ok());
    if let Ok(level) = half {
        assert!(level.is_half_band(2500, 7500));
        let back = level.to_midi_cc_value();
        assert!((i16::from(back) - 64).abs() <= 1);
    }

    assert!(PedalDepthLevel::from_bps(10001).is_err());
    assert!(PedalDepthLevel::from_midi_cc_value(128).is_err());
}

#[test]
fn cc_events_merge_change_notch_and_detect_half_pedal() {
    let cfg = PedalEngravingConfig::classical_grand_staff();
    let events = vec![
        PedalCcEvent {
            tick: 0,
            channel: 0,
            kind: PedalKind::Sustain,
            value: 127,
        },
        PedalCcEvent {
            tick: 960,
            channel: 0,
            kind: PedalKind::Sustain,
            value: 0,
        },
        PedalCcEvent {
            tick: 1080,
            channel: 0,
            kind: PedalKind::Sustain,
            value: 127,
        },
        PedalCcEvent {
            tick: 1920,
            channel: 0,
            kind: PedalKind::Sustain,
            value: 64,
        },
        PedalCcEvent {
            tick: 2880,
            channel: 0,
            kind: PedalKind::Sustain,
            value: 0,
        },
    ];
    let spans = convert_cc_events_to_spans(&events, &cfg, PedalNotationStyle::Bracket, 1);
    assert!(spans.is_ok());
    let spans = spans.unwrap_or_default();
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].start_tick, 0);
    assert_eq!(spans[0].end_tick, 2880);
    assert_eq!(spans[0].change_count(), 1);
    assert_eq!(spans[0].half_change_count(), 1);

    let exported = export_spans_to_cc_events(&spans, 0);
    assert!(exported.is_ok());
    let exported = exported.unwrap_or_default();
    assert!(exported.len() >= 5);
    assert_eq!(exported[0].value, 127);
    assert_eq!(exported[exported.len() - 1].value, 0);
}

#[test]
fn bracket_change_half_and_flutter_geometry_built_deterministically() {
    let cfg = PedalEngravingConfig::classical_grand_staff();
    let sys = sample_single_system();
    let map = TickXMapping::linear_uniform(0, 3840, 6.0, 78.0);
    assert!(map.is_ok());
    let map = match map {
        Ok(m) => m,
        Err(_) => return,
    };

    let mut span = match PedalSpanSpec::new(
        String::from("sus_1"),
        PedalKind::Sustain,
        PedalNotationStyle::PedWithBracket,
        0,
        3600,
        PedalDepthLevel::Full,
        PedalDepthLevel::Half,
        1,
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    span.intermediate_points = vec![
        PedalPoint {
            tick: 960,
            depth: PedalDepthLevel::Full,
            action: PedalActionKind::Change,
        },
        PedalPoint {
            tick: 1920,
            depth: PedalDepthLevel::Half,
            action: PedalActionKind::HalfChange,
        },
        PedalPoint {
            tick: 2880,
            depth: PedalDepthLevel::Full,
            action: PedalActionKind::Flutter,
        },
    ];

    let plan_a = layout_pedal_markings(&[span.clone()], &[sys], &map, &[], &cfg);
    let plan_b = layout_pedal_markings(&[span], &[sys], &map, &[], &cfg);
    assert!(plan_a.is_ok() && plan_b.is_ok());
    let (plan_a, plan_b) = match (plan_a, plan_b) {
        (Ok(a), Ok(b)) => (a, b),
        _ => return,
    };
    assert_eq!(plan_a.checksum_fnv1a64, plan_b.checksum_fnv1a64);
    assert_eq!(plan_a.summary.total_change_notches, 1);
    assert_eq!(plan_a.summary.total_half_changes, 1);
    assert_eq!(plan_a.summary.flutter_segment_count, 2);

    let slice = &plan_a.slices[0];
    assert!(slice.contains_half_pedal);
    assert!(
        slice
            .glyphs
            .iter()
            .any(|g| g.kind == PedalGlyphKind::PedSign)
    );
    assert!(
        slice
            .glyphs
            .iter()
            .any(|g| g.kind == PedalGlyphKind::HalfPedalSign)
    );
    assert!(
        slice
            .segments
            .iter()
            .any(|s| s.stroke_style == LineStrokeStyle::Dashed)
    );
    assert!(
        slice
            .segments
            .iter()
            .any(|s| s.role == SegmentRole::EndHook)
    );

    let tokens = describe_musicxml_pedal_tokens(&plan_a);
    assert!(tokens.iter().any(|t| t.pedal_type == "start"));
    assert!(tokens.iter().any(|t| t.pedal_type == "change"));
    assert!(tokens.iter().any(|t| t.pedal_type == "stop"));
}

#[test]
fn system_break_splits_open_brackets_properly() {
    let cfg = PedalEngravingConfig::classical_grand_staff();
    let sys0 = SystemFrame {
        system_index: 0,
        start_tick: 0,
        end_tick: 1920,
        bottom_staff_y_sp: 4.0,
        content_bottom_y_sp: 4.2,
        left_margin_x_sp: 0.0,
        resume_x_sp: 3.0,
        right_edge_x_sp: 40.0,
    };
    let sys1 = SystemFrame {
        system_index: 1,
        start_tick: 1920,
        end_tick: 3840,
        bottom_staff_y_sp: 4.0,
        content_bottom_y_sp: 4.2,
        left_margin_x_sp: 0.0,
        resume_x_sp: 4.0,
        right_edge_x_sp: 40.0,
    };
    let map = match TickXMapping::linear_uniform(0, 3840, 2.0, 38.0) {
        Ok(m) => m,
        Err(_) => return,
    };
    let span = match PedalSpanSpec::new(
        String::from("cross_sys"),
        PedalKind::Sustain,
        PedalNotationStyle::Bracket,
        480,
        3360,
        PedalDepthLevel::Full,
        PedalDepthLevel::Full,
        1,
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    let plan = match layout_pedal_markings(&[span], &[sys0, sys1], &map, &[], &cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan.summary.system_break_count, 1);
    assert_eq!(plan.slices.len(), 2);
    assert!(!plan.slices[0].open_left && plan.slices[0].open_right);
    assert!(plan.slices[1].open_left && !plan.slices[1].open_right);
    assert!(plan.slices[1].is_continuation);
    assert!(plan.slices[0].right_x_sp > sys0.right_edge_x_sp);
    assert!(plan.slices[1].left_x_sp < sys1.resume_x_sp);
}

#[test]
fn obstacle_avoidance_and_multi_lane_stacking_are_collision_free() {
    let cfg = PedalEngravingConfig::classical_grand_staff();
    let sys = sample_single_system();
    let map = match TickXMapping::linear_uniform(0, 3840, 4.0, 76.0) {
        Ok(m) => m,
        Err(_) => return,
    };
    let obstacles = vec![
        PedalObstacleBox {
            system_index: 0,
            kind: ObstacleKind::Dynamic,
            bounds: BoundingBoxSp {
                left_x_sp: 10.0,
                right_x_sp: 22.0,
                top_y_sp: 5.0,
                bottom_y_sp: 8.5,
            },
        },
        PedalObstacleBox {
            system_index: 0,
            kind: ObstacleKind::Lyric,
            bounds: BoundingBoxSp {
                left_x_sp: 30.0,
                right_x_sp: 48.0,
                top_y_sp: 6.0,
                bottom_y_sp: 9.0,
            },
        },
    ];
    let s1 = match PedalSpanSpec::new(
        String::from("uc_1"),
        PedalKind::UnaCorda,
        PedalNotationStyle::Bracket,
        240,
        1800,
        PedalDepthLevel::Full,
        PedalDepthLevel::Full,
        1,
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    let s2 = match PedalSpanSpec::new(
        String::from("sus_1"),
        PedalKind::Sustain,
        PedalNotationStyle::Bracket,
        240,
        3000,
        PedalDepthLevel::Full,
        PedalDepthLevel::Full,
        1,
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    let plan = match layout_pedal_markings(&[s1, s2], &[sys], &map, &obstacles, &cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let audit = audit_layout_collisions(&plan, &obstacles);
    assert!(audit.is_clean(), "预期零碰撞，实际：{:?}", audit.details_zh);
    let uc_y = plan
        .system_baselines
        .get(&(0, PedalKind::UnaCorda))
        .copied()
        .unwrap_or(0.0);
    let sus_y = plan
        .system_baselines
        .get(&(0, PedalKind::Sustain))
        .copied()
        .unwrap_or(0.0);
    assert!(sus_y >= uc_y + cfg.lane_vertical_spacing_sp - 1e-6);
}

#[test]
fn overlapping_exclusive_spans_and_narrow_notch_warning() {
    let cfg = PedalEngravingConfig::classical_grand_staff();
    let sys = sample_single_system();
    let map = match TickXMapping::linear_uniform(0, 3840, 0.0, 20.0) {
        Ok(m) => m,
        Err(_) => return,
    };
    let a = match PedalSpanSpec::new(
        String::from("a"),
        PedalKind::Sustain,
        PedalNotationStyle::Bracket,
        0,
        1000,
        PedalDepthLevel::Full,
        PedalDepthLevel::Full,
        1,
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    let b = match PedalSpanSpec::new(
        String::from("b"),
        PedalKind::Sustain,
        PedalNotationStyle::Bracket,
        900,
        1800,
        PedalDepthLevel::Full,
        PedalDepthLevel::Full,
        1,
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    let overlap_err = layout_pedal_markings(&[a, b], &[sys], &map, &[], &cfg).err();
    assert!(matches!(
        overlap_err,
        Some(PedalSpecError::OverlappingExclusiveSpan { .. })
    ));

    let mut narrow = match PedalSpanSpec::new(
        String::from("narrow"),
        PedalKind::Sustain,
        PedalNotationStyle::Bracket,
        0,
        80,
        PedalDepthLevel::Full,
        PedalDepthLevel::Full,
        1,
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    narrow.intermediate_points = vec![PedalPoint {
        tick: 40,
        depth: PedalDepthLevel::Full,
        action: PedalActionKind::Change,
    }];
    let narrow_plan = match layout_pedal_markings(&[narrow], &[sys], &map, &[], &cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(narrow_plan.summary.warning_count, 1);
    assert!(narrow_plan.warnings[0].message_zh.contains("空间过窄"));
}

#[test]
fn ped_star_and_text_instruction_styles_emit_expected_glyphs() {
    let cfg = PedalEngravingConfig::romantic_expressive();
    let sys = sample_single_system();
    let map = match TickXMapping::linear_uniform(0, 3840, 2.0, 78.0) {
        Ok(m) => m,
        Err(_) => return,
    };
    let ps = match PedalSpanSpec::new(
        String::from("ps"),
        PedalKind::Sustain,
        PedalNotationStyle::PedStar,
        0,
        1920,
        PedalDepthLevel::Full,
        PedalDepthLevel::Full,
        1,
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    let txt = match PedalSpanSpec::new(
        String::from("txt"),
        PedalKind::UnaCorda,
        PedalNotationStyle::TextInstruction,
        0,
        2400,
        PedalDepthLevel::Full,
        PedalDepthLevel::Full,
        0,
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    let plan = match layout_pedal_markings(&[ps, txt], &[sys], &map, &[], &cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let ps_slice = plan.slices.iter().find(|s| s.span_id == "ps");
    assert!(ps_slice.is_some());
    if let Some(s) = ps_slice {
        assert!(s.glyphs.iter().any(|g| g.kind == PedalGlyphKind::PedSign));
        assert!(
            s.glyphs
                .iter()
                .any(|g| g.kind == PedalGlyphKind::StarRelease)
        );
    }
    let txt_slice = plan.slices.iter().find(|s| s.span_id == "txt");
    assert!(txt_slice.is_some());
    if let Some(s) = txt_slice {
        assert!(s.glyphs.iter().any(|g| g.text == "una corda"));
        assert!(s.glyphs.iter().any(|g| g.text == "tre corde"));
    }
}
