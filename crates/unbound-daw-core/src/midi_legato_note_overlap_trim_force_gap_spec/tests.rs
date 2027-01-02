use super::{
    GapAlignmentMode, LegatoDirection, LegatoForceGapConfig, LegatoNote, LegatoTrimError,
    MinDurationStrategy, OverlapScope, SameStartPolicy, TrimActionKind, apply_legato_overlap_trim,
    audit_group_overlaps, base_ppq, compute_target_gap_ticks, max_gap_ticks, max_notes_per_batch,
    plan_legato_overlap_trim, scale_tick_to_ppq960, verify_idempotence,
};

fn note(id: u64, channel: u8, pitch: u8, start: u64, dur: u64) -> LegatoNote {
    LegatoNote {
        note_id: id,
        channel,
        pitch,
        velocity: 100,
        start_tick: start,
        duration_ticks: dur,
        key_group: 0,
        pinned: false,
    }
}

#[test]
fn base_constants_match_ppq960_spec() {
    assert_eq!(base_ppq(), 960);
    assert_eq!(max_gap_ticks(), 3840);
    assert_eq!(max_notes_per_batch(), 65_536);
}

#[test]
fn scale_legacy_ppq_round_trips_accurately() {
    let scaled_480 = scale_tick_to_ppq960(240, 480);
    assert_eq!(scaled_480, Ok(480));
    let scaled_960 = scale_tick_to_ppq960(960, 960);
    assert_eq!(scaled_960, Ok(960));
    let scaled_384 = scale_tick_to_ppq960(192, 384);
    assert_eq!(scaled_384, Ok(480));
    assert_eq!(
        scale_tick_to_ppq960(100, 0),
        Err(LegatoTrimError::InvalidLegacyPpq { ppq: 0 })
    );
    assert_eq!(
        scale_tick_to_ppq960(100, 9601),
        Err(LegatoTrimError::InvalidLegacyPpq { ppq: 9601 })
    );
}

#[test]
fn target_gap_modes_compute_correctly() {
    assert_eq!(
        compute_target_gap_ticks(960, GapAlignmentMode::FixedTicks(30)),
        Ok(30)
    );
    assert_eq!(
        compute_target_gap_ticks(
            1000,
            GapAlignmentMode::RatioOfSourceDurationPermille {
                permille: 125,
                max_cap_ticks: 500,
            }
        ),
        Ok(125)
    );
    assert_eq!(
        compute_target_gap_ticks(
            4000,
            GapAlignmentMode::RatioOfSourceDurationPermille {
                permille: 250,
                max_cap_ticks: 200,
            }
        ),
        Ok(200)
    );
    assert_eq!(
        compute_target_gap_ticks(
            960,
            GapAlignmentMode::GridQuantizedGap {
                grid_ticks: 60,
                min_gap_ticks: 65,
            }
        ),
        Ok(120)
    );
    assert_eq!(
        compute_target_gap_ticks(
            960,
            GapAlignmentMode::GridQuantizedGap {
                grid_ticks: 0,
                min_gap_ticks: 60,
            }
        ),
        Err(LegatoTrimError::InvalidGridGap {
            grid_ticks: 0,
            min_gap_ticks: 60,
        })
    );
}

#[test]
fn same_pitch_overlap_trim_and_legato_extend() {
    let notes = [
        note(1, 0, 60, 0, 600),
        note(2, 0, 60, 480, 200),
        note(3, 0, 60, 960, 480),
    ];
    let config = LegatoForceGapConfig {
        gap_mode: GapAlignmentMode::FixedTicks(20),
        ..LegatoForceGapConfig::default_legato()
    };
    let plan = plan_legato_overlap_trim(&notes, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.notes.len(), 3);
        assert_eq!(p.notes[0].duration_ticks, 460);
        assert_eq!(p.notes[1].duration_ticks, 460);
        assert_eq!(p.notes[2].duration_ticks, 480);
        assert_eq!(p.summary.overlap_trimmed_count, 1);
        assert_eq!(p.summary.extended_count, 1);
        assert_eq!(p.summary.remaining_overlap_count, 0);
        assert_eq!(p.summary.remaining_gap_violation_count, 0);
    }
}

#[test]
fn force_gap_trim_without_overlap() {
    let notes = [note(1, 0, 64, 0, 470), note(2, 0, 64, 480, 480)];
    let config = LegatoForceGapConfig {
        gap_mode: GapAlignmentMode::FixedTicks(40),
        direction: LegatoDirection::TrimOverlapOnly,
        ..LegatoForceGapConfig::default_overlap_trim_only()
    };
    let plan = plan_legato_overlap_trim(&notes, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.notes[0].duration_ticks, 440);
        assert_eq!(p.records[0].action, TrimActionKind::ForceGapTrim);
        assert_eq!(p.summary.force_gap_trimmed_count, 1);
        assert_eq!(p.summary.remaining_gap_violation_count, 0);
    }
}

#[test]
fn extend_gaps_only_never_trims_overlap() {
    let notes = [
        note(1, 0, 60, 0, 600),
        note(2, 0, 60, 480, 200),
        note(3, 0, 60, 960, 480),
    ];
    let config = LegatoForceGapConfig {
        direction: LegatoDirection::ExtendGapsOnly,
        gap_mode: GapAlignmentMode::FixedTicks(0),
        ..LegatoForceGapConfig::default_legato()
    };
    let plan = plan_legato_overlap_trim(&notes, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.notes[0].duration_ticks, 600);
        assert_eq!(p.notes[1].duration_ticks, 480);
        assert_eq!(p.summary.overlap_trimmed_count, 0);
        assert_eq!(p.summary.extended_count, 1);
    }
}

#[test]
fn max_extension_limit_caps_legato_length() {
    let notes = [note(1, 0, 60, 0, 100), note(2, 0, 60, 960, 200)];
    let config = LegatoForceGapConfig {
        max_extension_ticks: 200,
        ..LegatoForceGapConfig::default_legato()
    };
    let result = apply_legato_overlap_trim(&notes, &config);
    assert!(result.is_ok());
    if let Ok(out) = result {
        assert_eq!(out[0].duration_ticks, 300);
    }
}

#[test]
fn min_duration_strategies_clamp_drop_and_fail() {
    let notes = [note(1, 0, 60, 0, 100), note(2, 0, 60, 20, 480)];
    let clamp_cfg = LegatoForceGapConfig {
        gap_mode: GapAlignmentMode::FixedTicks(15),
        min_duration_ticks: 12,
        min_duration_strategy: MinDurationStrategy::ClampToMin,
        ..LegatoForceGapConfig::default_legato()
    };
    let clamp_plan = plan_legato_overlap_trim(&notes, &clamp_cfg);
    assert!(clamp_plan.is_ok());
    if let Ok(p) = clamp_plan {
        assert_eq!(p.notes.len(), 2);
        assert_eq!(p.notes[0].duration_ticks, 12);
        assert_eq!(p.records[0].action, TrimActionKind::ClampedToMinDuration);
    }

    let drop_cfg = LegatoForceGapConfig {
        min_duration_strategy: MinDurationStrategy::DropIfBelowMin,
        ..clamp_cfg
    };
    let drop_plan = plan_legato_overlap_trim(&notes, &drop_cfg);
    assert!(drop_plan.is_ok());
    if let Ok(p) = drop_plan {
        assert_eq!(p.notes.len(), 1);
        assert_eq!(p.notes[0].note_id, 2);
        assert!(p.dropped_note_ids.contains(&1));
        assert_eq!(p.summary.dropped_count, 1);
    }

    let fail_cfg = LegatoForceGapConfig {
        min_duration_strategy: MinDurationStrategy::FailOnViolation,
        ..clamp_cfg
    };
    assert_eq!(
        plan_legato_overlap_trim(&notes, &fail_cfg),
        Err(LegatoTrimError::EmptyResultAfterTrim { note_id: 1 })
    );
}

#[test]
fn monophonic_scope_and_same_start_winner_policies() {
    let notes = [
        LegatoNote {
            note_id: 10,
            channel: 0,
            pitch: 60,
            velocity: 80,
            start_tick: 0,
            duration_ticks: 960,
            key_group: 0,
            pinned: false,
        },
        LegatoNote {
            note_id: 11,
            channel: 0,
            pitch: 67,
            velocity: 110,
            start_tick: 0,
            duration_ticks: 480,
            key_group: 0,
            pinned: false,
        },
        note(12, 0, 64, 480, 480),
    ];

    let cfg = LegatoForceGapConfig::strict_monophonic_gap(24);
    let plan = plan_legato_overlap_trim(&notes, &cfg);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.notes.len(), 2);
        assert_eq!(p.notes[0].note_id, 11);
        assert_eq!(p.notes[0].duration_ticks, 456);
        assert_eq!(p.notes[1].note_id, 12);
        assert_eq!(p.summary.duplicate_attack_count, 1);
        assert_eq!(p.summary.remaining_overlap_count, 0);
        assert_eq!(p.summary.remaining_gap_violation_count, 0);
    }

    let longest_cfg = LegatoForceGapConfig {
        same_start_policy: SameStartPolicy::KeepLongestDuration,
        ..cfg
    };
    let longest_plan = plan_legato_overlap_trim(&notes, &longest_cfg);
    assert!(longest_plan.is_ok());
    if let Ok(p) = longest_plan {
        assert_eq!(p.notes[0].note_id, 10);
        assert_eq!(p.notes[0].duration_ticks, 456);
    }
}

#[test]
fn pinned_note_is_preserved_without_mutation() {
    let notes = [
        LegatoNote {
            note_id: 1,
            channel: 0,
            pitch: 60,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 600,
            key_group: 0,
            pinned: true,
        },
        note(2, 0, 60, 480, 480),
    ];
    let config = LegatoForceGapConfig::default_legato();
    let plan = plan_legato_overlap_trim(&notes, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.notes[0].duration_ticks, 600);
        assert_eq!(p.records[0].action, TrimActionKind::PinnedPreserved);
        assert_eq!(p.summary.pinned_preserved_count, 1);
    }
}

#[test]
fn custom_key_group_isolates_trim_scopes() {
    let notes = [
        LegatoNote {
            note_id: 1,
            channel: 0,
            pitch: 60,
            velocity: 100,
            start_tick: 0,
            duration_ticks: 960,
            key_group: 1,
            pinned: false,
        },
        LegatoNote {
            note_id: 2,
            channel: 0,
            pitch: 60,
            velocity: 100,
            start_tick: 480,
            duration_ticks: 480,
            key_group: 2,
            pinned: false,
        },
    ];
    let config = LegatoForceGapConfig {
        scope: OverlapScope::CustomKeyGroup,
        ..LegatoForceGapConfig::default_legato()
    };
    let plan = plan_legato_overlap_trim(&notes, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.notes[0].duration_ticks, 960);
        assert_eq!(p.notes[1].duration_ticks, 480);
        assert_eq!(p.summary.group_count, 2);
    }
}

#[test]
fn clip_end_tick_trims_final_note_only_when_exceeding_tail() {
    let notes = [note(1, 0, 60, 0, 600), note(2, 0, 60, 480, 960)];
    let config = LegatoForceGapConfig {
        clip_end_tick: Some(960),
        gap_mode: GapAlignmentMode::FixedTicks(20),
        ..LegatoForceGapConfig::default_legato()
    };
    let plan = plan_legato_overlap_trim(&notes, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.notes[0].duration_ticks, 460);
        assert_eq!(p.notes[1].duration_ticks, 480);
    }
}

#[test]
fn tolerance_preserves_near_aligned_notes() {
    let notes = [note(1, 0, 60, 0, 476), note(2, 0, 60, 480, 480)];
    let config = LegatoForceGapConfig {
        gap_mode: GapAlignmentMode::FixedTicks(0),
        tolerance_ticks: 5,
        ..LegatoForceGapConfig::default_legato()
    };
    let plan = plan_legato_overlap_trim(&notes, &config);
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.notes[0].duration_ticks, 476);
        assert_eq!(p.records[0].action, TrimActionKind::Preserved);
    }
}

#[test]
fn idempotence_and_determinism_hold() {
    let notes = [
        note(3, 0, 60, 960, 200),
        note(1, 0, 60, 0, 700),
        note(2, 0, 60, 480, 300),
    ];
    let config = LegatoForceGapConfig::strict_monophonic_gap(16);
    assert_eq!(verify_idempotence(&notes, &config), Ok(true));

    let p1 = plan_legato_overlap_trim(&notes, &config);
    let p2 = plan_legato_overlap_trim(&notes, &config);
    assert!(p1.is_ok() && p2.is_ok());
    if let (Ok(a), Ok(b)) = (p1, p2) {
        assert_eq!(a.summary.fingerprint_fnv64, b.summary.fingerprint_fnv64);
    }
}

#[test]
fn audit_detects_overlaps_and_gap_violations() {
    let notes = [
        note(1, 0, 60, 0, 520),
        note(2, 0, 60, 480, 200),
        note(3, 0, 60, 690, 200),
    ];
    let report = audit_group_overlaps(&notes, OverlapScope::SamePitchAndChannel, 20);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.overlap_count, 1);
        assert_eq!(r.gap_violation_count, 1);
        assert_eq!(r.violations.len(), 2);
    }
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let cfg = LegatoForceGapConfig::default_legato();
    let empty_err = plan_legato_overlap_trim(&[], &cfg);
    assert_eq!(empty_err, Err(LegatoTrimError::EmptyNoteBatch));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("空"));
    }

    let dup_notes = [note(1, 0, 60, 0, 100), note(1, 0, 62, 100, 100)];
    assert_eq!(
        plan_legato_overlap_trim(&dup_notes, &cfg),
        Err(LegatoTrimError::DuplicateNoteId { note_id: 1 })
    );

    let bad_ch = [note(5, 16, 60, 0, 100)];
    assert_eq!(
        plan_legato_overlap_trim(&bad_ch, &cfg),
        Err(LegatoTrimError::InvalidChannel {
            note_id: 5,
            channel: 16
        })
    );

    let bad_pitch = [note(6, 0, 128, 0, 100)];
    assert_eq!(
        plan_legato_overlap_trim(&bad_pitch, &cfg),
        Err(LegatoTrimError::InvalidPitch {
            note_id: 6,
            pitch: 128
        })
    );

    let zero_dur = [note(7, 0, 60, 0, 0)];
    assert_eq!(
        plan_legato_overlap_trim(&zero_dur, &cfg),
        Err(LegatoTrimError::ZeroDuration { note_id: 7 })
    );

    let from_legacy = LegatoNote::from_legacy_ppq(9, 0, 60, 90, 240, 120, 480, 0, false);
    assert!(from_legacy.is_ok());
    if let Ok(n) = from_legacy {
        assert_eq!(n.start_tick, 480);
        assert_eq!(n.duration_ticks, 240);
    }
}
