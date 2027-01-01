use super::{
    BeamLayoutConfig, BeamLayoutError, BeamletDirection, BeatGroupingPolicy, MeterClassification,
    NoteDurationKind, ScoreEvent, StemDirection, TimeSignature, VoiceRole, decide_stem_direction,
    layout_score_beams,
};
use std::collections::BTreeMap;

fn make_note(
    id: u32,
    voice_id: u8,
    staff_index: u8,
    start_tick: u32,
    duration_ticks: u32,
    duration_kind: NoteDurationKind,
    staff_positions: Vec<i32>,
    x_coord: f64,
) -> ScoreEvent {
    ScoreEvent {
        id,
        voice_id,
        staff_index,
        start_tick,
        duration_ticks,
        duration_kind,
        is_rest: false,
        staff_positions,
        x_coord,
    }
}

fn make_rest(
    id: u32,
    voice_id: u8,
    start_tick: u32,
    duration_ticks: u32,
    duration_kind: NoteDurationKind,
    x_coord: f64,
) -> ScoreEvent {
    ScoreEvent {
        id,
        voice_id,
        staff_index: 0,
        start_tick,
        duration_ticks,
        duration_kind,
        is_rest: true,
        staff_positions: Vec::new(),
        x_coord,
    }
}

#[test]
fn test_common_simple_meters_grouping() {
    let Ok(ts_4_4) = TimeSignature::new(4, 4, 480) else {
        assert!(false, "4/4 拍号构造失败");
        return;
    };
    assert_eq!(ts_4_4.classify(), MeterClassification::Simple);
    assert_eq!(ts_4_4.measure_ticks(), 1920);

    let mut events = Vec::new();
    for i in 0..8u32 {
        events.push(make_note(
            i + 1,
            0,
            0,
            i * 240,
            240,
            NoteDurationKind::Eighth,
            vec![-2],
            f64::from(i) * 3.0,
        ));
    }

    let plan = match layout_score_beams(
        &ts_4_4,
        &BeatGroupingPolicy::Standard,
        &BeamLayoutConfig::default(),
        &BTreeMap::new(),
        &events,
    ) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "4/4 排版失败：{e}");
            return;
        }
    };

    assert_eq!(plan.beam_groups.len(), 2);
    assert_eq!(plan.beam_groups[0].event_ids, vec![1, 2, 3, 4]);
    assert_eq!(plan.beam_groups[1].event_ids, vec![5, 6, 7, 8]);

    let Ok(ts_3_4) = TimeSignature::new(3, 4, 480) else {
        assert!(false, "3/4 拍号构造失败");
        return;
    };
    let events_3_4: Vec<ScoreEvent> = (0..6u32)
        .map(|i| {
            make_note(
                i + 1,
                0,
                0,
                i * 240,
                240,
                NoteDurationKind::Eighth,
                vec![-1],
                f64::from(i) * 3.0,
            )
        })
        .collect();
    let Ok(plan_3_4) = layout_score_beams(
        &ts_3_4,
        &BeatGroupingPolicy::Standard,
        &BeamLayoutConfig::default(),
        &BTreeMap::new(),
        &events_3_4,
    ) else {
        assert!(false, "3/4 排版失败");
        return;
    };
    assert_eq!(plan_3_4.beam_groups.len(), 3);
    assert_eq!(plan_3_4.beam_groups[0].event_ids, vec![1, 2]);
    assert_eq!(plan_3_4.beam_groups[1].event_ids, vec![3, 4]);
    assert_eq!(plan_3_4.beam_groups[2].event_ids, vec![5, 6]);

    let Ok(ts_2_4) = TimeSignature::new(2, 4, 480) else {
        assert!(false, "2/4 拍号构造失败");
        return;
    };
    let events_2_4: Vec<ScoreEvent> = (0..4u32)
        .map(|i| {
            make_note(
                i + 1,
                0,
                0,
                i * 240,
                240,
                NoteDurationKind::Eighth,
                vec![-2],
                f64::from(i) * 3.0,
            )
        })
        .collect();
    let Ok(plan_2_4) = layout_score_beams(
        &ts_2_4,
        &BeatGroupingPolicy::Standard,
        &BeamLayoutConfig::default(),
        &BTreeMap::new(),
        &events_2_4,
    ) else {
        assert!(false, "2/4 排版失败");
        return;
    };
    assert_eq!(plan_2_4.beam_groups.len(), 1);
    assert_eq!(plan_2_4.beam_groups[0].event_ids, vec![1, 2, 3, 4]);
}

#[test]
fn test_compound_meters_6_8_9_8_12_8() {
    for (num, expected_groups) in [(6u16, 2usize), (9u16, 3usize), (12u16, 4usize)] {
        let Ok(ts) = TimeSignature::new(num, 8, 480) else {
            assert!(false, "复拍子构造失败");
            return;
        };
        assert_eq!(ts.classify(), MeterClassification::Compound);
        let events: Vec<ScoreEvent> = (0..u32::from(num))
            .map(|i| {
                make_note(
                    i + 1,
                    0,
                    0,
                    i * 240,
                    240,
                    NoteDurationKind::Eighth,
                    vec![-3],
                    f64::from(i) * 2.5,
                )
            })
            .collect();
        let Ok(plan) = layout_score_beams(
            &ts,
            &BeatGroupingPolicy::Standard,
            &BeamLayoutConfig::default(),
            &BTreeMap::new(),
            &events,
        ) else {
            assert!(false, "复拍子排版失败");
            return;
        };
        assert_eq!(plan.beam_groups.len(), expected_groups);
        for g in &plan.beam_groups {
            assert_eq!(g.event_ids.len(), 3);
        }
    }
}

#[test]
fn test_irregular_meters_custom_split_5_8_and_7_8() {
    let Ok(ts_5_8) = TimeSignature::new(5, 8, 480) else {
        assert!(false, "5/8 拍号构造失败");
        return;
    };
    assert_eq!(ts_5_8.classify(), MeterClassification::Irregular);
    let events_5: Vec<ScoreEvent> = (0..5u32)
        .map(|i| {
            make_note(
                i + 1,
                0,
                0,
                i * 240,
                240,
                NoteDurationKind::Eighth,
                vec![-1],
                f64::from(i) * 3.0,
            )
        })
        .collect();
    let Ok(plan_2_3) = layout_score_beams(
        &ts_5_8,
        &BeatGroupingPolicy::Custom(vec![2, 3]),
        &BeamLayoutConfig::default(),
        &BTreeMap::new(),
        &events_5,
    ) else {
        assert!(false, "5/8 自定义 2+3 排版失败");
        return;
    };
    assert_eq!(plan_2_3.beam_groups.len(), 2);
    assert_eq!(plan_2_3.beam_groups[0].event_ids, vec![1, 2]);
    assert_eq!(plan_2_3.beam_groups[1].event_ids, vec![3, 4, 5]);

    let Ok(ts_7_8) = TimeSignature::new(7, 8, 480) else {
        assert!(false, "7/8 拍号构造失败");
        return;
    };
    let events_7: Vec<ScoreEvent> = (0..7u32)
        .map(|i| {
            make_note(
                i + 1,
                0,
                0,
                i * 240,
                240,
                NoteDurationKind::Eighth,
                vec![2],
                f64::from(i) * 3.0,
            )
        })
        .collect();
    let Ok(plan_3_2_2) = layout_score_beams(
        &ts_7_8,
        &BeatGroupingPolicy::Custom(vec![3, 2, 2]),
        &BeamLayoutConfig::default(),
        &BTreeMap::new(),
        &events_7,
    ) else {
        assert!(false, "7/8 自定义 3+2+2 排版失败");
        return;
    };
    assert_eq!(plan_3_2_2.beam_groups.len(), 3);
    assert_eq!(plan_3_2_2.beam_groups[0].event_ids, vec![1, 2, 3]);
    assert_eq!(plan_3_2_2.beam_groups[1].event_ids, vec![4, 5]);
    assert_eq!(plan_3_2_2.beam_groups[2].event_ids, vec![6, 7]);
}

#[test]
fn test_rest_and_quarter_note_break_beams() {
    let Ok(ts) = TimeSignature::new(4, 4, 480) else {
        assert!(false, "拍号构造失败");
        return;
    };
    let events = vec![
        make_note(1, 0, 0, 0, 240, NoteDurationKind::Eighth, vec![-2], 0.0),
        make_rest(2, 0, 240, 240, NoteDurationKind::Eighth, 3.0),
        make_note(3, 0, 0, 480, 240, NoteDurationKind::Eighth, vec![-1], 6.0),
        make_note(4, 0, 0, 720, 240, NoteDurationKind::Eighth, vec![0], 9.0),
        make_note(5, 0, 0, 960, 480, NoteDurationKind::Quarter, vec![1], 12.0),
        make_note(6, 0, 0, 1440, 240, NoteDurationKind::Eighth, vec![2], 15.0),
        make_note(7, 0, 0, 1680, 240, NoteDurationKind::Eighth, vec![3], 18.0),
    ];

    let Ok(plan) = layout_score_beams(
        &ts,
        &BeatGroupingPolicy::Standard,
        &BeamLayoutConfig::default(),
        &BTreeMap::new(),
        &events,
    ) else {
        assert!(false, "断杠测试排版失败");
        return;
    };

    assert_eq!(plan.flagged_notes.len(), 1);
    assert_eq!(plan.flagged_notes[0].event_id, 1);
    assert_eq!(plan.beam_groups.len(), 2);
    assert_eq!(plan.beam_groups[0].event_ids, vec![3, 4]);
    assert_eq!(plan.beam_groups[1].event_ids, vec![6, 7]);
    assert_eq!(plan.unbeamed_event_ids, vec![2, 5]);
}

#[test]
fn test_stem_direction_extremes_average_and_dual_voice() {
    let e_high = make_note(1, 0, 0, 0, 240, NoteDurationKind::Eighth, vec![4], 0.0);
    let e_low = make_note(2, 0, 0, 240, 240, NoteDurationKind::Eighth, vec![-2], 3.0);
    assert_eq!(
        decide_stem_direction(&[&e_high, &e_low], VoiceRole::SingleVoice),
        StemDirection::Down
    );

    let e_sym_hi = make_note(3, 0, 0, 0, 240, NoteDurationKind::Eighth, vec![3], 0.0);
    let e_sym_lo = make_note(4, 0, 0, 240, 240, NoteDurationKind::Eighth, vec![-3], 3.0);
    let e_mid_lo = make_note(5, 0, 0, 480, 240, NoteDurationKind::Eighth, vec![-1], 6.0);
    assert_eq!(
        decide_stem_direction(&[&e_sym_hi, &e_sym_lo, &e_mid_lo], VoiceRole::SingleVoice),
        StemDirection::Up
    );

    let e_exact_tie = make_note(6, 0, 0, 0, 240, NoteDurationKind::Eighth, vec![0], 0.0);
    assert_eq!(
        decide_stem_direction(&[&e_exact_tie], VoiceRole::SingleVoice),
        StemDirection::Down
    );

    let Ok(ts) = TimeSignature::new(2, 4, 480) else {
        assert!(false, "拍号构造失败");
        return;
    };
    let dual_events = vec![
        make_note(1, 1, 0, 0, 240, NoteDurationKind::Eighth, vec![-3], 0.0),
        make_note(2, 1, 0, 240, 240, NoteDurationKind::Eighth, vec![-2], 3.0),
        make_note(3, 2, 0, 0, 240, NoteDurationKind::Eighth, vec![3], 0.0),
        make_note(4, 2, 0, 240, 240, NoteDurationKind::Eighth, vec![2], 3.0),
    ];
    let mut roles = BTreeMap::new();
    roles.insert(1, VoiceRole::UpperVoice);
    roles.insert(2, VoiceRole::LowerVoice);

    let Ok(plan) = layout_score_beams(
        &ts,
        &BeatGroupingPolicy::Standard,
        &BeamLayoutConfig::default(),
        &roles,
        &dual_events,
    ) else {
        assert!(false, "双声部排版失败");
        return;
    };
    assert_eq!(plan.beam_groups.len(), 2);
    assert_eq!(plan.beam_groups[0].voice_id, 1);
    assert_eq!(plan.beam_groups[0].stem_direction, StemDirection::Up);
    assert_eq!(plan.beam_groups[1].voice_id, 2);
    assert_eq!(plan.beam_groups[1].stem_direction, StemDirection::Down);
}

#[test]
fn test_gould_slope_clamping_concave_flat_and_min_stem_length() {
    let Ok(ts) = TimeSignature::new(2, 4, 480) else {
        assert!(false, "拍号构造失败");
        return;
    };
    let steep_events = vec![
        make_note(1, 0, 0, 0, 240, NoteDurationKind::Eighth, vec![-6], 0.0),
        make_note(2, 0, 0, 240, 240, NoteDurationKind::Eighth, vec![6], 4.0),
    ];
    let cfg = BeamLayoutConfig::default();
    let Ok(plan) = layout_score_beams(
        &ts,
        &BeatGroupingPolicy::Standard,
        &cfg,
        &BTreeMap::new(),
        &steep_events,
    ) else {
        assert!(false, "陡峭斜率排版失败");
        return;
    };
    let g = &plan.beam_groups[0];
    assert!(g.slope_clamped);
    assert!(g.slope.abs() <= cfg.max_slope + 1e-9);
    let rise = (g.primary_beam.y_end - g.primary_beam.y_start).abs();
    assert!(rise <= cfg.max_beam_rise + 1e-9);
    for stem in &g.stems {
        assert!(stem.length >= cfg.min_stem_length - 1e-9);
    }

    let concave_events = vec![
        make_note(1, 0, 0, 0, 240, NoteDurationKind::Eighth, vec![-4], 0.0),
        make_note(2, 0, 0, 240, 240, NoteDurationKind::Eighth, vec![1], 3.0),
        make_note(3, 0, 0, 480, 240, NoteDurationKind::Eighth, vec![-2], 6.0),
    ];
    let Ok(plan_concave) = layout_score_beams(
        &ts,
        &BeatGroupingPolicy::Standard,
        &cfg,
        &BTreeMap::new(),
        &concave_events,
    ) else {
        assert!(false, "凹形轮廓排版失败");
        return;
    };
    assert!((plan_concave.beam_groups[0].slope).abs() <= 1e-9);
}

#[test]
fn test_secondary_beams_and_beamlet_left_right_orientation() {
    let Ok(ts) = TimeSignature::new(2, 4, 480) else {
        assert!(false, "拍号构造失败");
        return;
    };
    let events = vec![
        make_note(1, 0, 0, 0, 360, NoteDurationKind::Eighth, vec![-2], 0.0),
        make_note(
            2,
            0,
            0,
            360,
            120,
            NoteDurationKind::Sixteenth,
            vec![-1],
            3.0,
        ),
        make_note(3, 0, 0, 480, 120, NoteDurationKind::Sixteenth, vec![0], 6.0),
        make_note(4, 0, 0, 600, 360, NoteDurationKind::Eighth, vec![-1], 9.0),
    ];

    let Ok(plan) = layout_score_beams(
        &ts,
        &BeatGroupingPolicy::Standard,
        &BeamLayoutConfig::default(),
        &BTreeMap::new(),
        &events,
    ) else {
        assert!(false, "次级符杠与短杠测试失败");
        return;
    };

    let g = &plan.beam_groups[0];
    assert!(g.secondary_beams.is_empty());
    assert_eq!(g.beamlets.len(), 2);
    assert_eq!(g.beamlets[0].event_id, 2);
    assert_eq!(g.beamlets[0].direction, BeamletDirection::Left);
    assert_eq!(g.beamlets[1].event_id, 3);
    assert_eq!(g.beamlets[1].direction, BeamletDirection::Right);

    let thirty_second_and_sixty_fourth = vec![
        make_note(
            10,
            0,
            0,
            0,
            60,
            NoteDurationKind::ThirtySecond,
            vec![-3],
            0.0,
        ),
        make_note(
            11,
            0,
            0,
            60,
            60,
            NoteDurationKind::ThirtySecond,
            vec![-2],
            2.0,
        ),
        make_note(
            12,
            0,
            0,
            120,
            30,
            NoteDurationKind::SixtyFourth,
            vec![-1],
            4.0,
        ),
    ];
    let Ok(plan_fast) = layout_score_beams(
        &ts,
        &BeatGroupingPolicy::Standard,
        &BeamLayoutConfig::default(),
        &BTreeMap::new(),
        &thirty_second_and_sixty_fourth,
    ) else {
        assert!(false, "32/64 分音符排版失败");
        return;
    };
    let g_fast = &plan_fast.beam_groups[0];
    assert!(g_fast.secondary_beams.iter().any(|b| b.level == 2));
    assert!(g_fast.secondary_beams.iter().any(|b| b.level == 3));
    assert!(
        g_fast
            .beamlets
            .iter()
            .any(|b| b.level == 4 && b.event_id == 12 && b.direction == BeamletDirection::Left)
    );
}

#[test]
fn test_cross_staff_kneed_beam_detection() {
    let Ok(ts) = TimeSignature::new(2, 4, 480) else {
        assert!(false, "拍号构造失败");
        return;
    };
    let events = vec![
        make_note(1, 0, 0, 0, 240, NoteDurationKind::Eighth, vec![-2], 0.0),
        make_note(2, 0, 1, 240, 240, NoteDurationKind::Eighth, vec![2], 3.0),
        make_note(3, 0, 0, 480, 240, NoteDurationKind::Eighth, vec![-1], 6.0),
        make_note(4, 0, 1, 720, 240, NoteDurationKind::Eighth, vec![1], 9.0),
    ];
    let Ok(plan) = layout_score_beams(
        &ts,
        &BeatGroupingPolicy::Standard,
        &BeamLayoutConfig::default(),
        &BTreeMap::new(),
        &events,
    ) else {
        assert!(false, "跨谱表折膝符杠排版失败");
        return;
    };

    assert_eq!(plan.beam_groups.len(), 1);
    let g = &plan.beam_groups[0];
    assert!(g.is_cross_staff);
    assert!(g.is_kneed);
    assert_eq!(g.stems[0].direction, StemDirection::Down);
    assert_eq!(g.stems[1].direction, StemDirection::Up);
    assert_eq!(g.stems[2].direction, StemDirection::Down);
    assert_eq!(g.stems[3].direction, StemDirection::Up);
    assert_eq!(plan.diagnostics.get("kneed_group_count"), Some(&1));
}

#[test]
fn test_error_handling_and_chinese_messages() {
    let err_ts = TimeSignature::new(4, 3, 480);
    assert!(matches!(
        err_ts,
        Err(BeamLayoutError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3
        })
    ));
    if let Err(e) = err_ts {
        assert!(e.to_string().contains("无效拍号"));
    }

    let Ok(ts) = TimeSignature::new(5, 8, 480) else {
        assert!(false, "拍号构造失败");
        return;
    };
    let single = vec![make_note(
        1,
        0,
        0,
        0,
        240,
        NoteDurationKind::Eighth,
        vec![0],
        0.0,
    )];
    let err_custom = layout_score_beams(
        &ts,
        &BeatGroupingPolicy::Custom(vec![2, 2]),
        &BeamLayoutConfig::default(),
        &BTreeMap::new(),
        &single,
    );
    assert!(matches!(
        err_custom,
        Err(BeamLayoutError::InvalidCustomBeatGroup {
            expected_units: 5,
            actual_units: 4
        })
    ));
    if let Err(e) = err_custom {
        assert!(e.to_string().contains("自定义拍组总时值不匹配"));
    }

    let err_empty = layout_score_beams(
        &ts,
        &BeatGroupingPolicy::Standard,
        &BeamLayoutConfig::default(),
        &BTreeMap::new(),
        &[],
    );
    assert!(matches!(err_empty, Err(BeamLayoutError::EmptyNoteStream)));

    let mut bad_cfg = BeamLayoutConfig::default();
    bad_cfg.max_slope = -0.1;
    let err_slope = layout_score_beams(
        &ts,
        &BeatGroupingPolicy::Standard,
        &bad_cfg,
        &BTreeMap::new(),
        &single,
    );
    assert!(matches!(
        err_slope,
        Err(BeamLayoutError::InvalidSlopeLimit { .. })
    ));
    if let Err(e) = err_slope {
        assert!(e.to_string().contains("最大斜率限制"));
    }
}
