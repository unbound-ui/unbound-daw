use super::*;

fn sample_stack(id: &str, tick: u64, x_sp: f64, rows: Vec<FigureRow>) -> FiguredBassStack {
    FiguredBassStack {
        stack_id: id.to_string(),
        staff_id: "bass_1".to_string(),
        tick,
        end_tick: None,
        x_sp,
        end_x_sp: None,
        bass_midi_pitch: 48,
        bass_diatonic_step: 21,
        rows,
        is_tasto_solo: false,
        is_cautionary: false,
        extender_style: ExtenderLineStyle::Solid,
        placement: PlacementSide::BelowStaff,
    }
}

#[test]
fn normalize_rows_sorts_descending_and_formats_tokens() {
    let rows = vec![
        FigureRow::interval_only(2),
        FigureRow::interval_only(6),
        FigureRow::interval_only(4).with_slash(SlashDirection::ForwardSlash),
        FigureRow::standalone_accidental(FigureAccidental::Sharp),
    ];
    let normalized = normalize_rows(&rows, StackOrderPolicy::DescendingInterval);
    assert!(normalized.is_ok());
    let list = match normalized {
        Ok(v) => v,
        Err(_) => return,
    };
    let tokens: Vec<String> = list.iter().map(FigureRow::formatted_token).collect();
    assert_eq!(tokens, vec!["6", "4/", "♯", "2"]);
}

#[test]
fn classify_standard_baroque_patterns() {
    assert_eq!(
        classify_stack(
            &[FigureRow::interval_only(6), FigureRow::interval_only(5)],
            false
        ),
        CanonicalChordPattern::FirstInversion65
    );
    assert_eq!(
        classify_stack(
            &[FigureRow::interval_only(6), FigureRow::interval_only(4)],
            false
        ),
        CanonicalChordPattern::SecondInversion64
    );
    assert_eq!(
        classify_stack(
            &[FigureRow::interval_only(4), FigureRow::interval_only(2)],
            false
        ),
        CanonicalChordPattern::ThirdInversion42
    );
    assert_eq!(classify_stack(&[], true), CanonicalChordPattern::TastoSolo);
    assert_eq!(
        CanonicalChordPattern::FirstInversion65.display_name_zh(),
        "第一转位五六和弦（6/5）"
    );
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let metrics = FiguredBassMetrics::baroque_standard();

    let bad_interval = FigureRow::interval_only(16).validate();
    assert!(matches!(
        bad_interval,
        Err(FiguredBassError::InvalidInterval { value: 16 })
    ));
    if let Err(err) = bad_interval {
        assert!(err.to_string().contains("超出有效范围"));
    }

    let conflict = FigureRow::interval_only(6)
        .with_accidental(FigureAccidental::Sharp)
        .with_slash(SlashDirection::ForwardSlash)
        .validate();
    assert!(matches!(
        conflict,
        Err(FiguredBassError::IncompatibleSlashAndAlteration { interval: 6 })
    ));

    let too_deep = sample_stack(
        "s_deep",
        0,
        10.0,
        (1..=7).map(FigureRow::interval_only).collect(),
    );
    assert!(matches!(
        too_deep.validate(&metrics),
        Err(FiguredBassError::InvalidStackDepth { count: 7, max: 6 })
    ));

    let empty = sample_stack("s_empty", 0, 10.0, Vec::new());
    assert!(matches!(
        empty.validate(&metrics),
        Err(FiguredBassError::EmptyStack { .. })
    ));
}

#[test]
fn layout_stack_avoids_obstacle_and_records_extender() {
    let metrics = FiguredBassMetrics::baroque_standard();
    let mut stack = sample_stack(
        "fb_01",
        0,
        12.0,
        vec![
            FigureRow::interval_only(6).with_extender(),
            FigureRow::interval_only(3),
        ],
    );
    stack.end_tick = Some(480);
    stack.end_x_sp = Some(22.0);

    let obstacles = vec![StaffObstacle {
        obstacle_id: "ledger_c2".to_string(),
        kind: ObstacleKind::LedgerLine,
        x_start_sp: 10.0,
        x_end_sp: 14.0,
        y_min_sp: -2.2,
        y_max_sp: -1.0,
    }];

    let res = layout_stack(&stack, &metrics, &obstacles);
    assert!(res.is_ok());
    let positioned = match res {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(positioned.bbox_y_max_sp <= -2.2 - metrics.obstacle_clearance_sp + 1e-6);
    assert!(positioned.avoided_obstacles.contains("ledger_c2"));
    assert_eq!(positioned.extenders.len(), 1);
    assert_eq!(positioned.extenders[0].style, ExtenderLineStyle::Solid);
    assert!(positioned.extenders[0].x_end_sp > positioned.extenders[0].x_start_sp);
}

#[test]
fn layout_stack_errors_when_shift_exceeds_budget() {
    let mut metrics = FiguredBassMetrics::baroque_standard();
    metrics.max_shift_budget_sp = 2.0;

    let stack = sample_stack("fb_budget", 0, 5.0, vec![FigureRow::interval_only(6)]);
    let obstacles = vec![StaffObstacle {
        obstacle_id: "deep_slur".to_string(),
        kind: ObstacleKind::Slur,
        x_start_sp: 3.0,
        x_end_sp: 7.0,
        y_min_sp: -5.5,
        y_max_sp: -1.0,
    }];

    let res = layout_stack(&stack, &metrics, &obstacles);
    assert!(matches!(
        res,
        Err(FiguredBassError::UnresolvedObstacleCollision { .. })
    ));
}

#[test]
fn layout_system_aligns_baselines_separates_columns_and_hashes_deterministically() {
    let metrics = FiguredBassMetrics::baroque_standard();
    let s1 = sample_stack("fb_a", 0, 10.0, vec![FigureRow::interval_only(7)]);
    let s2 = sample_stack(
        "fb_b",
        240,
        10.5,
        vec![FigureRow::interval_only(6), FigureRow::interval_only(4)],
    );
    let obs = vec![StaffObstacle {
        obstacle_id: "dyn_p".to_string(),
        kind: ObstacleKind::Dynamic,
        x_start_sp: 9.0,
        x_end_sp: 11.5,
        y_min_sp: -2.5,
        y_max_sp: -1.2,
    }];

    let plan_a = layout_system("bass_1", 0, &[s1.clone(), s2.clone()], &metrics, &obs, true);
    let plan_b = layout_system("bass_1", 0, &[s1, s2], &metrics, &obs, true);
    assert!(plan_a.is_ok());
    assert!(plan_b.is_ok());

    let (a, b) = match (plan_a, plan_b) {
        (Ok(x), Ok(y)) => (x, y),
        _ => return,
    };

    assert_eq!(a.fingerprint, b.fingerprint);
    assert!(a.fingerprint.starts_with("fbstack-v1:"));
    assert_eq!(a.max_stack_depth, 2);
    assert_eq!(a.horizontal_adjustments, 1);
    assert!((a.stacks[0].bbox_y_max_sp - a.stacks[1].bbox_y_max_sp).abs() < 1e-6);
    assert!(
        a.stacks[1].bbox_x_min_sp
            >= a.stacks[0].bbox_x_max_sp + metrics.horizontal_column_gap_sp - 1e-6
    );
}

#[test]
fn layout_system_detects_overlapping_extender_and_duplicate_id() {
    let metrics = FiguredBassMetrics::baroque_standard();
    let mut s1 = sample_stack("dup_1", 0, 5.0, vec![FigureRow::interval_only(6)]);
    s1.end_tick = Some(480);
    s1.end_x_sp = Some(15.0);
    let s2 = sample_stack("dup_2", 240, 10.0, vec![FigureRow::interval_only(5)]);

    let overlap = layout_system("bass_1", 0, &[s1, s2], &metrics, &[], true);
    assert!(matches!(
        overlap,
        Err(FiguredBassError::OverlappingExtender { .. })
    ));

    let d1 = sample_stack("same", 0, 5.0, vec![FigureRow::interval_only(6)]);
    let d2 = sample_stack("same", 120, 12.0, vec![FigureRow::interval_only(5)]);
    let dup = layout_system("bass_1", 0, &[d1, d2], &metrics, &[], true);
    assert!(matches!(
        dup,
        Err(FiguredBassError::DuplicateStackId { .. })
    ));
}

#[test]
fn realize_stack_computes_diatonic_and_altered_pitches() {
    let key = KeySignature::c_major();
    let stack = sample_stack(
        "fb_real",
        0,
        5.0,
        vec![
            FigureRow::interval_only(5),
            FigureRow::standalone_accidental(FigureAccidental::Sharp),
        ],
    );
    let realized = realize_stack(&stack, &key);
    assert!(realized.is_ok());
    let chord = match realized {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(chord.bass_midi, 48);
    assert_eq!(chord.upper_pitches, vec![53, 55]);

    let major_third_stack = sample_stack(
        "fb_real_maj",
        0,
        5.0,
        vec![
            FigureRow::interval_only(5),
            FigureRow::interval_only(3).with_accidental(FigureAccidental::Flat),
        ],
    );
    let realized_flat = realize_stack(&major_third_stack, &key);
    assert!(realized_flat.is_ok());
    if let Ok(chord_flat) = realized_flat {
        assert_eq!(chord_flat.upper_pitches, vec![51, 55]);
    }
}
