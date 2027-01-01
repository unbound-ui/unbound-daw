use std::collections::BTreeMap;

use super::{
    AccidentalBox, AccidentalGlyphMetrics, AccidentalKind, AccidentalLayoutConfig,
    AccidentalLayoutError, AccidentalRequest, AccidentalVisibility, CautionaryReason,
    ColumnAlignment, DiatonicPitch, KeySignatureState, MeasureAccidentalRuleConfig,
    MeasureAccidentalTracker, MeasureNoteEvent, NoteheadAvoidanceMode, NoteheadObstacle,
    PitchLetter, StackingOrderPolicy, build_requests_from_resolutions,
    compare_accidental_stack_order, layout_chord_accidentals,
};

fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn test_accidental_kind_quarter_tone_offsets_and_microtonal_flags() {
    let cases = [
        (AccidentalKind::DoubleFlat, -4, false),
        (AccidentalKind::ThreeQuarterFlat, -3, true),
        (AccidentalKind::Flat, -2, false),
        (AccidentalKind::QuarterFlat, -1, true),
        (AccidentalKind::Natural, 0, false),
        (AccidentalKind::QuarterSharp, 1, true),
        (AccidentalKind::Sharp, 2, false),
        (AccidentalKind::ThreeQuarterSharp, 3, true),
        (AccidentalKind::DoubleSharp, 4, false),
    ];
    for (kind, expected_offset, expected_microtonal) in cases {
        assert_eq!(kind.quarter_tone_offset(), expected_offset);
        assert_eq!(kind.is_microtonal(), expected_microtonal);
        assert!(!kind.display_name_zh().is_empty());
        assert!(kind.default_metrics().is_valid());
    }
}

#[test]
fn test_accidental_box_geometry_and_clearance_collision() {
    let a = AccidentalBox::new(-1.5, -0.5, -1.0, 1.0);
    let b = AccidentalBox::new(-0.4, 0.6, -1.0, 1.0);
    assert!(a.is_valid());
    assert!(approx_eq(a.width(), 1.0));
    assert!(approx_eq(a.height(), 2.0));
    assert!(approx_eq(a.center_x(), -1.0));
    assert!(approx_eq(a.center_y(), 0.0));
    assert!(!a.intersects(b));
    assert!(a.intersects_with_clearance(b, 0.2, 0.0));
    assert!(!a.intersects_with_clearance(b, 0.05, 0.0));

    let padded = a.padded(0.1, 0.2);
    assert!(approx_eq(padded.left, -1.6));
    assert!(approx_eq(padded.right, -0.4));
    assert!(approx_eq(padded.bottom, -1.2));
    assert!(approx_eq(padded.top, 1.2));

    let merged = a.union(b);
    assert!(approx_eq(merged.left, -1.5));
    assert!(approx_eq(merged.right, 0.6));
}

#[test]
fn test_key_signature_fifths_and_custom() -> Result<(), String> {
    let d_major = KeySignatureState::from_fifths(2).map_err(|e| e.to_string())?;
    assert_eq!(
        d_major.accidental_for(PitchLetter::F),
        AccidentalKind::Sharp
    );
    assert_eq!(
        d_major.accidental_for(PitchLetter::C),
        AccidentalKind::Sharp
    );
    assert_eq!(
        d_major.accidental_for(PitchLetter::G),
        AccidentalKind::Natural
    );

    let e_flat_major = KeySignatureState::from_fifths(-3).map_err(|e| e.to_string())?;
    assert_eq!(
        e_flat_major.accidental_for(PitchLetter::B),
        AccidentalKind::Flat
    );
    assert_eq!(
        e_flat_major.accidental_for(PitchLetter::E),
        AccidentalKind::Flat
    );
    assert_eq!(
        e_flat_major.accidental_for(PitchLetter::A),
        AccidentalKind::Flat
    );
    assert_eq!(
        e_flat_major.accidental_for(PitchLetter::D),
        AccidentalKind::Natural
    );

    let err = KeySignatureState::from_fifths(8);
    assert!(matches!(
        err,
        Err(AccidentalLayoutError::InvalidKeySignatureFifths { fifths: 8 })
    ));

    let mut custom = BTreeMap::new();
    custom.insert(PitchLetter::E, AccidentalKind::QuarterFlat);
    custom.insert(PitchLetter::F, AccidentalKind::Natural);
    let modal = KeySignatureState::from_custom(custom);
    assert_eq!(
        modal.accidental_for(PitchLetter::E),
        AccidentalKind::QuarterFlat
    );
    assert_eq!(
        modal.accidental_for(PitchLetter::F),
        AccidentalKind::Natural
    );
    Ok(())
}

#[test]
fn test_gould_classic_two_note_chords_close_vs_wide() -> Result<(), String> {
    let config = AccidentalLayoutConfig::default();
    let noteheads = [
        NoteheadObstacle::standard(1, 0, 0, 1.18),
        NoteheadObstacle::standard(2, 0, 4, 1.18),
    ];
    let close_fifth = [
        AccidentalRequest::standard(1, 0, 0, AccidentalKind::Sharp),
        AccidentalRequest::standard(2, 0, 4, AccidentalKind::Sharp),
    ];
    let res_close =
        layout_chord_accidentals(&close_fifth, &noteheads, &config).map_err(|e| e.to_string())?;
    let high = res_close
        .placement_for(2)
        .ok_or_else(|| "缺少高音排布结果".to_string())?;
    let low = res_close
        .placement_for(1)
        .ok_or_else(|| "缺少低音排布结果".to_string())?;
    assert_eq!(high.column_index, 0);
    assert_eq!(low.column_index, 1);
    assert_eq!(res_close.columns.len(), 2);
    assert!(low.bbox.right < high.bbox.left);

    let wide_seventh = [
        AccidentalRequest::standard(1, 0, 0, AccidentalKind::Sharp),
        AccidentalRequest::standard(2, 0, 7, AccidentalKind::Sharp),
    ];
    let wide_noteheads = [
        NoteheadObstacle::standard(1, 0, 0, 1.18),
        NoteheadObstacle::standard(2, 0, 7, 1.18),
    ];
    let res_wide = layout_chord_accidentals(&wide_seventh, &wide_noteheads, &config)
        .map_err(|e| e.to_string())?;
    let high_w = res_wide
        .placement_for(2)
        .ok_or_else(|| "缺少高音排布结果".to_string())?;
    let low_w = res_wide
        .placement_for(1)
        .ok_or_else(|| "缺少低音排布结果".to_string())?;
    assert_eq!(high_w.column_index, 0);
    assert_eq!(low_w.column_index, 0);
    assert_eq!(res_wide.columns.len(), 1);
    Ok(())
}

#[test]
fn test_gould_classic_triad_chevron_and_octave_alignment() -> Result<(), String> {
    let config = AccidentalLayoutConfig::default();
    let triad_requests = [
        AccidentalRequest::standard(10, 0, 0, AccidentalKind::Sharp),
        AccidentalRequest::standard(11, 0, 2, AccidentalKind::Sharp),
        AccidentalRequest::standard(12, 0, 4, AccidentalKind::Sharp),
    ];
    let triad_noteheads = [
        NoteheadObstacle::standard(10, 0, 0, 1.18),
        NoteheadObstacle::standard(11, 0, 2, 1.18),
        NoteheadObstacle::standard(12, 0, 4, 1.18),
    ];
    let triad_res = layout_chord_accidentals(&triad_requests, &triad_noteheads, &config)
        .map_err(|e| e.to_string())?;
    let top = triad_res
        .placement_for(12)
        .ok_or_else(|| "缺少最高音排布结果".to_string())?;
    let bottom = triad_res
        .placement_for(10)
        .ok_or_else(|| "缺少最低音排布结果".to_string())?;
    let middle = triad_res
        .placement_for(11)
        .ok_or_else(|| "缺少中间音排布结果".to_string())?;
    assert_eq!(top.column_index, 0);
    assert_eq!(bottom.column_index, 1);
    assert_eq!(middle.column_index, 2);
    assert_eq!(triad_res.columns.len(), 3);

    let octave_triad = [
        AccidentalRequest::standard(20, 0, 0, AccidentalKind::Sharp),
        AccidentalRequest::standard(21, 0, 2, AccidentalKind::Sharp),
        AccidentalRequest::standard(22, 0, 7, AccidentalKind::Sharp),
    ];
    let octave_noteheads = [
        NoteheadObstacle::standard(20, 0, 0, 1.18),
        NoteheadObstacle::standard(21, 0, 2, 1.18),
        NoteheadObstacle::standard(22, 0, 7, 1.18),
    ];
    let octave_res = layout_chord_accidentals(&octave_triad, &octave_noteheads, &config)
        .map_err(|e| e.to_string())?;
    let oct_top = octave_res
        .placement_for(22)
        .ok_or_else(|| "缺少八度高音排布结果".to_string())?;
    let oct_bottom = octave_res
        .placement_for(20)
        .ok_or_else(|| "缺少八度低音排布结果".to_string())?;
    let oct_mid = octave_res
        .placement_for(21)
        .ok_or_else(|| "缺少八度中音排布结果".to_string())?;
    assert_eq!(oct_top.column_index, 0);
    assert_eq!(oct_bottom.column_index, 0);
    assert_eq!(oct_mid.column_index, 1);
    assert_eq!(octave_res.columns.len(), 2);
    Ok(())
}

#[test]
fn test_stacking_policies_comparison_strict_vs_outside_in() -> Result<(), String> {
    let requests = [
        AccidentalRequest::standard(1, 0, 0, AccidentalKind::Sharp),
        AccidentalRequest::standard(2, 0, 2, AccidentalKind::Sharp),
        AccidentalRequest::standard(3, 0, 4, AccidentalKind::Sharp),
    ];
    let noteheads = [
        NoteheadObstacle::standard(1, 0, 0, 1.18),
        NoteheadObstacle::standard(2, 0, 2, 1.18),
        NoteheadObstacle::standard(3, 0, 4, 1.18),
    ];

    let mut strict_cfg = AccidentalLayoutConfig::default();
    strict_cfg.stacking_policy = StackingOrderPolicy::TopToBottomStrict;
    let strict_res =
        layout_chord_accidentals(&requests, &noteheads, &strict_cfg).map_err(|e| e.to_string())?;
    assert_eq!(strict_res.placement_for(3).map(|p| p.column_index), Some(0));
    assert_eq!(strict_res.placement_for(2).map(|p| p.column_index), Some(1));
    assert_eq!(strict_res.placement_for(1).map(|p| p.column_index), Some(2));

    let mut outside_cfg = AccidentalLayoutConfig::default();
    outside_cfg.stacking_policy = StackingOrderPolicy::OutsideInAlternating;
    let outside_res =
        layout_chord_accidentals(&requests, &noteheads, &outside_cfg).map_err(|e| e.to_string())?;
    assert_eq!(
        outside_res.placement_for(3).map(|p| p.column_index),
        Some(0)
    );
    assert_eq!(
        outside_res.placement_for(1).map(|p| p.column_index),
        Some(1)
    );
    assert_eq!(
        outside_res.placement_for(2).map(|p| p.column_index),
        Some(2)
    );
    Ok(())
}

#[test]
fn test_double_sharp_compact_vertical_packing_and_microtonals() -> Result<(), String> {
    let config = AccidentalLayoutConfig::default();
    let compact_pair = [
        AccidentalRequest::standard(1, 0, 0, AccidentalKind::DoubleSharp),
        AccidentalRequest::standard(2, 0, 3, AccidentalKind::DoubleSharp),
    ];
    let noteheads = [
        NoteheadObstacle::standard(1, 0, 0, 1.18),
        NoteheadObstacle::standard(2, 0, 3, 1.18),
    ];
    let res =
        layout_chord_accidentals(&compact_pair, &noteheads, &config).map_err(|e| e.to_string())?;
    assert_eq!(res.columns.len(), 1);
    assert_eq!(res.placement_for(1).map(|p| p.column_index), Some(0));
    assert_eq!(res.placement_for(2).map(|p| p.column_index), Some(0));

    let micro_chord = [
        AccidentalRequest::standard(10, 0, 0, AccidentalKind::QuarterFlat),
        AccidentalRequest::standard(11, 0, 1, AccidentalKind::ThreeQuarterSharp),
        AccidentalRequest::cautionary(12, 0, 2, AccidentalKind::ThreeQuarterFlat, true),
    ];
    let micro_heads = [
        NoteheadObstacle::standard(10, 0, 0, 1.18),
        NoteheadObstacle::standard(11, 0, 1, 1.18),
        NoteheadObstacle::standard(12, 0, 2, 1.18),
    ];
    let micro_res =
        layout_chord_accidentals(&micro_chord, &micro_heads, &config).map_err(|e| e.to_string())?;
    assert_eq!(micro_res.microtonal_count, 3);
    assert_eq!(micro_res.cautionary_count, 1);
    assert_eq!(micro_res.columns.len(), 3);
    let caut = micro_res
        .placement_for(12)
        .ok_or_else(|| "缺少提示性微分音排布结果".to_string())?;
    assert!(caut.bbox.width() > AccidentalKind::ThreeQuarterFlat.default_metrics().width);
    Ok(())
}

#[test]
fn test_cross_voice_displaced_notehead_avoidance_uniform_vs_per_zone() -> Result<(), String> {
    let requests = [
        AccidentalRequest::standard(1, 1, 0, AccidentalKind::Flat),
        AccidentalRequest::standard(2, 0, 8, AccidentalKind::Sharp),
    ];
    let noteheads = [
        NoteheadObstacle::displaced(1, 1, 0, -1.18, 1.18),
        NoteheadObstacle::standard(2, 0, 8, 1.18),
    ];

    let mut uniform_cfg = AccidentalLayoutConfig::default();
    uniform_cfg.avoidance_mode = NoteheadAvoidanceMode::UniformChordAnchor;
    let uniform_res =
        layout_chord_accidentals(&requests, &noteheads, &uniform_cfg).map_err(|e| e.to_string())?;
    let u_high = uniform_res
        .placement_for(2)
        .ok_or_else(|| "缺少高音统一锚点结果".to_string())?;
    let u_low = uniform_res
        .placement_for(1)
        .ok_or_else(|| "缺少低音统一锚点结果".to_string())?;
    assert!(approx_eq(
        u_high.bbox.right,
        -1.18 - uniform_cfg.notehead_to_accidental_gap
    ));
    assert!(approx_eq(
        u_low.bbox.right,
        -1.18 - uniform_cfg.notehead_to_accidental_gap
    ));

    let mut zone_cfg = AccidentalLayoutConfig::default();
    zone_cfg.avoidance_mode = NoteheadAvoidanceMode::PerZoneObstacleAvoidance;
    let zone_res =
        layout_chord_accidentals(&requests, &noteheads, &zone_cfg).map_err(|e| e.to_string())?;
    let z_high = zone_res
        .placement_for(2)
        .ok_or_else(|| "缺少高音分区避让结果".to_string())?;
    let z_low = zone_res
        .placement_for(1)
        .ok_or_else(|| "缺少低音分区避让结果".to_string())?;
    assert!(approx_eq(
        z_high.bbox.right,
        -zone_cfg.notehead_to_accidental_gap
    ));
    assert!(approx_eq(
        z_low.bbox.right,
        -1.18 - zone_cfg.notehead_to_accidental_gap
    ));
    assert!(z_high.bbox.right > u_high.bbox.right);
    Ok(())
}

#[test]
fn test_measure_tracker_carry_cross_octave_and_barline_cautionary() {
    let mut tracker = MeasureAccidentalTracker::new(
        KeySignatureState::c_major(),
        MeasureAccidentalRuleConfig::default(),
    );

    let f4_sharp = MeasureNoteEvent {
        note_id: 1,
        voice_id: 0,
        pitch: DiatonicPitch::new(PitchLetter::F, 4),
        sounding_accidental: AccidentalKind::Sharp,
        is_tied_continuation: false,
        force_show: false,
        force_cautionary: false,
        shared_notehead_group: None,
    };
    let r1 = tracker.resolve_note(&f4_sharp);
    assert_eq!(r1.displayed_accidental, Some(AccidentalKind::Sharp));
    assert_eq!(r1.visibility, AccidentalVisibility::Standard);

    let f4_sharp_repeat = MeasureNoteEvent {
        note_id: 2,
        ..f4_sharp
    };
    let r2 = tracker.resolve_note(&f4_sharp_repeat);
    assert_eq!(r2.displayed_accidental, None);
    assert_eq!(r2.visibility, AccidentalVisibility::Hidden);

    let f5_natural = MeasureNoteEvent {
        note_id: 3,
        voice_id: 0,
        pitch: DiatonicPitch::new(PitchLetter::F, 5),
        sounding_accidental: AccidentalKind::Natural,
        is_tied_continuation: false,
        force_show: false,
        force_cautionary: false,
        shared_notehead_group: None,
    };
    let r3 = tracker.resolve_note(&f5_natural);
    assert_eq!(r3.displayed_accidental, Some(AccidentalKind::Natural));
    assert_eq!(
        r3.visibility,
        AccidentalVisibility::Cautionary {
            parenthesized: true,
            reason: CautionaryReason::CrossOctaveConflict,
        }
    );

    let f4_tied = MeasureNoteEvent {
        note_id: 4,
        voice_id: 0,
        pitch: DiatonicPitch::new(PitchLetter::F, 4),
        sounding_accidental: AccidentalKind::Natural,
        is_tied_continuation: true,
        force_show: false,
        force_cautionary: false,
        shared_notehead_group: None,
    };
    let r4 = tracker.resolve_note(&f4_tied);
    assert_eq!(r4.displayed_accidental, None);

    tracker.advance_measure();
    let f4_next_measure_nat = MeasureNoteEvent {
        note_id: 5,
        voice_id: 0,
        pitch: DiatonicPitch::new(PitchLetter::F, 4),
        sounding_accidental: AccidentalKind::Natural,
        is_tied_continuation: false,
        force_show: false,
        force_cautionary: false,
        shared_notehead_group: None,
    };
    let r5 = tracker.resolve_note(&f4_next_measure_nat);
    assert_eq!(r5.displayed_accidental, None);

    let mut tracker2 = MeasureAccidentalTracker::new(
        KeySignatureState::c_major(),
        MeasureAccidentalRuleConfig::default(),
    );
    let _ = tracker2.resolve_note(&f4_sharp);
    tracker2.advance_measure();
    let r6 = tracker2.resolve_note(&f4_next_measure_nat);
    assert_eq!(r6.displayed_accidental, Some(AccidentalKind::Natural));
    assert_eq!(
        r6.visibility,
        AccidentalVisibility::Cautionary {
            parenthesized: true,
            reason: CautionaryReason::PreviousMeasureAlteration,
        }
    );
}

#[test]
fn test_shared_notehead_dedup_and_cross_voice_cautionary_and_pipeline() -> Result<(), String> {
    let mut tracker = MeasureAccidentalTracker::new(
        KeySignatureState::c_major(),
        MeasureAccidentalRuleConfig::default(),
    );
    let beat_events = [
        MeasureNoteEvent {
            note_id: 100,
            voice_id: 0,
            pitch: DiatonicPitch::new(PitchLetter::C, 5),
            sounding_accidental: AccidentalKind::Sharp,
            is_tied_continuation: false,
            force_show: false,
            force_cautionary: false,
            shared_notehead_group: Some(7),
        },
        MeasureNoteEvent {
            note_id: 101,
            voice_id: 1,
            pitch: DiatonicPitch::new(PitchLetter::C, 5),
            sounding_accidental: AccidentalKind::Sharp,
            is_tied_continuation: false,
            force_show: false,
            force_cautionary: false,
            shared_notehead_group: Some(7),
        },
        MeasureNoteEvent {
            note_id: 102,
            voice_id: 1,
            pitch: DiatonicPitch::new(PitchLetter::C, 4),
            sounding_accidental: AccidentalKind::Natural,
            is_tied_continuation: false,
            force_show: false,
            force_cautionary: false,
            shared_notehead_group: None,
        },
    ];
    let resolutions = tracker.resolve_beat_chord(&beat_events);
    assert_eq!(
        resolutions[0].displayed_accidental,
        Some(AccidentalKind::Sharp)
    );
    assert_eq!(resolutions[1].displayed_accidental, None);
    assert_eq!(
        resolutions[2].displayed_accidental,
        Some(AccidentalKind::Natural)
    );
    assert_eq!(
        resolutions[2].visibility,
        AccidentalVisibility::Cautionary {
            parenthesized: true,
            reason: CautionaryReason::CrossOctaveConflict,
        }
    );

    let middle_b4 = DiatonicPitch::new(PitchLetter::B, 4);
    let requests = build_requests_from_resolutions(&resolutions, middle_b4);
    assert_eq!(requests.len(), 2);

    let noteheads = [
        NoteheadObstacle::standard(100, 0, 1, 1.18),
        NoteheadObstacle::standard(102, 1, -6, 1.18),
    ];
    let config = AccidentalLayoutConfig::default();
    let layout =
        layout_chord_accidentals(&requests, &noteheads, &config).map_err(|e| e.to_string())?;
    assert_eq!(layout.placements.len(), 2);
    assert_eq!(layout.cautionary_count, 1);
    assert_eq!(layout.columns.len(), 1);
    assert!(layout.pre_chord_left_extension > 1.0);
    assert!(layout.summary_zh().contains("临时变音记号"));
    Ok(())
}

#[test]
fn test_centered_column_alignment_and_total_width_bounds() -> Result<(), String> {
    let mut config = AccidentalLayoutConfig::default();
    config.column_alignment = ColumnAlignment::Centered;
    let requests = [
        AccidentalRequest::standard(1, 0, 0, AccidentalKind::DoubleFlat),
        AccidentalRequest::standard(2, 0, 8, AccidentalKind::Natural),
    ];
    let noteheads = [
        NoteheadObstacle::standard(1, 0, 0, 1.20),
        NoteheadObstacle::standard(2, 0, 8, 1.20),
    ];
    let res =
        layout_chord_accidentals(&requests, &noteheads, &config).map_err(|e| e.to_string())?;
    assert_eq!(res.columns.len(), 1);
    let df = res
        .placement_for(1)
        .ok_or_else(|| "缺少重降号排布结果".to_string())?;
    let nat = res
        .placement_for(2)
        .ok_or_else(|| "缺少还原号排布结果".to_string())?;
    assert!(approx_eq(df.bbox.center_x(), nat.bbox.center_x()));
    assert!(approx_eq(
        res.accidental_total_width,
        AccidentalKind::DoubleFlat.default_metrics().width
    ));
    let expected_left =
        -config.notehead_to_accidental_gap - AccidentalKind::DoubleFlat.default_metrics().width;
    assert!(approx_eq(res.left_boundary_x, expected_left));
    assert!(approx_eq(res.pre_chord_left_extension, -expected_left));
    assert!(approx_eq(res.chord_total_width, 1.20 - expected_left));
    Ok(())
}

#[test]
fn test_empty_requests_and_validation_errors_in_chinese() -> Result<(), String> {
    let config = AccidentalLayoutConfig::default();
    let noteheads = [NoteheadObstacle::displaced(1, 0, 0, -1.18, 1.18)];
    let empty_res =
        layout_chord_accidentals(&[], &noteheads, &config).map_err(|e| e.to_string())?;
    assert!(empty_res.placements.is_empty());
    assert!(approx_eq(empty_res.accidental_total_width, 0.0));
    assert!(approx_eq(empty_res.pre_chord_left_extension, 1.18));
    assert_eq!(empty_res.max_column_index, None);

    let dup_req = [
        AccidentalRequest::standard(7, 0, 0, AccidentalKind::Sharp),
        AccidentalRequest::standard(7, 0, 2, AccidentalKind::Flat),
    ];
    let dup_err = layout_chord_accidentals(&dup_req, &[], &config);
    match dup_err {
        Err(err) => assert!(err.to_string().contains("重复的音符编号")),
        Ok(_) => return Err("预期应返回重复音符编号错误".to_string()),
    }

    let mut bad_cfg = AccidentalLayoutConfig::default();
    bad_cfg.column_gap = -0.1;
    let gap_err = layout_chord_accidentals(&[], &[], &bad_cfg);
    match gap_err {
        Err(err) => assert!(err.to_string().contains("布局间距参数无效")),
        Ok(_) => return Err("预期应返回间距参数无效错误".to_string()),
    }

    let mut tiny_col_cfg = AccidentalLayoutConfig::default();
    tiny_col_cfg.max_columns = 1;
    let two_close = [
        AccidentalRequest::standard(1, 0, 0, AccidentalKind::Sharp),
        AccidentalRequest::standard(2, 0, 1, AccidentalKind::Flat),
    ];
    let col_err = layout_chord_accidentals(&two_close, &[], &tiny_col_cfg);
    match col_err {
        Err(err) => assert!(err.to_string().contains("列堆叠数量超出上限")),
        Ok(_) => return Err("预期应返回列堆叠上限错误".to_string()),
    }

    let mut bad_metric_cfg = AccidentalLayoutConfig::default();
    bad_metric_cfg.custom_metrics.insert(
        AccidentalKind::Sharp,
        AccidentalGlyphMetrics::new(0.0, 1.0, 1.0),
    );
    let metric_err = layout_chord_accidentals(&[], &[], &bad_metric_cfg);
    match metric_err {
        Err(err) => assert!(err.to_string().contains("字形度量无效")),
        Ok(_) => return Err("预期应返回字形度量无效错误".to_string()),
    }
    Ok(())
}

#[test]
fn test_cross_voice_same_pitch_unison_conflict_and_stack_ordering() -> Result<(), String> {
    let requests = [
        AccidentalRequest::standard(1, 0, 2, AccidentalKind::Sharp),
        AccidentalRequest::standard(2, 1, 2, AccidentalKind::Natural),
    ];
    let noteheads = [
        NoteheadObstacle::standard(1, 0, 2, 1.18),
        NoteheadObstacle::displaced(2, 1, 2, 1.18, 1.18),
    ];
    let config = AccidentalLayoutConfig::default();
    let res =
        layout_chord_accidentals(&requests, &noteheads, &config).map_err(|e| e.to_string())?;
    assert_eq!(res.columns.len(), 2);
    let mut ordered = res.placements.clone();
    ordered.sort_by(compare_accidental_stack_order);
    assert_eq!(ordered[0].column_index, 0);
    assert_eq!(ordered[0].voice_id, 0);
    assert_eq!(ordered[1].column_index, 1);
    assert_eq!(ordered[1].voice_id, 1);
    Ok(())
}

#[test]
fn test_diatonic_pitch_roundtrip_and_cautionary_reason_labels() {
    for letter in PitchLetter::all() {
        assert!(!letter.display_name_zh().is_empty());
        let p = DiatonicPitch::new(letter, 4);
        assert_eq!(DiatonicPitch::from_diatonic_number(p.diatonic_number()), p);
    }
    let reasons = [
        CautionaryReason::CrossOctaveConflict,
        CautionaryReason::PreviousMeasureAlteration,
        CautionaryReason::CrossVoiceSameStaff,
        CautionaryReason::ExplicitUserCautionary,
    ];
    for reason in reasons {
        assert!(!reason.display_name_zh().is_empty());
    }
}
