use super::{
    ClefChangeEntry, ClefChangeKind, ClefSymbol, OttavaBracket, OttavaBracketKind,
    OttavaBracketStyle, OttavaClefChangeError, ScoreOttavaClefEngine, StaffPosition,
    SystemBreakWindow, ledger_lines_for_staff_step, midi_to_diatonic_step,
    recommend_ottava_for_notes, resolve_pitch_on_clef,
};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn staff_position_roundtrip_and_bounds() -> Result<(), OttavaClefChangeError> {
    let pos = StaffPosition::new(3, 960);
    let linear = pos.to_linear_tick(3840)?;
    assert_eq!(linear, 3 * 3840 + 960);
    let back = StaffPosition::from_linear_tick(linear, 3840)?;
    assert_eq!(back, pos);
    assert_eq!(
        StaffPosition::new(0, 3840).validate(3840),
        Err(OttavaClefChangeError::TickOutOfMeasureRange)
    );
    assert_eq!(
        StaffPosition::new(0, 0).validate(0),
        Err(OttavaClefChangeError::InvalidTicksPerMeasure)
    );
    Ok(())
}

#[test]
fn clef_step_and_ledger_calculation() -> Result<(), OttavaClefChangeError> {
    assert_eq!(midi_to_diatonic_step(60)?, 35);
    let c4_treble = resolve_pitch_on_clef(60, ClefSymbol::Treble, None)?;
    assert_eq!(c4_treble.staff_step_offset, 5);
    assert_eq!(c4_treble.ledger_lines, 0);

    let c6_treble = resolve_pitch_on_clef(84, ClefSymbol::Treble, None)?;
    assert_eq!(c6_treble.staff_step_offset, 19);
    assert_eq!(c6_treble.ledger_lines, 5);

    let c6_8va =
        resolve_pitch_on_clef(84, ClefSymbol::Treble, Some(OttavaBracketKind::OttavaAlta))?;
    assert_eq!(c6_8va.written_midi, 72);
    assert_eq!(c6_8va.staff_step_offset, 12);
    assert_eq!(c6_8va.ledger_lines, 2);

    assert_eq!(ledger_lines_for_staff_step(-2), 1);
    assert_eq!(ledger_lines_for_staff_step(10), 1);
    assert_eq!(ledger_lines_for_staff_step(0), 0);
    Ok(())
}

#[test]
fn mid_measure_clef_change_validation_and_spacing() -> Result<(), OttavaClefChangeError> {
    let mut engine = ScoreOttavaClefEngine::new(3840, ClefSymbol::Treble)?;
    let mid = ClefChangeEntry::new(
        1,
        0,
        StaffPosition::new(1, 1920),
        ClefSymbol::Bass,
        ClefChangeKind::MidMeasure,
    );
    engine.add_clef_change(mid)?;

    assert_eq!(
        engine.active_clef_at(0, StaffPosition::new(1, 1919)),
        ClefSymbol::Treble
    );
    assert_eq!(
        engine.active_clef_at(0, StaffPosition::new(1, 1920)),
        ClefSymbol::Bass
    );

    let redundant = ClefChangeEntry::new(
        2,
        0,
        StaffPosition::new(2, 0),
        ClefSymbol::Bass,
        ClefChangeKind::MeasureBoundary,
    );
    assert_eq!(
        engine.add_clef_change(redundant),
        Err(OttavaClefChangeError::RedundantClefChange)
    );

    let courtesy = ClefChangeEntry::new(
        3,
        0,
        StaffPosition::new(2, 0),
        ClefSymbol::Bass,
        ClefChangeKind::Courtesy,
    );
    engine.add_clef_change(courtesy)?;

    let mut sys_starts = BTreeSet::new();
    sys_starts.insert(2);
    let spacings = engine.plan_mid_measure_clef_spacings(&sys_starts);
    assert_eq!(spacings.len(), 2);
    assert!(!spacings[0].requires_cautionary_at_prev_system);
    assert!(spacings[1].requires_cautionary_at_prev_system);
    assert!(spacings[0].total_reserve_sp > 3.0);
    Ok(())
}

#[test]
fn ottava_overlap_loco_and_combined_resolution() -> Result<(), OttavaClefChangeError> {
    let mut engine = ScoreOttavaClefEngine::new(3840, ClefSymbol::Treble)?;
    let b1 = OttavaBracket::new(
        10,
        0,
        0,
        OttavaBracketKind::OttavaAlta,
        StaffPosition::new(0, 0),
        StaffPosition::new(2, 0),
    );
    engine.add_ottava_bracket(b1)?;

    let overlap = OttavaBracket::new(
        11,
        0,
        0,
        OttavaBracketKind::QuindicesimaAlta,
        StaffPosition::new(1, 0),
        StaffPosition::new(3, 0),
    );
    assert_eq!(
        engine.add_ottava_bracket(overlap),
        Err(OttavaClefChangeError::OverlappingOttavaBracket)
    );

    let loco = OttavaBracket::new(
        12,
        0,
        0,
        OttavaBracketKind::Loco,
        StaffPosition::new(1, 1920),
        StaffPosition::new(2, 0),
    );
    engine.add_ottava_bracket(loco)?;

    let during = engine.resolve_note(0, 0, StaffPosition::new(0, 960), 84)?;
    assert_eq!(during.active_ottava, Some(OttavaBracketKind::OttavaAlta));
    assert_eq!(during.written_midi, 72);

    let cancelled = engine.resolve_note(0, 0, StaffPosition::new(1, 1920), 84)?;
    assert_eq!(cancelled.active_ottava, None);
    assert_eq!(cancelled.written_midi, 84);
    Ok(())
}

#[test]
fn split_ottava_across_systems_produces_parenthesized_continuation()
-> Result<(), OttavaClefChangeError> {
    let mut engine = ScoreOttavaClefEngine::new(3840, ClefSymbol::Treble)?;
    let mut bracket = OttavaBracket::new(
        20,
        0,
        0,
        OttavaBracketKind::OttavaAlta,
        StaffPosition::new(0, 1920),
        StaffPosition::new(3, 0),
    );
    bracket.style = OttavaBracketStyle::DashedHookEnd;
    engine.add_ottava_bracket(bracket)?;

    let systems = [
        SystemBreakWindow {
            system_index: 0,
            start_measure: 0,
            end_measure: 1,
            start_x_sp: 10.0,
            end_x_sp: 90.0,
            overhang_sp: 2.0,
        },
        SystemBreakWindow {
            system_index: 1,
            start_measure: 2,
            end_measure: 3,
            start_x_sp: 10.0,
            end_x_sp: 90.0,
            overhang_sp: 2.0,
        },
    ];
    let mut measure_x = BTreeMap::new();
    measure_x.insert(0, (10.0, 50.0));
    measure_x.insert(1, (50.0, 90.0));
    measure_x.insert(2, (10.0, 50.0));
    measure_x.insert(3, (50.0, 90.0));

    let segs = engine.split_ottava_across_systems(20, &systems, &measure_x)?;
    assert_eq!(segs.len(), 2);
    assert_eq!(segs[0].text_label, "8va");
    assert!(!segs[0].is_continuation);
    assert!(!segs[0].has_end_hook);
    assert!((segs[0].x_start_sp - 30.0).abs() < 1e-6);
    assert!((segs[0].x_end_sp - 92.0).abs() < 1e-6);

    assert_eq!(segs[1].text_label, "(8va)");
    assert!(segs[1].is_continuation);
    assert!(segs[1].has_end_hook);
    assert!((segs[1].x_end_sp - 50.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn recommendation_digest_and_chinese_errors() -> Result<(), OttavaClefChangeError> {
    let rec_high = recommend_ottava_for_notes(&[81, 84], ClefSymbol::Treble, 2)?;
    assert_eq!(
        rec_high.recommended_kind,
        Some(OttavaBracketKind::OttavaAlta)
    );
    assert!(rec_high.adjusted_max_ledger_lines <= 2);

    let rec_very_high = recommend_ottava_for_notes(&[96, 100], ClefSymbol::Treble, 2)?;
    assert_eq!(
        rec_very_high.recommended_kind,
        Some(OttavaBracketKind::QuindicesimaAlta)
    );

    let mut engine_a = ScoreOttavaClefEngine::new(3840, ClefSymbol::Treble)?;
    let mut engine_b = ScoreOttavaClefEngine::new(3840, ClefSymbol::Treble)?;
    let c = ClefChangeEntry::new(
        1,
        0,
        StaffPosition::new(1, 960),
        ClefSymbol::Alto,
        ClefChangeKind::MidMeasure,
    );
    engine_a.add_clef_change(c.clone())?;
    engine_b.add_clef_change(c)?;
    assert_eq!(engine_a.digest_fnv1a64(), engine_b.digest_fnv1a64());

    let msg = OttavaClefChangeError::OverlappingOttavaBracket.to_string();
    assert!(msg.contains("八度括弧"));
    assert!(!msg.is_ascii());
    Ok(())
}
