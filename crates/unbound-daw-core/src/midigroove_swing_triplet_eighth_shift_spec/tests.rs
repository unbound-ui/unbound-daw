use super::{
    OverlapClipPolicy, SwingGridDivision, SwingNote, SwingSpecConfig, SwingSpecError,
    apply_swing_and_validate, compute_offbeat_shift_ticks, compute_triplet_mapping, default_ppq,
    is_offbeat_position, legacy_ppq_to_standard_tick, normalize_swing_ratio_from_triplet_blend,
    validate_config,
};

fn sample_note(id: u64, pitch: u8, channel: u8, start_tick: u64, duration_ticks: u64) -> SwingNote {
    SwingNote {
        id,
        pitch,
        channel,
        start_tick,
        duration_ticks,
        velocity: 100,
    }
}

#[test]
fn default_ppq_matches_timebase_960() {
    assert_eq!(default_ppq(), 960);
}

#[test]
fn straight_eighth_produces_zero_shift() {
    let config = SwingSpecConfig {
        swing_ratio_bps: 5000,
        ..SwingSpecConfig::default()
    };
    let report = match compute_triplet_mapping(&config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report.straight_offbeat_tick, 480);
    assert_eq!(report.triplet_offbeat_tick, 640);
    assert_eq!(report.swung_offbeat_tick, 480);
    assert_eq!(report.shift_from_straight_ticks, 0);
    assert_eq!(report.distance_to_triplet_ticks, 160);
    assert!(!report.is_exact_triplet_feel);
    assert_eq!(report.triplet_blend_bps, 0);
    assert!(!report.exceeds_triplet_feel);
}

#[test]
fn triplet_ratio_maps_exactly_to_640_ticks() {
    let config = SwingSpecConfig {
        swing_ratio_bps: 6667,
        triplet_tolerance_ticks: 4,
        ..SwingSpecConfig::default()
    };
    let report = match compute_triplet_mapping(&config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report.straight_offbeat_tick, 480);
    assert_eq!(report.triplet_offbeat_tick, 640);
    assert_eq!(report.swung_offbeat_tick, 640);
    assert_eq!(report.shift_from_straight_ticks, 160);
    assert_eq!(report.distance_to_triplet_ticks, 0);
    assert!(report.is_exact_triplet_feel);
    assert_eq!(report.triplet_blend_bps, 10_000);
    assert!(!report.exceeds_triplet_feel);
}

#[test]
fn blend_helper_maps_endpoints_and_midpoint() {
    assert_eq!(normalize_swing_ratio_from_triplet_blend(0), 5000);
    assert_eq!(normalize_swing_ratio_from_triplet_blend(10_000), 6667);
    assert_eq!(normalize_swing_ratio_from_triplet_blend(5000), 5833);
}

#[test]
fn max_shift_caps_offbeat_shift() {
    let config = SwingSpecConfig {
        swing_ratio_bps: 7500,
        max_shift_ticks: 100,
        ..SwingSpecConfig::default()
    };
    let shift = match compute_offbeat_shift_ticks(&config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(shift, 100);
}

#[test]
fn config_validation_rejects_invalid_inputs_with_zh_messages() {
    let bad_ppq = SwingSpecConfig {
        ppq: 0,
        ..SwingSpecConfig::default()
    };
    let err = validate_config(&bad_ppq).err();
    assert!(matches!(err, Some(SwingSpecError::InvalidPpq { ppq: 0 })));

    let bad_ratio = SwingSpecConfig {
        swing_ratio_bps: 4999,
        ..SwingSpecConfig::default()
    };
    let ratio_err = validate_config(&bad_ratio).err();
    assert!(matches!(
        ratio_err,
        Some(SwingSpecError::SwingRatioOutOfRange {
            ratio_bps: 4999,
            ..
        })
    ));
    if let Some(msg) = ratio_err.map(|e| e.to_string()) {
        assert!(msg.contains("摇摆比例超出范围"));
    }

    let bad_div = SwingSpecConfig {
        ppq: 10,
        division: SwingGridDivision::Sixteenth,
        max_shift_ticks: 0,
        triplet_tolerance_ticks: 0,
        ..SwingSpecConfig::default()
    };
    assert!(matches!(
        validate_config(&bad_div),
        Err(SwingSpecError::InvalidDivisionStep { .. })
    ));
}

#[test]
fn legacy_ppq_conversion_scales_480_to_960() {
    let scaled = legacy_ppq_to_standard_tick(240, 480);
    assert_eq!(scaled, Ok(480));
    let triplet = legacy_ppq_to_standard_tick(320, 480);
    assert_eq!(triplet, Ok(640));
}

#[test]
fn offbeat_detection_respects_tolerance() {
    assert!(!is_offbeat_position(0, 960, 480, 8));
    assert!(is_offbeat_position(480, 960, 480, 8));
    assert!(is_offbeat_position(485, 960, 480, 8));
    assert!(!is_offbeat_position(495, 960, 480, 8));
    assert!(is_offbeat_position(1440, 960, 480, 8));
}

#[test]
fn truncate_previous_clips_overlap_created_by_swing() {
    let config = SwingSpecConfig {
        swing_ratio_bps: 6667,
        overlap_policy: OverlapClipPolicy::TruncatePrevious,
        ..SwingSpecConfig::default()
    };
    let notes = vec![
        sample_note(1, 60, 0, 480, 480),
        sample_note(2, 60, 0, 960, 240),
    ];
    let summary = match apply_swing_and_validate(&config, &notes) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(summary.total_notes, 2);
    assert_eq!(summary.shifted_offbeat_count, 1);
    assert_eq!(summary.clipped_note_count, 1);
    assert_eq!(summary.max_applied_shift_ticks, 160);
    assert_eq!(summary.notes[0].shifted_start_tick, 640);
    assert_eq!(summary.notes[0].effective_duration_ticks, 320);
    assert_eq!(summary.notes[0].clipped_by_ticks, 160);
    assert_eq!(summary.notes[1].shifted_start_tick, 960);
    assert_eq!(summary.notes_by_pitch.get(&60), Some(&2));
    assert!(summary.affected_channels.contains(&0));
}

#[test]
fn reject_overlap_reports_conflict_in_chinese() {
    let config = SwingSpecConfig {
        swing_ratio_bps: 6667,
        overlap_policy: OverlapClipPolicy::RejectOverlap,
        ..SwingSpecConfig::default()
    };
    let notes = vec![
        sample_note(10, 64, 1, 480, 480),
        sample_note(11, 64, 1, 960, 240),
    ];
    let err = apply_swing_and_validate(&config, &notes).err();
    assert!(matches!(
        err,
        Some(SwingSpecError::NoteOverlapConflict {
            first_id: 10,
            second_id: 11,
            pitch: 64,
            channel: 1,
            overlap_ticks: 160,
        })
    ));
    if let Some(msg) = err.map(|e| e.to_string()) {
        assert!(msg.contains("发生重叠"));
    }
}

#[test]
fn preserve_min_duration_errors_when_space_too_small() {
    let config = SwingSpecConfig {
        swing_ratio_bps: 6667,
        min_note_duration_ticks: 400,
        overlap_policy: OverlapClipPolicy::PreserveMinimumDuration,
        ..SwingSpecConfig::default()
    };
    let notes = vec![
        sample_note(1, 62, 0, 480, 480),
        sample_note(2, 62, 0, 960, 240),
    ];
    assert!(matches!(
        apply_swing_and_validate(&config, &notes),
        Err(SwingSpecError::MinDurationViolation {
            note_id: 1,
            required_ticks: 400,
            available_ticks: 320,
        })
    ));
}

#[test]
fn merge_same_pitch_combines_overlapping_notes() {
    let config = SwingSpecConfig {
        swing_ratio_bps: 6667,
        overlap_policy: OverlapClipPolicy::MergeSamePitch,
        ..SwingSpecConfig::default()
    };
    let notes = vec![
        sample_note(1, 67, 0, 480, 480),
        sample_note(2, 67, 0, 960, 240),
    ];
    let summary = match apply_swing_and_validate(&config, &notes) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(summary.total_notes, 1);
    assert_eq!(summary.merged_note_count, 1);
    assert_eq!(summary.notes[0].shifted_start_tick, 640);
    assert_eq!(summary.notes[0].effective_duration_ticks, 560);
    assert_eq!(summary.notes[0].merged_count, 1);
}

#[test]
fn duplicate_id_and_invalid_note_fields_are_rejected() {
    let config = SwingSpecConfig::default();
    let dup = vec![
        sample_note(7, 60, 0, 0, 120),
        sample_note(7, 62, 0, 480, 120),
    ];
    assert!(matches!(
        apply_swing_and_validate(&config, &dup),
        Err(SwingSpecError::DuplicateNoteId { note_id: 7 })
    ));

    let bad_pitch = vec![sample_note(8, 128, 0, 0, 120)];
    assert!(matches!(
        apply_swing_and_validate(&config, &bad_pitch),
        Err(SwingSpecError::InvalidPitch {
            note_id: 8,
            pitch: 128
        })
    ));

    let bad_channel = vec![sample_note(9, 60, 16, 0, 120)];
    assert!(matches!(
        apply_swing_and_validate(&config, &bad_channel),
        Err(SwingSpecError::InvalidChannel {
            note_id: 9,
            channel: 16
        })
    ));
}
