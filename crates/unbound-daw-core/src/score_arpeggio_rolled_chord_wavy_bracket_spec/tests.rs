use std::collections::BTreeMap;

use super::{
    AccidentalColumnObstacle, ArpeggioArrowDirection, ArpeggioChordNote, ArpeggioEngravingMetrics,
    ArpeggioLayoutRequest, ArpeggioMarkKind, ArpeggioRollTimingMode, ArpeggioSpecError,
    CrossStaffSpanMode, RollSpreadCurve, RollStartAnchor, RollTailAlignmentPolicy,
    RolledChordPlaybackPolicy, SplitStaffPlaybackSync, compute_arpeggio_layout,
    compute_rolled_chord_playback,
};

fn grand_staff_map() -> BTreeMap<u8, f64> {
    let mut map = BTreeMap::new();
    map.insert(0, 10.0);
    map.insert(1, 20.0);
    map
}

fn make_note(
    note_id: u64,
    staff_index: u8,
    midi_pitch: u8,
    pitch_step_from_middle_line: i16,
    notehead_left_x_sp: f64,
    ledger_left_x_sp: Option<f64>,
    base_duration_ticks: u64,
) -> ArpeggioChordNote {
    ArpeggioChordNote {
        note_id,
        staff_index,
        voice_index: 0,
        midi_pitch,
        pitch_step_from_middle_line,
        notehead_left_x_sp,
        ledger_left_x_sp,
        base_duration_ticks,
    }
}

#[test]
fn test_single_staff_wavy_ascending_and_descending_arrows() -> Result<(), String> {
    let mut staves = BTreeMap::new();
    staves.insert(0, 10.0);

    let notes = vec![
        make_note(1, 0, 60, -6, 12.0, Some(11.6), 960),
        make_note(2, 0, 64, -4, 12.0, None, 960),
        make_note(3, 0, 67, -2, 12.0, None, 960),
    ];

    let req_up = ArpeggioLayoutRequest {
        mark_kind: ArpeggioMarkKind::WavyAscending,
        show_direction_arrow: true,
        span_mode: CrossStaffSpanMode::SingleStaff,
        staff_middle_line_y_sp: staves.clone(),
        notes: notes.clone(),
        accidental_obstacles: Vec::new(),
        previous_column_right_x_sp: None,
        metrics: ArpeggioEngravingMetrics::default(),
    };
    let res_up = compute_arpeggio_layout(&req_up).map_err(|e| e.to_string())?;
    assert_eq!(res_up.segments.len(), 1);
    let seg_up = &res_up.segments[0];
    assert!(seg_up.wave_cycle_count >= 2);
    assert!(seg_up.bracket_geometry.is_none());
    let arrow_up = match seg_up.arrow_head {
        Some(a) => a,
        None => return Err("上行波浪线应生成向上箭头".to_string()),
    };
    assert_eq!(arrow_up.direction, ArpeggioArrowDirection::Upward);
    assert!((arrow_up.tip_y_sp - seg_up.top_y_sp).abs() < 1e-6);

    let req_down = ArpeggioLayoutRequest {
        mark_kind: ArpeggioMarkKind::WavyDescending,
        show_direction_arrow: false,
        span_mode: CrossStaffSpanMode::SingleStaff,
        staff_middle_line_y_sp: staves,
        notes,
        accidental_obstacles: Vec::new(),
        previous_column_right_x_sp: None,
        metrics: ArpeggioEngravingMetrics::default(),
    };
    let res_down = compute_arpeggio_layout(&req_down).map_err(|e| e.to_string())?;
    let seg_down = &res_down.segments[0];
    let arrow_down = match seg_down.arrow_head {
        Some(a) => a,
        None => return Err("下行波浪线必须强制包含向下反向箭头".to_string()),
    };
    assert_eq!(arrow_down.direction, ArpeggioArrowDirection::Downward);
    assert!((arrow_down.tip_y_sp - seg_down.bottom_y_sp).abs() < 1e-6);
    Ok(())
}

#[test]
fn test_non_arpeggio_bracket_geometry_and_zero_roll() -> Result<(), String> {
    let notes = vec![
        make_note(10, 0, 60, -6, 15.0, None, 960),
        make_note(11, 0, 67, -2, 15.0, None, 960),
        make_note(12, 1, 48, -2, 15.0, None, 960),
    ];

    let req = ArpeggioLayoutRequest {
        mark_kind: ArpeggioMarkKind::NonArpeggioBracket,
        show_direction_arrow: true,
        span_mode: CrossStaffSpanMode::GrandStaffUnified,
        staff_middle_line_y_sp: grand_staff_map(),
        notes: notes.clone(),
        accidental_obstacles: Vec::new(),
        previous_column_right_x_sp: None,
        metrics: ArpeggioEngravingMetrics::default(),
    };
    let res = compute_arpeggio_layout(&req).map_err(|e| e.to_string())?;
    assert_eq!(res.segments.len(), 1);
    let seg = &res.segments[0];
    assert_eq!(seg.wave_cycle_count, 0);
    assert!(seg.arrow_head.is_none());
    assert!(seg.bridged_staff_gap_sp > 5.0);
    assert_eq!(seg.spanned_staves.len(), 2);

    let bracket = match seg.bracket_geometry {
        Some(b) => b,
        None => return Err("非琶音方括号应输出方括号几何结构".to_string()),
    };
    assert!(bracket.hook_end_x_sp > bracket.spine_x_sp);
    assert!(bracket.bottom_y_sp > bracket.top_y_sp);

    let policy =
        RolledChordPlaybackPolicy::default_for_mark(ArpeggioMarkKind::NonArpeggioBracket, 120.0, 0);
    let plan = compute_rolled_chord_playback(&policy, &notes).map_err(|e| e.to_string())?;
    assert!(!plan.is_rolled);
    assert_eq!(plan.total_spread_ticks, 0);
    assert!(plan.all_tails_aligned);
    for entry in &plan.notes {
        assert_eq!(entry.onset_offset_ticks, 0);
        assert_eq!(entry.effective_start_tick, 0);
        assert_eq!(entry.effective_duration_ticks, 960);
    }
    Ok(())
}

#[test]
fn test_grand_staff_unified_vs_split_per_staff_and_accidental_retreat() -> Result<(), String> {
    let notes = vec![
        make_note(1, 0, 73, 2, 20.0, None, 960),
        make_note(2, 0, 68, -1, 20.0, None, 960),
        make_note(3, 1, 56, 2, 20.0, None, 960),
        make_note(4, 1, 49, -3, 20.0, None, 960),
    ];

    let obstacles = vec![
        AccidentalColumnObstacle {
            staff_index: 0,
            column_index: 0,
            left_x_sp: 18.2,
            right_x_sp: 19.2,
            top_y_sp: 8.5,
            bottom_y_sp: 11.0,
        },
        AccidentalColumnObstacle {
            staff_index: 1,
            column_index: 1,
            left_x_sp: 16.5,
            right_x_sp: 17.6,
            top_y_sp: 18.5,
            bottom_y_sp: 22.0,
        },
    ];

    let req_unified = ArpeggioLayoutRequest {
        mark_kind: ArpeggioMarkKind::WavyAscending,
        show_direction_arrow: false,
        span_mode: CrossStaffSpanMode::GrandStaffUnified,
        staff_middle_line_y_sp: grand_staff_map(),
        notes: notes.clone(),
        accidental_obstacles: obstacles.clone(),
        previous_column_right_x_sp: Some(15.2),
        metrics: ArpeggioEngravingMetrics::default(),
    };
    let res_unified = compute_arpeggio_layout(&req_unified).map_err(|e| e.to_string())?;
    assert!(res_unified.all_clearances_verified);
    assert_eq!(res_unified.segments.len(), 1);
    let unified_seg = &res_unified.segments[0];
    assert_eq!(unified_seg.clearance.collided_accidental_count, 2);
    assert!(unified_seg.clearance.resolved_right_x_sp <= 16.5 - 0.45 + 1e-6);
    assert!(unified_seg.clearance.retreat_offset_sp > 3.0);
    assert!(unified_seg.clearance.required_left_column_expansion_sp > 0.0);

    let req_split = ArpeggioLayoutRequest {
        mark_kind: ArpeggioMarkKind::WavyAscending,
        show_direction_arrow: false,
        span_mode: CrossStaffSpanMode::GrandStaffSplitPerStaff,
        staff_middle_line_y_sp: grand_staff_map(),
        notes,
        accidental_obstacles: obstacles,
        previous_column_right_x_sp: Some(15.2),
        metrics: ArpeggioEngravingMetrics::default(),
    };
    let res_split = compute_arpeggio_layout(&req_split).map_err(|e| e.to_string())?;
    assert!(res_split.all_clearances_verified);
    assert_eq!(res_split.segments.len(), 2);
    assert!(
        res_split.segments[0].clearance.resolved_right_x_sp
            > res_split.segments[1].clearance.resolved_right_x_sp
    );
    Ok(())
}

#[test]
fn test_rolled_chord_playback_tempo_ratio_before_beat_and_tail_alignment() -> Result<(), String> {
    let notes = vec![
        make_note(101, 1, 48, -2, 12.0, None, 960),
        make_note(102, 1, 55, 2, 12.0, None, 960),
        make_note(103, 0, 64, -4, 12.0, None, 960),
        make_note(104, 0, 72, 1, 12.0, None, 960),
    ];

    let mut policy =
        RolledChordPlaybackPolicy::default_for_mark(ArpeggioMarkKind::WavyAscending, 120.0, 1920);
    policy.timing_mode = ArpeggioRollTimingMode::BeatFractionRatio {
        beat_fraction: 0.25,
    };
    policy.tail_alignment = RollTailAlignmentPolicy::AlignAllTailsToChordEnd;

    let plan_on = compute_rolled_chord_playback(&policy, &notes).map_err(|e| e.to_string())?;
    assert!(plan_on.is_rolled);
    assert_eq!(plan_on.total_spread_ticks, 240);
    assert!((plan_on.total_spread_ms - 125.0).abs() < 1e-6);
    assert!(plan_on.all_tails_aligned);
    assert_eq!(plan_on.max_end_tick, 2880);
    assert_eq!(plan_on.notes[0].note_id, 101);
    assert_eq!(plan_on.notes[0].onset_offset_ticks, 0);
    assert_eq!(plan_on.notes[3].note_id, 104);
    assert_eq!(plan_on.notes[3].onset_offset_ticks, 240);
    assert_eq!(plan_on.notes[3].effective_duration_ticks, 720);

    policy.mark_kind = ArpeggioMarkKind::WavyDescending;
    policy.start_anchor = RollStartAnchor::BeforeBeat;
    policy.spread_curve = RollSpreadCurve::Accelerando;
    let plan_before = compute_rolled_chord_playback(&policy, &notes).map_err(|e| e.to_string())?;
    assert_eq!(plan_before.notes[0].note_id, 104);
    assert_eq!(plan_before.notes[0].onset_offset_ticks, -240);
    assert_eq!(plan_before.notes[0].effective_start_tick, 1680);
    assert_eq!(plan_before.notes[3].note_id, 101);
    assert_eq!(plan_before.notes[3].onset_offset_ticks, 0);
    assert_eq!(plan_before.notes[3].effective_start_tick, 1920);
    assert!(plan_before.all_tails_aligned);
    assert_eq!(plan_before.max_end_tick, 2880);

    policy.tail_alignment = RollTailAlignmentPolicy::PreserveOriginalDuration;
    let plan_preserve =
        compute_rolled_chord_playback(&policy, &notes).map_err(|e| e.to_string())?;
    assert!(!plan_preserve.all_tails_aligned);
    for entry in &plan_preserve.notes {
        assert_eq!(entry.effective_duration_ticks, 960);
    }
    Ok(())
}

#[test]
fn test_tempo_adaptive_split_staff_simultaneous_and_sustain_ceiling() -> Result<(), String> {
    let notes = vec![
        make_note(1, 0, 64, -4, 14.0, None, 480),
        make_note(2, 0, 72, 1, 14.0, None, 480),
        make_note(3, 1, 48, -2, 14.0, None, 480),
        make_note(4, 1, 55, 2, 14.0, None, 480),
    ];

    let policy = RolledChordPlaybackPolicy {
        mark_kind: ArpeggioMarkKind::StraightArrowAscending,
        span_mode: CrossStaffSpanMode::GrandStaffSplitPerStaff,
        split_staff_sync: SplitStaffPlaybackSync::SimultaneousPerStaff,
        tempo_bpm: 60.0,
        ppq: 960,
        beat_unit_ticks: 960,
        chord_start_tick: 960,
        timing_mode: ArpeggioRollTimingMode::TempoAdaptive {
            base_step_ms: 40.0,
            min_total_ms: 50.0,
            max_beat_fraction: 0.25,
        },
        spread_curve: RollSpreadCurve::Ritardando,
        start_anchor: RollStartAnchor::CenteredOnBeat,
        tail_alignment: RollTailAlignmentPolicy::SustainToCeilingTick { ceiling_tick: 1920 },
        min_sounding_duration_ticks: 40,
    };

    let plan = compute_rolled_chord_playback(&policy, &notes).map_err(|e| e.to_string())?;
    assert_eq!(plan.notes.len(), 4);
    assert!(plan.all_tails_aligned);
    assert_eq!(plan.max_end_tick, 1920);
    let zero_order_count = plan
        .notes
        .iter()
        .filter(|entry| entry.roll_order_index == 0)
        .count();
    assert_eq!(zero_order_count, 2);
    Ok(())
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let empty_req = ArpeggioLayoutRequest {
        mark_kind: ArpeggioMarkKind::WavyAscending,
        show_direction_arrow: false,
        span_mode: CrossStaffSpanMode::SingleStaff,
        staff_middle_line_y_sp: grand_staff_map(),
        notes: Vec::new(),
        accidental_obstacles: Vec::new(),
        previous_column_right_x_sp: None,
        metrics: ArpeggioEngravingMetrics::default(),
    };
    let err = compute_arpeggio_layout(&empty_req);
    assert_eq!(err, Err(ArpeggioSpecError::EmptyChordNotes));
    if let Err(e) = err {
        assert!(e.to_string().contains("和弦音符列表为空"));
    }

    let bad_policy =
        RolledChordPlaybackPolicy::default_for_mark(ArpeggioMarkKind::WavyAscending, 10.0, 0);
    let notes = vec![make_note(1, 0, 60, -6, 10.0, None, 480)];
    let bad_tempo = compute_rolled_chord_playback(&bad_policy, &notes);
    assert!(matches!(
        bad_tempo,
        Err(ArpeggioSpecError::InvalidTempoBpm { .. })
    ));
    if let Err(e) = bad_tempo {
        assert!(e.to_string().contains("拍速"));
    }

    let multi_staff_notes = vec![
        make_note(1, 0, 64, -4, 10.0, None, 480),
        make_note(2, 1, 48, -2, 10.0, None, 480),
    ];
    let bad_single_req = ArpeggioLayoutRequest {
        mark_kind: ArpeggioMarkKind::WavyAscending,
        show_direction_arrow: false,
        span_mode: CrossStaffSpanMode::SingleStaff,
        staff_middle_line_y_sp: grand_staff_map(),
        notes: multi_staff_notes,
        accidental_obstacles: Vec::new(),
        previous_column_right_x_sp: None,
        metrics: ArpeggioEngravingMetrics::default(),
    };
    let bad_single = compute_arpeggio_layout(&bad_single_req);
    assert!(matches!(
        bad_single,
        Err(ArpeggioSpecError::SingleStaffModeMultipleStaves { staff_count: 2 })
    ));
}
