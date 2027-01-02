use std::collections::BTreeSet;

use super::{
    BrushStrokeAnchor, JitterConstraint, MidiNoteEvent, SelectionFilter, VelocityBrushMode,
    VelocityBrushSpec, VelocityError, apply_edit_plan, build_inverse_plan, compose_edit_plans,
    deterministic_jitter_offset, evaluate_ramp_normalized, evaluate_stroke_polyline,
    normalize_tick_position, note_matches_filter, plan_polyline_brush, plan_velocity_brush,
    revert_with_undo_token, validate_spec, validate_stroke_path,
};

fn make_note(
    note_id: u64,
    tick: u64,
    pitch: u8,
    channel: u8,
    velocity: u8,
    selected: bool,
) -> MidiNoteEvent {
    MidiNoteEvent {
        note_id,
        tick,
        duration_ticks: 240,
        pitch,
        channel,
        velocity,
        selected,
    }
}

fn sample_phrase() -> Vec<MidiNoteEvent> {
    vec![
        make_note(1, 0, 60, 0, 64, true),
        make_note(2, 480, 62, 0, 64, true),
        make_note(3, 960, 64, 0, 64, true),
        make_note(4, 1440, 65, 0, 64, true),
        make_note(5, 1920, 67, 0, 64, true),
    ]
}

#[test]
fn linear_ramp_crescendo_and_decrescendo() {
    let notes = sample_phrase();
    let spec = VelocityBrushSpec {
        mode: VelocityBrushMode::LinearRamp {
            start_velocity: 40,
            end_velocity: 120,
        },
        filter: SelectionFilter::full_range(0, 1920),
        jitter: None,
        output_min: 1,
        output_max: 127,
        dry_run: true,
        revision_id: 1,
    };
    let plan = plan_velocity_brush(&notes, &spec);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.summary.inspected_count, 5);
        assert_eq!(p.summary.matched_count, 5);
        assert_eq!(p.summary.changed_count, 5);
        assert_eq!(p.deltas[&1].planned_velocity, 40);
        assert_eq!(p.deltas[&2].planned_velocity, 60);
        assert_eq!(p.deltas[&3].planned_velocity, 80);
        assert_eq!(p.deltas[&4].planned_velocity, 100);
        assert_eq!(p.deltas[&5].planned_velocity, 120);
        assert_eq!(p.summary.min_after, Some(40));
        assert_eq!(p.summary.max_after, Some(120));
    }

    let down_spec = VelocityBrushSpec {
        mode: VelocityBrushMode::LinearRamp {
            start_velocity: 100,
            end_velocity: 20,
        },
        ..spec
    };
    let down = plan_velocity_brush(&notes, &down_spec);
    assert!(down.is_ok());
    if let Ok(p) = down {
        assert_eq!(p.deltas[&1].planned_velocity, 100);
        assert_eq!(p.deltas[&3].planned_velocity, 60);
        assert_eq!(p.deltas[&5].planned_velocity, 20);
        assert_eq!(p.deltas[&5].signed_delta, -44);
    }
}

#[test]
fn exponential_ramp_bends_midpoint_nonlinearly() {
    let notes = sample_phrase();
    let slow_rise = VelocityBrushSpec {
        mode: VelocityBrushMode::ExponentialRamp {
            start_velocity: 20,
            end_velocity: 120,
            exponent: 2.0,
        },
        filter: SelectionFilter::full_range(0, 1920),
        jitter: None,
        output_min: 1,
        output_max: 127,
        dry_run: true,
        revision_id: 2,
    };
    let plan = plan_velocity_brush(&notes, &slow_rise);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.deltas[&1].planned_velocity, 20);
        assert_eq!(p.deltas[&3].planned_velocity, 45);
        assert_eq!(p.deltas[&5].planned_velocity, 120);
    }

    let fast_rise = evaluate_ramp_normalized(
        &VelocityBrushMode::ExponentialRamp {
            start_velocity: 20,
            end_velocity: 120,
            exponent: 0.5,
        },
        64,
        0.5,
    );
    assert!(fast_rise.is_ok());
    if let Ok(val) = fast_rise {
        assert!(val > 90.0 && val < 92.0);
    }
}

#[test]
fn relative_scaling_preserves_anchor_and_expands_dynamics() {
    let notes = vec![
        make_note(10, 0, 60, 0, 40, true),
        make_note(11, 960, 60, 0, 64, true),
        make_note(12, 1920, 60, 0, 100, true),
    ];
    let spec = VelocityBrushSpec {
        mode: VelocityBrushMode::RelativeScale {
            start_factor: 0.5,
            end_factor: 1.5,
            anchor_velocity: 64,
        },
        filter: SelectionFilter::full_range(0, 1920),
        jitter: None,
        output_min: 10,
        output_max: 120,
        dry_run: true,
        revision_id: 3,
    };
    let plan = plan_velocity_brush(&notes, &spec);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.deltas[&10].planned_velocity, 52);
        assert_eq!(p.deltas[&11].planned_velocity, 64);
        assert_eq!(p.deltas[&12].planned_velocity, 118);
        assert_eq!(p.summary.unchanged_count, 1);
    }
}

#[test]
fn jitter_constraint_is_deterministic_and_respects_boundaries() {
    let constraint = JitterConstraint {
        seed: 20270102,
        max_delta: 12,
        bipolar: true,
        preserve_boundaries: true,
        min_clamp: 20,
        max_clamp: 110,
    };
    let b = deterministic_jitter_offset(1, 0, &constraint, true);
    assert_eq!(b, 0);
    let a1 = deterministic_jitter_offset(2, 480, &constraint, false);
    let a2 = deterministic_jitter_offset(2, 480, &constraint, false);
    assert_eq!(a1, a2);
    assert!((-12..=12).contains(&a1));

    let notes = sample_phrase();
    let spec = VelocityBrushSpec {
        mode: VelocityBrushMode::UniformSet {
            target_velocity: 108,
        },
        filter: SelectionFilter::full_range(0, 1920),
        jitter: Some(JitterConstraint {
            seed: 99,
            max_delta: 10,
            bipolar: false,
            preserve_boundaries: true,
            min_clamp: 20,
            max_clamp: 110,
        }),
        output_min: 1,
        output_max: 127,
        dry_run: true,
        revision_id: 4,
    };
    let plan = plan_velocity_brush(&notes, &spec);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.deltas[&1].jitter_applied, 0);
        assert_eq!(p.deltas[&5].jitter_applied, 0);
        assert_eq!(p.deltas[&1].planned_velocity, 108);
        assert_eq!(p.deltas[&5].planned_velocity, 108);
        for id in [2u64, 3, 4] {
            let d = &p.deltas[&id];
            assert!(d.jitter_applied >= 0 && d.jitter_applied <= 10);
            assert!(d.planned_velocity >= 20 && d.planned_velocity <= 110);
        }
    }
}

#[test]
fn selection_filter_excludes_unmatched_notes() {
    let mut channels = BTreeSet::new();
    channels.insert(2);
    let filter = SelectionFilter {
        selected_only: true,
        start_tick: 100,
        end_tick: 1500,
        min_pitch: 50,
        max_pitch: 72,
        channels,
        min_velocity: 30,
        max_velocity: 100,
    };
    let matched = make_note(1, 480, 60, 2, 80, true);
    let unselected = make_note(2, 480, 60, 2, 80, false);
    let wrong_ch = make_note(3, 480, 60, 1, 80, true);
    let wrong_pitch = make_note(4, 480, 80, 2, 80, true);
    let out_of_time = make_note(5, 1600, 60, 2, 80, true);
    let out_of_vel = make_note(6, 480, 60, 2, 120, true);

    assert!(note_matches_filter(&matched, &filter));
    assert!(!note_matches_filter(&unselected, &filter));
    assert!(!note_matches_filter(&wrong_ch, &filter));
    assert!(!note_matches_filter(&wrong_pitch, &filter));
    assert!(!note_matches_filter(&out_of_time, &filter));
    assert!(!note_matches_filter(&out_of_vel, &filter));

    let spec = VelocityBrushSpec {
        mode: VelocityBrushMode::UniformSet {
            target_velocity: 55,
        },
        filter,
        jitter: None,
        output_min: 1,
        output_max: 127,
        dry_run: true,
        revision_id: 5,
    };
    let all = vec![
        matched,
        unselected,
        wrong_ch,
        wrong_pitch,
        out_of_time,
        out_of_vel,
    ];
    let plan = plan_velocity_brush(&all, &spec);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.summary.matched_count, 1);
        assert_eq!(p.skipped_note_ids.len(), 5);
        assert!(p.deltas.contains_key(&1));
    }
}

#[test]
fn non_destructive_apply_undo_and_inverse_roundtrip() {
    let notes = sample_phrase();
    let spec = VelocityBrushSpec {
        mode: VelocityBrushMode::LinearRamp {
            start_velocity: 32,
            end_velocity: 112,
        },
        filter: SelectionFilter::full_range(0, 1920),
        jitter: None,
        output_min: 1,
        output_max: 127,
        dry_run: false,
        revision_id: 10,
    };
    let plan = plan_velocity_brush(&notes, &spec);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        let applied = apply_edit_plan(&notes, &p);
        assert!(applied.is_ok());
        if let Ok((after, token)) = applied {
            assert_eq!(notes[0].velocity, 64);
            assert_eq!(after[0].velocity, 32);
            assert_eq!(after[4].velocity, 112);

            let reverted = revert_with_undo_token(&after, &token);
            assert_eq!(reverted, Ok(notes.clone()));

            let inv = build_inverse_plan(&p);
            assert!(inv.is_ok());
            if let Ok(inv_plan) = inv {
                let reapplied = apply_edit_plan(&after, &inv_plan);
                assert!(reapplied.is_ok());
                if let Ok((restored, _)) = reapplied {
                    assert_eq!(restored, notes);
                }
            }
        }
    }
}

#[test]
fn compose_edit_plans_merges_and_detects_conflicts() {
    let notes = sample_phrase();
    let first_spec = VelocityBrushSpec {
        mode: VelocityBrushMode::LinearRamp {
            start_velocity: 40,
            end_velocity: 80,
        },
        filter: SelectionFilter::full_range(0, 1920),
        jitter: None,
        output_min: 1,
        output_max: 127,
        dry_run: false,
        revision_id: 1,
    };
    let first = plan_velocity_brush(&notes, &first_spec);
    assert!(first.is_ok());
    if let Ok(p1) = first {
        let applied = apply_edit_plan(&notes, &p1);
        assert!(applied.is_ok());
        if let Ok((mid_notes, _)) = applied {
            let second_spec = VelocityBrushSpec {
                mode: VelocityBrushMode::RelativeScale {
                    start_factor: 1.0,
                    end_factor: 1.5,
                    anchor_velocity: 40,
                },
                filter: SelectionFilter::full_range(0, 1920),
                jitter: None,
                output_min: 1,
                output_max: 127,
                dry_run: false,
                revision_id: 2,
            };
            let second = plan_velocity_brush(&mid_notes, &second_spec);
            assert!(second.is_ok());
            if let Ok(p2) = second {
                let merged = compose_edit_plans(&p1, &p2);
                assert!(merged.is_ok());
                if let Ok(mp) = merged {
                    assert_eq!(mp.revision_id, 2);
                    assert_eq!(mp.deltas[&1].original_velocity, 64);
                    assert_eq!(mp.deltas[&1].planned_velocity, 40);
                    assert_eq!(mp.deltas[&5].planned_velocity, 100);
                }
            }
        }
        let conflict = compose_edit_plans(&p1, &p1);
        assert!(matches!(
            conflict,
            Err(VelocityError::RevisionConflict { .. })
        ));
    }
}

#[test]
fn polyline_brush_interpolates_multi_anchor_stroke() {
    let anchors = vec![
        BrushStrokeAnchor {
            tick: 0,
            velocity: 30,
        },
        BrushStrokeAnchor {
            tick: 960,
            velocity: 110,
        },
        BrushStrokeAnchor {
            tick: 1920,
            velocity: 50,
        },
    ];
    assert_eq!(validate_stroke_path(&anchors), Ok(()));
    assert_eq!(evaluate_stroke_polyline(&anchors, 0), Ok(30));
    assert_eq!(evaluate_stroke_polyline(&anchors, 480), Ok(70));
    assert_eq!(evaluate_stroke_polyline(&anchors, 960), Ok(110));
    assert_eq!(evaluate_stroke_polyline(&anchors, 1440), Ok(80));
    assert_eq!(evaluate_stroke_polyline(&anchors, 2400), Ok(50));

    let notes = sample_phrase();
    let plan = plan_polyline_brush(
        &notes,
        &anchors,
        &SelectionFilter::full_range(0, 1920),
        None,
        1,
        127,
        7,
    );
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.deltas[&2].planned_velocity, 70);
        assert_eq!(p.deltas[&3].planned_velocity, 110);
        assert_eq!(p.deltas[&4].planned_velocity, 80);
    }
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    assert_eq!(normalize_tick_position(50, 100, 100), 0.0);
    let bad_spec = VelocityBrushSpec {
        mode: VelocityBrushMode::ExponentialRamp {
            start_velocity: 10,
            end_velocity: 100,
            exponent: 0.0,
        },
        filter: SelectionFilter::full_range(0, 480),
        jitter: None,
        output_min: 1,
        output_max: 127,
        dry_run: true,
        revision_id: 1,
    };
    let err = validate_spec(&bad_spec);
    assert!(matches!(
        err,
        Err(VelocityError::InvalidCurveExponent { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("指数曲线参数无效"));
    }

    let bad_range = VelocityBrushSpec {
        mode: VelocityBrushMode::UniformSet {
            target_velocity: 60,
        },
        filter: SelectionFilter::full_range(500, 100),
        jitter: None,
        output_min: 1,
        output_max: 127,
        dry_run: true,
        revision_id: 1,
    };
    assert!(matches!(
        validate_spec(&bad_range),
        Err(VelocityError::InvalidTimeSpan { .. })
    ));

    let bad_path = vec![
        BrushStrokeAnchor {
            tick: 100,
            velocity: 40,
        },
        BrushStrokeAnchor {
            tick: 100,
            velocity: 80,
        },
    ];
    assert_eq!(
        validate_stroke_path(&bad_path),
        Err(VelocityError::NonMonotonicStrokePath)
    );
    assert_eq!(
        validate_stroke_path(&[]),
        Err(VelocityError::EmptyStrokePath)
    );

    let dup_notes = vec![
        make_note(7, 0, 60, 0, 64, true),
        make_note(7, 240, 62, 0, 64, true),
    ];
    let ok_spec = VelocityBrushSpec {
        mode: VelocityBrushMode::UniformSet {
            target_velocity: 80,
        },
        filter: SelectionFilter::full_range(0, 480),
        jitter: None,
        output_min: 1,
        output_max: 127,
        dry_run: true,
        revision_id: 1,
    };
    assert_eq!(
        plan_velocity_brush(&dup_notes, &ok_spec),
        Err(VelocityError::DuplicateNoteId { note_id: 7 })
    );
}
