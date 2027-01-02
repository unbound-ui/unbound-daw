use super::{
    BeamNoteInput, CollisionKind, CrossStaffBeamMode, GrandStaffBeamPlanner, GrandStaffConfig,
    GrandStaffLane, HandRole, SpecError, StemDirection, VoiceSplitReason,
};

fn note(
    note_id: u32,
    tick: u64,
    midi_pitch: u8,
    staff_position_sp: f64,
    beam_count: u8,
    voice_id: u8,
) -> BeamNoteInput {
    BeamNoteInput {
        note_id,
        tick,
        midi_pitch,
        staff_position_sp,
        beam_count,
        voice_id,
        preferred_staff: None,
        preferred_hand: None,
    }
}

#[test]
fn default_config_is_valid() {
    let config = GrandStaffConfig::default();
    assert!(config.validate().is_ok());
    assert!(GrandStaffBeamPlanner::new(config).is_ok());
}

#[test]
fn invalid_config_metrics_rejected_with_chinese_messages() {
    let mut cfg = GrandStaffConfig::default();
    cfg.inter_staff_distance_sp = f64::NAN;
    let err = GrandStaffBeamPlanner::new(cfg).err();
    assert!(matches!(
        err,
        Some(SpecError::NonFiniteMetric {
            field: "inter_staff_distance_sp"
        })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("有限数值"));
    }

    let mut cfg = GrandStaffConfig::default();
    cfg.inter_staff_distance_sp = 0.0;
    let err = GrandStaffBeamPlanner::new(cfg).err();
    assert!(matches!(err, Some(SpecError::InvalidStaffDistance { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("大谱表间距非法"));
    }

    let mut cfg = GrandStaffConfig::default();
    cfg.max_stem_length_sp = 1.0;
    assert!(matches!(
        GrandStaffBeamPlanner::new(cfg).err(),
        Some(SpecError::InvalidStemBounds { .. })
    ));

    let mut cfg = GrandStaffConfig::default();
    cfg.max_knee_slope = 1.5;
    assert!(matches!(
        GrandStaffBeamPlanner::new(cfg).err(),
        Some(SpecError::InvalidSlopeLimit { .. })
    ));

    let mut cfg = GrandStaffConfig::default();
    cfg.max_hand_span_semitones = 0;
    assert!(matches!(
        GrandStaffBeamPlanner::new(cfg).err(),
        Some(SpecError::InvalidSpanThreshold { .. })
    ));
}

#[test]
fn empty_and_malformed_groups_return_errors() {
    let Ok(planner) = GrandStaffBeamPlanner::new(GrandStaffConfig::default()) else {
        assert!(false, "planner initialization failed");
        return;
    };

    assert_eq!(planner.plan_group(&[]), Err(SpecError::EmptyBeamGroup));

    let bad_pitch = vec![note(1, 0, 128, 0.0, 1, 1)];
    assert_eq!(
        planner.plan_group(&bad_pitch),
        Err(SpecError::InvalidNotePitch {
            note_id: 1,
            midi_pitch: 128
        })
    );

    let dup_id = vec![note(7, 0, 60, 0.0, 1, 1), note(7, 120, 64, 0.5, 1, 1)];
    assert_eq!(
        planner.plan_group(&dup_id),
        Err(SpecError::DuplicateNoteId { note_id: 7 })
    );

    let unsorted = vec![note(1, 240, 60, 0.0, 1, 1), note(2, 120, 62, 0.5, 1, 1)];
    assert_eq!(
        planner.plan_group(&unsorted),
        Err(SpecError::UnsortedTickSequence {
            previous_tick: 240,
            current_tick: 120
        })
    );

    let bad_beam = vec![note(3, 0, 60, 0.0, 0, 1)];
    assert_eq!(
        planner.plan_group(&bad_beam),
        Err(SpecError::InvalidBeamCount {
            note_id: 3,
            beam_count: 0
        })
    );

    let bad_voice = vec![note(4, 0, 60, 0.0, 1, 5)];
    assert_eq!(
        planner.plan_group(&bad_voice),
        Err(SpecError::InvalidVoiceId {
            note_id: 4,
            voice_id: 5
        })
    );
}

#[test]
fn same_staff_treble_only_group_stays_same_staff() {
    let Ok(planner) = GrandStaffBeamPlanner::new(GrandStaffConfig::default()) else {
        assert!(false, "planner initialization failed");
        return;
    };

    let notes = vec![
        note(1, 0, 72, 0.5, 1, 1),
        note(2, 120, 74, 1.0, 1, 1),
        note(3, 240, 76, 1.5, 1, 1),
    ];
    let Ok(plan) = planner.plan_group(&notes) else {
        assert!(false, "plan_group failed");
        return;
    };

    assert_eq!(plan.mode, CrossStaffBeamMode::SameStaff);
    assert_eq!(
        plan.staff_note_counts.get(&GrandStaffLane::Treble),
        Some(&3)
    );
    assert_eq!(plan.staff_note_counts.get(&GrandStaffLane::Bass), None);
    for p in &plan.placements {
        assert_eq!(p.assigned_staff, GrandStaffLane::Treble);
        assert_eq!(p.assigned_hand, HandRole::RightHand);
        assert_eq!(p.stem_direction, StemDirection::Down);
    }
}

#[test]
fn cross_staff_alternating_notes_produce_centered_knee_beam() {
    let Ok(planner) = GrandStaffBeamPlanner::new(GrandStaffConfig::default()) else {
        assert!(false, "planner initialization failed");
        return;
    };

    let notes = vec![
        note(1, 0, 48, -0.5, 2, 1),
        note(2, 120, 67, -1.0, 2, 1),
        note(3, 240, 52, 0.5, 2, 1),
        note(4, 360, 71, 0.0, 2, 1),
    ];
    let Ok(plan) = planner.plan_group(&notes) else {
        assert!(false, "plan_group failed");
        return;
    };

    assert_eq!(plan.mode, CrossStaffBeamMode::KneeBeam);
    assert_eq!(plan.staff_note_counts.get(&GrandStaffLane::Bass), Some(&2));
    assert_eq!(
        plan.staff_note_counts.get(&GrandStaffLane::Treble),
        Some(&2)
    );
    assert!(plan.beam_slope.abs() <= planner.config().max_knee_slope + 1e-9);
    assert!(plan.is_balanced_knee);

    assert_eq!(plan.placements[0].assigned_staff, GrandStaffLane::Bass);
    assert_eq!(plan.placements[0].stem_direction, StemDirection::Up);
    assert_eq!(plan.placements[1].assigned_staff, GrandStaffLane::Treble);
    assert_eq!(plan.placements[1].stem_direction, StemDirection::Down);
    assert_eq!(plan.placements[2].assigned_staff, GrandStaffLane::Bass);
    assert_eq!(plan.placements[2].stem_direction, StemDirection::Up);
    assert_eq!(plan.placements[3].assigned_staff, GrandStaffLane::Treble);
    assert_eq!(plan.placements[3].stem_direction, StemDirection::Down);
}

#[test]
fn manual_override_and_hand_span_split_reasons_are_tracked() {
    let Ok(planner) = GrandStaffBeamPlanner::new(GrandStaffConfig::default()) else {
        assert!(false, "planner initialization failed");
        return;
    };

    let mut overridden = note(10, 0, 72, 0.0, 1, 1);
    overridden.preferred_staff = Some(GrandStaffLane::Bass);
    overridden.preferred_hand = Some(HandRole::Shared);

    let notes = vec![
        overridden,
        note(11, 120, 79, 2.0, 1, 1),
        note(12, 240, 62, -2.5, 1, 1),
    ];
    let Ok(plan) = planner.plan_group(&notes) else {
        assert!(false, "plan_group failed");
        return;
    };

    assert_eq!(
        plan.placements[0].split_reason,
        VoiceSplitReason::ManualOverride
    );
    assert_eq!(plan.placements[0].assigned_hand, HandRole::Shared);
    assert_eq!(
        plan.placements[2].split_reason,
        VoiceSplitReason::HandSpanLimit
    );
    assert_eq!(plan.placements[2].assigned_staff, GrandStaffLane::Bass);
}

#[test]
fn simultaneous_close_voices_shift_horizontally_to_avoid_clash() {
    let Ok(planner) = GrandStaffBeamPlanner::new(GrandStaffConfig::default()) else {
        assert!(false, "planner initialization failed");
        return;
    };

    let notes = vec![
        note(1, 0, 67, -1.0, 1, 1),
        note(2, 0, 68, -0.5, 1, 2),
        note(3, 120, 48, -0.5, 1, 1),
    ];
    let Ok(plan) = planner.plan_group(&notes) else {
        assert!(false, "plan_group failed");
        return;
    };

    assert!(plan.placements[1].horizontal_offset_sp > 0.0);
    assert!(
        plan.collisions
            .iter()
            .any(|c| c.kind == CollisionKind::VoiceStemClash && c.resolved)
    );
}

#[test]
fn narrow_inter_staff_gap_falls_back_to_split_at_staff() {
    let mut cfg = GrandStaffConfig::default();
    cfg.inter_staff_distance_sp = 2.0;
    let Ok(planner) = GrandStaffBeamPlanner::new(cfg) else {
        assert!(false, "planner initialization failed");
        return;
    };

    let notes = vec![note(1, 0, 48, -0.5, 3, 1), note(2, 120, 72, 0.5, 3, 1)];
    let Ok(plan) = planner.plan_group(&notes) else {
        assert!(false, "plan_group failed");
        return;
    };

    assert_eq!(plan.mode, CrossStaffBeamMode::SplitAtStaff);
    assert!(
        plan.collisions
            .iter()
            .any(|c| c.kind == CollisionKind::InsufficientInterStaffGap && c.resolved)
    );
}
