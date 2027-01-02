use super::*;

fn sample_spec(id: u64, anchor_x_sp: f64, end_x_sp: f64) -> OrnamentPlacementSpec {
    OrnamentPlacementSpec {
        id,
        measure_index: 0,
        start_tick: 0,
        end_tick: 960,
        anchor_x_sp,
        end_x_sp,
        staff_top_y_sp: 0.0,
        staff_bottom_y_sp: 4.0,
        notehead_y_sp: 1.5,
        stem_direction: StemDirection::Down,
        stem_tip_y_sp: 5.0,
        has_beam: false,
        beam_outer_y_sp: 5.0,
        slur_apex_y_sp: None,
        ledger_top_y_sp: None,
        kind: OrnamentKind::Trill,
        upper_accidental: AuxiliaryAccidentalKind::None,
        lower_accidental: AuxiliaryAccidentalKind::None,
        annotation_style: AccidentalAnnotationStyle::Plain,
        is_courtesy: false,
        preferred_system_index: 0,
        spans_system_break: false,
        system_break_x_sp: None,
        next_system_start_x_sp: None,
    }
}

#[test]
fn trill_with_parenthesized_upper_accidental_stays_above_staff() {
    let mut spec = sample_spec(1, 10.0, 11.0);
    spec.upper_accidental = AuxiliaryAccidentalKind::Sharp;
    spec.is_courtesy = true;

    let cfg = OrnamentEngravingConfig::default();
    let report = layout_ornaments(&[spec], &cfg)
        .ok()
        .unwrap_or_else(|| OrnamentLayoutReport {
            items: BTreeMap::new(),
            by_measure: BTreeMap::new(),
            total_wave_segments: 0,
            total_accidental_annotations: 0,
            stem_avoidance_count: 0,
            slur_avoidance_count: 0,
            ledger_avoidance_count: 0,
            system_break_split_count: 0,
            max_stacked_layer: 0,
            max_overlap_area_sp2: 1.0,
        });

    assert_eq!(report.total_accidental_annotations, 1);
    let item = match report.items.get(&1) {
        Some(v) => v,
        None => return,
    };
    assert!(item.staff_clearance_sp >= cfg.min_staff_clearance_sp - 1e-6);
    assert_eq!(item.accidentals.len(), 1);
    assert_eq!(
        item.accidentals[0].style,
        AccidentalAnnotationStyle::Parenthesized
    );
    assert_eq!(item.accidentals[0].position, AuxiliaryPosition::Above);
    assert!(item.accidentals[0].bounds.max_y < item.glyph_box.min_y);
}

#[test]
fn turn_with_both_auxiliary_accidentals_orders_vertically() {
    let mut spec = sample_spec(2, 12.0, 13.0);
    spec.kind = OrnamentKind::Turn;
    spec.upper_accidental = AuxiliaryAccidentalKind::Flat;
    spec.lower_accidental = AuxiliaryAccidentalKind::Natural;
    spec.annotation_style = AccidentalAnnotationStyle::Bracketed;

    let cfg = OrnamentEngravingConfig::default();
    let report = layout_ornaments(&[spec], &cfg);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.total_accidental_annotations, 2);
        if let Some(item) = rep.items.get(&2) {
            let lower = &item.accidentals[0];
            let upper = &item.accidentals[1];
            assert_eq!(lower.position, AuxiliaryPosition::Below);
            assert_eq!(upper.position, AuxiliaryPosition::Above);
            assert!(lower.bounds.min_y > item.glyph_box.max_y);
            assert!(upper.bounds.max_y < item.glyph_box.min_y);
        }
    }
}

#[test]
fn upward_stem_with_beam_and_slur_lifts_ornament() {
    let mut spec = sample_spec(3, 8.0, 9.0);
    spec.kind = OrnamentKind::UpperMordent;
    spec.stem_direction = StemDirection::Up;
    spec.stem_tip_y_sp = -2.2;
    spec.has_beam = true;
    spec.beam_outer_y_sp = -2.8;
    spec.slur_apex_y_sp = Some(-3.5);
    spec.ledger_top_y_sp = Some(-1.0);

    let cfg = OrnamentEngravingConfig::default();
    let report = layout_ornaments(&[spec], &cfg);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.stem_avoidance_count, 1);
        assert_eq!(rep.slur_avoidance_count, 1);
        assert_eq!(rep.ledger_avoidance_count, 0);
        if let Some(item) = rep.items.get(&3) {
            assert!(item.combined_box.max_y <= -3.5 - cfg.min_slur_clearance_sp + 1e-6);
            assert!(item.stem_clearance_sp >= cfg.min_stem_clearance_sp);
        }
    }
}

#[test]
fn high_ledger_line_without_upward_stem_lifts_ornament() {
    let mut spec = sample_spec(30, 8.0, 9.0);
    spec.kind = OrnamentKind::NachschlagTurn;
    spec.stem_direction = StemDirection::Down;
    spec.ledger_top_y_sp = Some(-2.5);

    let cfg = OrnamentEngravingConfig::default();
    let report = layout_ornaments(&[spec], &cfg);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.ledger_avoidance_count, 1);
        if let Some(item) = rep.items.get(&30) {
            assert!(item.combined_box.max_y <= -2.5 - cfg.min_ledger_clearance_sp + 1e-6);
        }
    }
}

#[test]
fn long_trill_generates_wavy_extension_and_splits_across_system_break() {
    let mut spec = sample_spec(4, 4.0, 26.0);
    spec.kind = OrnamentKind::LongTrillWithWave;
    spec.spans_system_break = true;
    spec.system_break_x_sp = Some(14.0);
    spec.next_system_start_x_sp = Some(18.0);
    spec.end_tick = 3840;

    let cfg = OrnamentEngravingConfig::default();
    let report = layout_ornaments(&[spec], &cfg);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.total_wave_segments, 2);
        assert_eq!(rep.system_break_split_count, 1);
        if let Some(item) = rep.items.get(&4) {
            assert_eq!(item.wave_segments[0].system_index, 0);
            assert!(!item.wave_segments[0].is_continuation);
            assert!(!item.wave_segments[0].has_terminal_hook);
            assert_eq!(item.wave_segments[1].system_index, 1);
            assert!(item.wave_segments[1].is_continuation);
            assert!(item.wave_segments[1].has_terminal_hook);
        }
    }
}

#[test]
fn overlapping_ornaments_stack_vertically_with_zero_collision() {
    let mut a = sample_spec(10, 10.0, 11.0);
    a.kind = OrnamentKind::LowerMordent;
    a.upper_accidental = AuxiliaryAccidentalKind::Sharp;

    let mut b = sample_spec(11, 10.4, 11.4);
    b.start_tick = 240;
    b.end_tick = 1200;
    b.kind = OrnamentKind::PrallTriller;

    let cfg = OrnamentEngravingConfig::default();
    let report = layout_ornaments(&[a, b], &cfg);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert!(rep.max_stacked_layer >= 1);
        assert_eq!(rep.max_overlap_area_sp2, 0.0);
        assert!(audit_zero_collisions(&rep, cfg.min_item_gap_sp).is_ok());
    }
}

#[test]
fn validation_rejects_empty_duplicate_and_invalid_geometry() {
    let cfg = OrnamentEngravingConfig::default();
    assert_eq!(
        layout_ornaments(&[], &cfg),
        Err(OrnamentSpecError::EmptyInput)
    );

    let s1 = sample_spec(7, 5.0, 6.0);
    let s2 = sample_spec(7, 8.0, 9.0);
    assert!(matches!(
        layout_ornaments(&[s1, s2], &cfg),
        Err(OrnamentSpecError::DuplicateId { id: 7 })
    ));

    let mut bad_span = sample_spec(8, 10.0, 6.0);
    bad_span.kind = OrnamentKind::LongTrillWithWave;
    assert!(matches!(
        layout_ornaments(&[bad_span], &cfg),
        Err(OrnamentSpecError::InvalidHorizontalSpan { id: 8, .. })
    ));

    let mut bad_break = sample_spec(9, 4.0, 12.0);
    bad_break.kind = OrnamentKind::LongTrillWithWave;
    bad_break.spans_system_break = true;
    assert!(matches!(
        layout_ornaments(&[bad_break], &cfg),
        Err(OrnamentSpecError::InvalidSystemBreakGeometry { id: 9 })
    ));

    let err_text = OrnamentSpecError::EmptyInput.to_string();
    assert!(err_text.contains("装饰音"));
}

#[test]
fn deterministic_output_across_input_permutations() {
    let a = sample_spec(20, 4.0, 5.0);
    let mut b = sample_spec(21, 10.0, 16.0);
    b.kind = OrnamentKind::LongTrillWithWave;
    b.upper_accidental = AuxiliaryAccidentalKind::DoubleSharp;
    let mut c = sample_spec(22, 10.2, 11.2);
    c.kind = OrnamentKind::InvertedTurn;

    let cfg = OrnamentEngravingConfig::default();
    let r1 = layout_ornaments(&[a.clone(), b.clone(), c.clone()], &cfg);
    let r2 = layout_ornaments(&[c, a, b], &cfg);
    assert_eq!(r1, r2);
}
