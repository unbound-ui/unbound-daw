use super::*;

fn mk_note(
    id: u64,
    staff: u16,
    pitch: u8,
    y: f64,
    x: f64,
    start: u64,
    dur: u64,
) -> Result<ChordNoteEntry, ArpeggioSpecError> {
    let bbox = BoundingBoxSp::new(x, y - 0.5, x + 1.18, y + 0.5, "测试符头")?;
    Ok(ChordNoteEntry {
        note_id: id,
        staff_id: staff,
        voice_id: 1,
        midi_pitch: pitch,
        staff_position_half_spaces: 0,
        notehead_bbox_sp: bbox,
        has_ledger_line: false,
        ledger_min_x_sp: None,
        stem_up: true,
        velocity: 90,
        written_start_tick: start,
        written_duration_ticks: dur,
    })
}

fn mk_acc(
    id: u64,
    staff: u16,
    kind: AccidentalGlyphKind,
    col: u8,
    x: f64,
    y: f64,
) -> Result<AccidentalColumnEntry, ArpeggioSpecError> {
    let bbox = BoundingBoxSp::new(x, y - 1.1, x + 0.90, y + 1.1, "测试变音")?;
    Ok(AccidentalColumnEntry {
        note_id: id,
        staff_id: staff,
        kind,
        column_index: col,
        bbox_sp: bbox,
    })
}

fn mk_in(
    id: u64,
    m: u32,
    beat: u64,
    kind: ArpeggioSignKind,
    mode: CrossStaffLinkMode,
    notes: Vec<ChordNoteEntry>,
) -> ArpeggioSpecInput {
    ArpeggioSpecInput {
        arpeggio_id: id,
        measure_index: m,
        beat_tick: beat,
        barline_right_x_sp: Some(4.0),
        sign_kind: kind,
        cross_staff_mode: mode,
        notes,
        accidentals: Vec::new(),
        playback_config: ArpeggioPlaybackConfig::default(),
    }
}

fn mk_engine() -> Result<ArpeggioEngraveEngine, ArpeggioSpecError> {
    ArpeggioEngraveEngine::new(
        ArpeggioVisualMetrics::default(),
        GrandStaffGeometry::standard_piano_grand_staff(0, 10.0, 6.0)?,
    )
}

#[test]
fn test_four_arpeggio_sign_kinds_geometry_and_metadata() -> Result<(), ArpeggioSpecError> {
    let engine = mk_engine()?;
    assert!(engine.metrics().wave_period_sp > 0.0 && engine.grand_staff().staves.len() == 2);

    let cases = [
        (
            ArpeggioSignKind::StandardWavy,
            ArpeggioDirection::BottomToTop,
            ArpeggioArrowAnchor::None,
            true,
            "标准琶音波浪线",
        ),
        (
            ArpeggioSignKind::UpwardArrow,
            ArpeggioDirection::BottomToTop,
            ArpeggioArrowAnchor::TopTip,
            true,
            "上行箭头琶音波浪线",
        ),
        (
            ArpeggioSignKind::DownwardArrow,
            ArpeggioDirection::TopToBottom,
            ArpeggioArrowAnchor::BottomTip,
            true,
            "下行箭头琶音波浪线",
        ),
        (
            ArpeggioSignKind::NonArpeggioBracket,
            ArpeggioDirection::SimultaneousNonArpeggio,
            ArpeggioArrowAnchor::None,
            false,
            "非琶音方括号",
        ),
    ];

    for (idx, (kind, dir, anchor, wavy, label)) in cases.into_iter().enumerate() {
        assert_eq!(
            (
                kind.default_direction(),
                kind.arrow_anchor(),
                kind.uses_wavy_stroke(),
                kind.label_zh()
            ),
            (dir, anchor, wavy, label)
        );
        let notes = vec![
            mk_note(1, 0, 60, 14.0, 12.0, 960, 960)?,
            mk_note(2, 0, 64, 13.0, 12.0, 960, 960)?,
            mk_note(3, 0, 67, 12.0, 12.0, 960, 960)?,
        ];
        let input = mk_in(
            (idx as u64) + 1,
            0,
            960,
            kind,
            CrossStaffLinkMode::SingleStaffOnly,
            notes,
        );
        let sol = engine.solve_single(&input)?;
        assert!(engine.audit_solution(&input, &sol).passed);
        let g = &sol.segments[0].vector_glyph;
        if wavy {
            assert!(!g.wave_segments.is_empty() && g.bracket_segments.is_empty());
            assert_eq!(
                g.arrow_triangle.is_some(),
                anchor != ArpeggioArrowAnchor::None
            );
        } else {
            assert!(
                g.wave_segments.is_empty()
                    && g.bracket_segments.len() == 3
                    && g.arrow_triangle.is_none()
            );
            assert_eq!(sol.playback_plan.effective_total_spread_ticks, 0);
        }
    }
    Ok(())
}

#[test]
fn test_cross_staff_unified_and_split_aligned_modes() -> Result<(), ArpeggioSpecError> {
    let engine = mk_engine()?;
    let notes = vec![
        mk_note(10, 1, 48, 23.0, 15.0, 1920, 960)?,
        mk_note(11, 1, 55, 21.0, 15.0, 1920, 960)?,
        mk_note(12, 0, 64, 13.0, 15.0, 1920, 960)?,
        mk_note(13, 0, 72, 10.5, 15.0, 1920, 960)?,
    ];
    let mut unified = mk_in(
        100,
        1,
        1920,
        ArpeggioSignKind::UpwardArrow,
        CrossStaffLinkMode::UnifiedGrandStaffSpan,
        notes,
    );
    unified.accidentals = vec![mk_acc(10, 1, AccidentalGlyphKind::Flat, 0, 13.2, 23.0)?];

    let u_sol = engine.solve_single(&unified)?;
    assert!(engine.audit_solution(&unified, &u_sol).passed && u_sol.segments.len() == 1);
    assert!(u_sol.segments[0].vertical_span.is_cross_staff);
    assert!(
        (u_sol.segments[0]
            .vertical_span
            .inter_staff_bridge_heights_sp[0]
            - 6.0)
            .abs()
            < 1e-6
    );

    let split_in = ArpeggioSpecInput {
        arpeggio_id: 101,
        cross_staff_mode: CrossStaffLinkMode::SplitPerHandWithAlignedX,
        ..unified.clone()
    };
    let s_sol = engine.solve_single(&split_in)?;
    assert!(engine.audit_solution(&split_in, &s_sol).passed && s_sol.segments.len() == 2);
    assert!(
        (s_sol.segments[0].horizontal.glyph_center_x_sp
            - s_sol.segments[1].horizontal.glyph_center_x_sp)
            .abs()
            < 1e-6
    );

    let single_in = ArpeggioSpecInput {
        arpeggio_id: 102,
        cross_staff_mode: CrossStaffLinkMode::SingleStaffOnly,
        ..unified
    };
    let o_sol = engine.solve_single(&single_in)?;
    assert!(
        o_sol.segments[0].horizontal.glyph_center_x_sp
            > o_sol.segments[1].horizontal.glyph_center_x_sp
    );
    Ok(())
}

#[test]
fn test_accidental_ledger_and_barline_collision_avoidance() -> Result<(), ArpeggioSpecError> {
    let engine = mk_engine()?;
    let mut n1 = mk_note(1, 0, 60, 14.0, 14.0, 0, 960)?;
    n1.has_ledger_line = true;
    n1.ledger_min_x_sp = Some(13.5);
    let ledger_in = mk_in(
        200,
        0,
        0,
        ArpeggioSignKind::StandardWavy,
        CrossStaffLinkMode::SingleStaffOnly,
        vec![
            n1,
            mk_note(2, 0, 63, 13.0, 14.0, 0, 960)?,
            mk_note(3, 0, 66, 12.0, 14.0, 0, 960)?,
        ],
    );
    let ledger_sol = engine.solve_single(&ledger_in)?;
    assert_eq!(
        ledger_sol.segments[0].horizontal.controlling_obstacle,
        HorizontalObstacleKind::LedgerLine
    );

    let mut acc_in = ArpeggioSpecInput {
        arpeggio_id: 201,
        ..ledger_in
    };
    acc_in.accidentals = vec![
        mk_acc(2, 0, AccidentalGlyphKind::DoubleFlat, 1, 11.4, 13.0)?,
        mk_acc(
            3,
            0,
            AccidentalGlyphKind::CautionaryParenthesized,
            2,
            10.1,
            12.0,
        )?,
        mk_acc(1, 0, AccidentalGlyphKind::Sharp, 0, 12.4, 14.0)?,
    ];
    let acc_sol = engine.solve_single(&acc_in)?;
    let audit = engine.audit_solution(&acc_in, &acc_sol);
    assert!(
        audit.passed
            && audit.zero_accidental_overlap
            && audit.zero_notehead_overlap
            && audit.max_overlap_area_sp2 == 0.0
    );
    let h = &acc_sol.segments[0].horizontal;
    assert!(h.accidental_avoidance_triggered && h.avoided_accidental_count == 3);
    assert_eq!(
        h.controlling_obstacle,
        HorizontalObstacleKind::AccidentalColumn
    );
    assert!(h.glyph_right_x_sp <= 10.1 - 0.35 - 0.15 + 1e-6);

    let mut tight_bar = acc_in;
    tight_bar.arpeggio_id = 202;
    tight_bar.barline_right_x_sp = Some(9.2);
    let bar_sol = engine.solve_single(&tight_bar)?;
    assert!(
        !bar_sol.segments[0].horizontal.barline_clearance_ok
            && bar_sol.segments[0].horizontal.barline_push_needed_sp > 0.0
    );
    assert!(!engine.audit_solution(&tight_bar, &bar_sol).passed);
    assert_ne!(
        HorizontalObstacleKind::BarlineLeftLimit,
        HorizontalObstacleKind::Notehead
    );
    Ok(())
}

#[test]
fn test_playback_on_beat_pre_beat_centered_and_curves() -> Result<(), ArpeggioSpecError> {
    let engine = mk_engine()?;
    let notes = vec![
        mk_note(1, 0, 60, 14.0, 15.0, 960, 480)?,
        mk_note(2, 0, 64, 13.0, 15.0, 960, 480)?,
        mk_note(3, 0, 67, 12.0, 15.0, 960, 480)?,
        mk_note(4, 0, 72, 10.5, 15.0, 960, 480)?,
    ];
    let mut on_in = mk_in(
        300,
        1,
        960,
        ArpeggioSignKind::UpwardArrow,
        CrossStaffLinkMode::SingleStaffOnly,
        notes,
    );
    on_in.barline_right_x_sp = None;
    on_in.playback_config.step_delay_ticks = 40;
    on_in.playback_config.velocity_tilt_per_step = 4;

    let on_sol = engine.solve_single(&on_in)?;
    let ev = &on_sol.playback_plan.events;
    assert_eq!(
        (
            ev[0].expanded_start_tick,
            ev[3].expanded_start_tick,
            ev[3].expanded_duration_ticks,
            ev[3].effective_velocity
        ),
        (960, 1080, 360, 102)
    );

    let mut pre_in = ArpeggioSpecInput {
        arpeggio_id: 301,
        ..on_in.clone()
    };
    pre_in.playback_config.anchor_mode = ArpeggioTimingAnchorMode::PreBeat;
    pre_in.playback_config.duration_policy = ArpeggioDurationPolicy::PreserveWrittenDuration;
    let pre_sol = engine.solve_single(&pre_in)?;
    assert_eq!(
        (
            pre_sol.playback_plan.events[0].expanded_start_tick,
            pre_sol.playback_plan.events[3].expanded_start_tick,
            pre_sol.playback_plan.events[0].expanded_duration_ticks
        ),
        (840, 960, 480)
    );

    let mut cen_in = ArpeggioSpecInput {
        arpeggio_id: 302,
        sign_kind: ArpeggioSignKind::DownwardArrow,
        ..on_in
    };
    cen_in.playback_config.anchor_mode = ArpeggioTimingAnchorMode::CenteredAcrossBeat;
    cen_in.playback_config.spread_curve = ArpeggioSpreadCurve::Accelerando;
    cen_in.playback_config.duration_policy = ArpeggioDurationPolicy::SustainToLongestChordRelease;
    cen_in.playback_config.curve_exponent = 2.0;
    let cen_sol = engine.solve_single(&cen_in)?;
    assert_eq!(
        cen_sol.playback_plan.direction,
        ArpeggioDirection::TopToBottom
    );
    assert_eq!(
        (
            cen_sol.playback_plan.events[0].midi_pitch,
            cen_sol.playback_plan.events[0].expanded_start_tick,
            cen_sol.playback_plan.events[3].expanded_start_tick
        ),
        (72, 900, 1020)
    );
    Ok(())
}

#[test]
fn test_pre_beat_zero_clamp_duration_cap_and_order_policies() -> Result<(), ArpeggioSpecError> {
    let engine = mk_engine()?;
    let notes = vec![
        mk_note(1, 1, 52, 22.0, 14.0, 20, 120)?,
        mk_note(2, 0, 60, 14.0, 14.0, 20, 120)?,
        mk_note(3, 0, 67, 12.0, 14.0, 20, 120)?,
    ];
    let mut input = mk_in(
        400,
        0,
        20,
        ArpeggioSignKind::StandardWavy,
        CrossStaffLinkMode::UnifiedGrandStaffSpan,
        notes,
    );
    input.barline_right_x_sp = None;
    input.playback_config.anchor_mode = ArpeggioTimingAnchorMode::PreBeat;
    input.playback_config.spread_curve = ArpeggioSpreadCurve::Ritardando;
    input.playback_config.order_policy = ArpeggioNoteOrderPolicy::GrandStaffLowerThenUpper;
    input.playback_config.curve_exponent = 1.5;
    input.playback_config.step_delay_ticks = 80;

    let sol = engine.solve_single(&input)?;
    assert!(
        sol.playback_plan.was_capped_by_chord_duration
            && sol.playback_plan.pre_beat_clamped_to_zero
    );
    assert_eq!(
        (
            sol.playback_plan.events[0].staff_id,
            sol.playback_plan.events[0].expanded_start_tick
        ),
        (1, 0)
    );

    let mut down = ArpeggioSpecInput {
        arpeggio_id: 401,
        ..input.clone()
    };
    down.playback_config = ArpeggioPlaybackConfig {
        order_policy: ArpeggioNoteOrderPolicy::ExplicitTopToBottom,
        ..ArpeggioPlaybackConfig::default()
    };
    assert_eq!(
        engine.solve_single(&down)?.playback_plan.events[0].midi_pitch,
        67
    );

    let mut up = ArpeggioSpecInput {
        arpeggio_id: 402,
        sign_kind: ArpeggioSignKind::DownwardArrow,
        ..input
    };
    up.playback_config = ArpeggioPlaybackConfig {
        order_policy: ArpeggioNoteOrderPolicy::ExplicitBottomToTop,
        ..ArpeggioPlaybackConfig::default()
    };
    assert_eq!(
        engine.solve_single(&up)?.playback_plan.events[0].midi_pitch,
        52
    );
    Ok(())
}

#[test]
fn test_batch_sorting_clearance_aggregation_and_fingerprint() -> Result<(), ArpeggioSpecError> {
    let engine = mk_engine()?;
    let a = mk_in(
        20,
        3,
        1920,
        ArpeggioSignKind::UpwardArrow,
        CrossStaffLinkMode::SingleStaffOnly,
        vec![
            mk_note(1, 0, 60, 14.0, 14.0, 1920, 960)?,
            mk_note(2, 0, 64, 13.0, 14.0, 1920, 960)?,
        ],
    );
    let mut b = mk_in(
        10,
        1,
        960,
        ArpeggioSignKind::DownwardArrow,
        CrossStaffLinkMode::UnifiedGrandStaffSpan,
        vec![
            mk_note(3, 1, 48, 23.0, 16.0, 960, 960)?,
            mk_note(4, 0, 67, 12.0, 16.0, 960, 960)?,
        ],
    );
    b.accidentals = vec![mk_acc(4, 0, AccidentalGlyphKind::Natural, 0, 14.2, 12.0)?];

    let b1 = engine.solve_batch(&[a.clone(), b.clone()])?;
    let b2 = engine.solve_batch(&[b, a])?;
    assert!(b1.all_audits_passed && b1.batch_fingerprint == b2.batch_fingerprint);
    assert_eq!(
        (b1.solutions[0].arpeggio_id, b1.solutions[1].arpeggio_id),
        (10, 20)
    );
    assert!(
        b1.measure_max_left_clearance_sp.contains_key(&1)
            && b1.measure_max_left_clearance_sp.contains_key(&3)
    );
    Ok(())
}

#[test]
fn test_validation_errors_and_chinese_messages() -> Result<(), ArpeggioSpecError> {
    if let Err(err) = Point2Sp::new(f64::NAN, 1.0) {
        assert!(err.to_string().contains("无效的制谱度量参数"));
    }
    assert!(matches!(
        BoundingBoxSp::new(5.0, 1.0, 2.0, 3.0, "越界"),
        Err(ArpeggioSpecError::InvalidGeometry(_))
    ));
    assert!(matches!(
        GrandStaffGeometry::new(Vec::new()),
        Err(ArpeggioSpecError::InvalidGeometry(_))
    ));
    let b0 = StaffVerticalBand::new(0, 0, 10.0, 14.0)?;
    assert!((b0.staff_height_sp() - 4.0).abs() < 1e-6);
    assert!(matches!(
        GrandStaffGeometry::new(vec![b0, StaffVerticalBand::new(1, 0, 13.0, 17.0)?]),
        Err(ArpeggioSpecError::OverlappingGrandStaffBands(0, 1))
    ));
    assert!(matches!(
        GrandStaffGeometry::new(vec![b0, b0]),
        Err(ArpeggioSpecError::DuplicateIdentifier(_, 0))
    ));

    let gs = GrandStaffGeometry::new(vec![b0, StaffVerticalBand::new(1, 1, 20.0, 24.0)?])?;
    let engine = ArpeggioEngraveEngine::new(ArpeggioVisualMetrics::default(), gs)?;
    let n_ok = mk_note(1, 0, 60, 12.0, 10.0, 0, 480)?;
    let n2 = mk_note(2, 0, 64, 11.0, 10.0, 0, 480)?;
    let solve_with = |notes: Vec<ChordNoteEntry>| {
        engine.solve_single(&mk_in(
            500,
            0,
            0,
            ArpeggioSignKind::StandardWavy,
            CrossStaffLinkMode::UnifiedGrandStaffSpan,
            notes,
        ))
    };

    assert!(matches!(
        solve_with(Vec::new()),
        Err(ArpeggioSpecError::InvalidChordNoteCount(500, 0))
    ));
    assert!(matches!(
        solve_with(vec![n_ok.clone()]),
        Err(ArpeggioSpecError::InvalidChordNoteCount(500, 1))
    ));
    assert!(matches!(
        solve_with(vec![n_ok.clone(), mk_note(2, 1, 48, 22.0, 10.0, 0, 480)?]),
        Err(ArpeggioSpecError::CrossSystemSpanUnsupported(500, 0, 1))
    ));
    assert!(matches!(
        solve_with(vec![n_ok.clone(), n_ok.clone()]),
        Err(ArpeggioSpecError::DuplicateIdentifier(_, 1))
    ));
    assert!(matches!(
        solve_with(vec![n_ok.clone(), mk_note(2, 9, 64, 11.0, 10.0, 0, 480)?]),
        Err(ArpeggioSpecError::UnknownStaffId(500, 9))
    ));
    assert!(matches!(
        solve_with(vec![mk_note(1, 0, 60, 12.0, 10.0, 0, 0)?, n2.clone()]),
        Err(ArpeggioSpecError::InvalidNoteParameter(1, _))
    ));

    let mut bad_acc = mk_in(
        500,
        0,
        0,
        ArpeggioSignKind::StandardWavy,
        CrossStaffLinkMode::UnifiedGrandStaffSpan,
        vec![n_ok, n2],
    );
    bad_acc.accidentals = vec![mk_acc(99, 0, AccidentalGlyphKind::Sharp, 0, 8.5, 12.0)?];
    assert!(matches!(
        engine.solve_single(&bad_acc),
        Err(ArpeggioSpecError::AccidentalReferencesUnknownNote(500, 99))
    ));
    assert!(matches!(
        engine.solve_batch(&[bad_acc.clone(), bad_acc]),
        Err(ArpeggioSpecError::DuplicateIdentifier(_, 500))
    ));
    assert!(matches!(
        ArpeggioPlaybackConfig {
            ppq: 0,
            ..ArpeggioPlaybackConfig::default()
        }
        .validate(),
        Err(ArpeggioSpecError::InvalidPlaybackConfig(_))
    ));
    Ok(())
}
