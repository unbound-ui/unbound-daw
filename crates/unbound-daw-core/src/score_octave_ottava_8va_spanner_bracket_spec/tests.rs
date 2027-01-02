use super::*;

fn two_system_layouts(staff_id: u32) -> Vec<SystemLayout> {
    let staff = StaffGeometry::standard_five_line(staff_id);
    vec![
        SystemLayout {
            system_index: 0,
            start_measure: 1,
            end_measure: 2,
            start_tick: 0,
            end_tick: 1920,
            start_x_sp: 0.0,
            end_x_sp: 20.0,
            staff: staff.clone(),
        },
        SystemLayout {
            system_index: 1,
            start_measure: 3,
            end_measure: 4,
            start_tick: 1920,
            end_tick: 3840,
            start_x_sp: 0.0,
            end_x_sp: 20.0,
            staff,
        },
    ]
}

#[test]
fn ottava_kinds_shift_midi_and_diatonic_roundtrip() {
    let cases = [
        (
            OttavaKind::OttavaAlta,
            "8va",
            "(8va)",
            12,
            7,
            1,
            PlacementSide::Above,
            HookDirection::Down,
        ),
        (
            OttavaKind::OttavaBassa,
            "8vb",
            "(8vb)",
            -12,
            -7,
            -1,
            PlacementSide::Below,
            HookDirection::Up,
        ),
        (
            OttavaKind::QuindicesimaAlta,
            "15ma",
            "(15ma)",
            24,
            14,
            2,
            PlacementSide::Above,
            HookDirection::Down,
        ),
        (
            OttavaKind::QuindicesimaBassa,
            "15mb",
            "(15mb)",
            -24,
            -14,
            -2,
            PlacementSide::Below,
            HookDirection::Up,
        ),
    ];

    for (kind, label, paren, semi, diatonic, oct, side, hook) in cases {
        assert_eq!(kind.label(), label);
        assert_eq!(kind.parenthesized_label(), paren);
        assert_eq!(kind.semitone_shift(), semi);
        assert_eq!(kind.diatonic_step_shift(), diatonic);
        assert_eq!(kind.octave_shift(), oct);
        assert_eq!(kind.default_placement(), side);
        assert_eq!(kind.hook_direction(), hook);

        let sounding = 60u8;
        let written = match kind.sounding_to_written_midi(sounding) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "意外错误: {e}");
                return;
            }
        };
        assert_eq!(i32::from(written), i32::from(sounding) - i32::from(semi));
        assert_eq!(kind.written_to_sounding_midi(written), Ok(sounding));

        let written_step = kind.sounding_to_written_diatonic(35);
        assert_eq!(written_step, 35 - diatonic);
        assert_eq!(kind.written_to_sounding_diatonic(written_step), 35);
    }
}

#[test]
fn midi_shift_out_of_range_returns_chinese_error() {
    let err_high = OttavaKind::QuindicesimaAlta.written_to_sounding_midi(120);
    assert!(matches!(
        err_high,
        Err(OttavaSpecError::MidiOutOfRange { .. })
    ));
    if let Err(e) = err_high {
        let msg = e.to_string();
        assert!(msg.contains("MIDI"));
        assert!(msg.contains("0..=127"));
    }

    let err_low = OttavaKind::OttavaBassa.written_to_sounding_midi(5);
    assert!(matches!(
        err_low,
        Err(OttavaSpecError::MidiOutOfRange { .. })
    ));

    let err_invalid_input = OttavaKind::OttavaAlta.sounding_to_written_midi(200);
    assert!(matches!(
        err_invalid_input,
        Err(OttavaSpecError::MidiOutOfRange { .. })
    ));
}

#[test]
fn cross_system_split_handles_continuation_parens_and_hook_direction() {
    let systems = two_system_layouts(1);
    let mut spanner = match OttavaSpanner::new("sp-1", 1, OttavaKind::OttavaAlta, 1, 4, 480, 3360) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "构建跨谱行记号失败: {e}");
            return;
        }
    };
    spanner.loco_policy = LocoPolicy::AlwaysAfterEnd;

    let plan = match plan_ottava_spanner(&spanner, &systems, &[]) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "规划跨谱行记号失败: {e}");
            return;
        }
    };

    assert!(plan.crosses_measure);
    assert!(plan.crosses_system);
    assert_eq!(plan.segments.len(), 2);

    let first = &plan.segments[0];
    assert_eq!(first.label_text, "8va");
    assert!(!first.is_continuation);
    assert!(first.continues_to_next_system);
    assert_eq!(first.hook_direction, HookDirection::None);
    assert_eq!(first.hook_length_sp, 0.0);
    assert_eq!(first.start_x_sp, 5.0);
    assert_eq!(first.end_x_sp, 20.0);

    let second = &plan.segments[1];
    assert_eq!(second.label_text, "(8va)");
    assert!(second.is_continuation);
    assert!(!second.continues_to_next_system);
    assert_eq!(second.hook_direction, HookDirection::Down);
    assert!(second.hook_length_sp > 0.0);
    assert_eq!(second.start_x_sp, 0.0);
    assert_eq!(second.end_x_sp, 15.0);

    assert!(plan.loco_annotation.is_some());
    if let Some(loco) = &plan.loco_annotation {
        assert_eq!(loco.text, "loco");
        assert!(loco.parenthesized);
        assert_eq!(loco.system_index, 1);
        assert_eq!(loco.tick, 3360);
    }
}

#[test]
fn ottava_bassa_hook_points_up_and_no_parens_when_disabled() {
    let systems = two_system_layouts(2);
    let mut spanner = match OttavaSpanner::new("sp-vb", 2, OttavaKind::OttavaBassa, 2, 3, 960, 2880)
    {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "构建 8vb 记号失败: {e}");
            return;
        }
    };
    spanner.allow_continuation_parens = false;
    spanner.loco_policy = LocoPolicy::OnlyWhenCrossesMeasure;

    let plan = match plan_ottava_spanner(&spanner, &systems, &[]) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "规划 8vb 记号失败: {e}");
            return;
        }
    };

    assert_eq!(plan.segments.len(), 2);
    assert_eq!(plan.segments[0].hook_direction, HookDirection::None);
    assert_eq!(plan.segments[1].label_text, "8vb");
    assert_eq!(plan.segments[1].hook_direction, HookDirection::Up);
    assert!(plan.loco_annotation.is_some());
    if let Some(loco) = &plan.loco_annotation {
        assert!(!loco.parenthesized);
    }
}

#[test]
fn collision_avoidance_clears_ledger_and_stem_above_and_below() {
    let systems = two_system_layouts(1);
    let staff = &systems[0].staff;

    let high_note =
        match NoteObstacle::from_staff_step("n-high", staff, 0, 1, 600, 6.25, -4, true, 3.0) {
            Ok(n) => n,
            Err(e) => {
                assert!(false, "创建高音碰撞体失败: {e}");
                return;
            }
        };
    assert_eq!(high_note.ledger_count_above, 2);

    let low_note =
        match NoteObstacle::from_staff_step("n-low", staff, 0, 1, 700, 7.25, 12, false, 3.5) {
            Ok(n) => n,
            Err(e) => {
                assert!(false, "创建低音碰撞体失败: {e}");
                return;
            }
        };
    assert_eq!(low_note.ledger_count_below, 2);

    let sp_above = match OttavaSpanner::new("sp-a", 1, OttavaKind::OttavaAlta, 1, 1, 0, 960) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建上方记号失败: {e}");
            return;
        }
    };
    let sp_below = match OttavaSpanner::new("sp-b", 1, OttavaKind::QuindicesimaBassa, 1, 1, 0, 960)
    {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建下方记号失败: {e}");
            return;
        }
    };

    let plan_above = match plan_ottava_spanner(&sp_above, &systems, &[high_note.clone()]) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "规划上方避让失败: {e}");
            return;
        }
    };
    let seg_above = &plan_above.segments[0];
    assert!(seg_above.collision_shift_sp > 0.0);
    assert!(seg_above.avoids_stem || seg_above.avoids_ledger);
    assert!(seg_above.colliding_note_ids.contains("n-high"));
    assert!(seg_above.baseline_y_sp < staff.default_above_y_sp);

    let plan_below = match plan_ottava_spanner(&sp_below, &systems, &[low_note]) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "规划下方避让失败: {e}");
            return;
        }
    };
    let seg_below = &plan_below.segments[0];
    assert!(seg_below.collision_shift_sp > 0.0);
    assert!(seg_below.avoids_stem || seg_below.avoids_ledger);
    assert!(seg_below.colliding_note_ids.contains("n-low"));
    assert!(seg_below.baseline_y_sp > staff.default_below_y_sp);
}

#[test]
fn collision_budget_exceeded_returns_error() {
    let mut systems = two_system_layouts(1);
    systems[0].staff.max_shift_sp = 0.5;
    let extreme_note = NoteObstacle {
        note_id: "n-extreme".to_string(),
        staff_id: 1,
        system_index: 0,
        measure_index: 1,
        tick: 480,
        x_sp: 5.0,
        head_top_y_sp: -6.0,
        head_bottom_y_sp: -5.0,
        has_stem: true,
        stem_top_y_sp: -9.0,
        stem_bottom_y_sp: -5.5,
        ledger_count_above: 4,
        ledger_count_below: 0,
        ledger_top_y_sp: -4.0,
        ledger_bottom_y_sp: 4.0,
        accidental_top_y_sp: None,
        accidental_bottom_y_sp: None,
    };
    let sp = match OttavaSpanner::new("sp-ex", 1, OttavaKind::OttavaAlta, 1, 1, 0, 960) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建记号失败: {e}");
            return;
        }
    };
    let err = plan_ottava_spanner(&sp, &systems, &[extreme_note]);
    assert!(matches!(
        err,
        Err(OttavaSpecError::CollisionBudgetExceeded { .. })
    ));
}

#[test]
fn loco_policy_variants_and_show_bracket_at_end() {
    let systems = two_system_layouts(1);
    let mut sp = match OttavaSpanner::new("sp-loco", 1, OttavaKind::OttavaAlta, 1, 1, 0, 960) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建记号失败: {e}");
            return;
        }
    };
    sp.show_bracket_at_end = false;

    sp.loco_policy = LocoPolicy::Never;
    assert!(!should_emit_loco(&sp));

    sp.loco_policy = LocoPolicy::OnExplicitCancel;
    sp.explicit_loco_cancel = false;
    assert!(!should_emit_loco(&sp));
    sp.explicit_loco_cancel = true;
    assert!(should_emit_loco(&sp));

    sp.loco_policy = LocoPolicy::OnlyWhenCrossesMeasure;
    assert!(!should_emit_loco(&sp));

    let plan = match plan_ottava_spanner(&sp, &systems, &[]) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "规划失败: {e}");
            return;
        }
    };
    assert_eq!(plan.segments[0].hook_direction, HookDirection::None);
    assert!(plan.loco_annotation.is_none());
}

#[test]
fn batch_planning_validation_overlap_and_fingerprint() {
    let systems = two_system_layouts(1);
    let sp1 = match OttavaSpanner::new("sp-01", 1, OttavaKind::OttavaAlta, 1, 2, 0, 1200) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建 sp1 失败: {e}");
            return;
        }
    };
    let sp2 = match OttavaSpanner::new("sp-02", 1, OttavaKind::QuindicesimaAlta, 1, 2, 1000, 1800) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建 sp2 失败: {e}");
            return;
        }
    };
    let overlap_err = plan_ottava_spanners(&[sp1.clone(), sp2], &systems, &[]);
    assert!(matches!(
        overlap_err,
        Err(OttavaSpecError::OverlappingSpanner { .. })
    ));

    let dup_err = plan_ottava_spanners(&[sp1.clone(), sp1.clone()], &systems, &[]);
    assert!(matches!(
        dup_err,
        Err(OttavaSpecError::DuplicateSpannerId { .. })
    ));

    let sp_below = match OttavaSpanner::new("sp-03", 1, OttavaKind::OttavaBassa, 1, 3, 200, 2600) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建 sp-03 失败: {e}");
            return;
        }
    };
    let batch1 = match plan_ottava_spanners(&[sp1.clone(), sp_below.clone()], &systems, &[]) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "批规划 1 失败: {e}");
            return;
        }
    };
    let batch2 = match plan_ottava_spanners(&[sp_below, sp1], &systems, &[]) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "批规划 2 失败: {e}");
            return;
        }
    };
    let fp1 = deterministic_plan_fingerprint(&batch1);
    let fp2 = deterministic_plan_fingerprint(&batch2);
    assert!(fp1.starts_with("ottava-v1:"));
    assert_eq!(fp1, fp2);
    assert_eq!(batch1.total_segments, 3);
}

#[test]
fn stacked_segment_separation_and_validation_errors() {
    let systems = two_system_layouts(1);
    let sp_a = match OttavaSpanner::new("sa", 1, OttavaKind::OttavaAlta, 1, 1, 0, 960) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "创建 sa 失败: {e}");
            return;
        }
    };
    let mut segs = match split_spanner_across_systems(&sp_a, &systems) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "切分失败: {e}");
            return;
        }
    };
    let mut second = segs[0].clone();
    second.spanner_id = "sb".to_string();
    segs.push(second);
    resolve_stacked_segments_on_system(&mut segs, systems[0].staff.stacked_gap_sp);
    assert!(segs[1].baseline_y_sp < segs[0].baseline_y_sp);
    assert!(segs[1].collision_shift_sp > 0.0);

    assert!(matches!(
        OttavaSpanner::new("", 1, OttavaKind::OttavaAlta, 1, 1, 0, 480),
        Err(OttavaSpecError::EmptySpannerId)
    ));
    assert!(matches!(
        OttavaSpanner::new("bad-m", 1, OttavaKind::OttavaAlta, 3, 2, 0, 480),
        Err(OttavaSpecError::InvalidMeasureRange { .. })
    ));
    assert!(matches!(
        OttavaSpanner::new("bad-t", 1, OttavaKind::OttavaAlta, 1, 1, 480, 480),
        Err(OttavaSpecError::InvalidTickRange { .. })
    ));
    assert!(matches!(
        split_spanner_across_systems(&sp_a, &[]),
        Err(OttavaSpecError::EmptySystems)
    ));
}
