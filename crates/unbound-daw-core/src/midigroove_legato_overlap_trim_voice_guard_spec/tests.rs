use super::*;

fn make_note(
    id: u64,
    channel: u8,
    pitch: u8,
    velocity: u8,
    start_tick: u64,
    duration_ticks: u64,
) -> MidiNote {
    MidiNote {
        id,
        channel,
        pitch,
        velocity,
        start_tick,
        duration_ticks,
        release_velocity: 64,
    }
}

#[test]
fn strict_trim_extends_gap_and_trims_overlap() {
    let notes = vec![
        make_note(1, 0, 60, 100, 0, 50),
        make_note(2, 0, 60, 105, 100, 80),
        make_note(3, 0, 60, 95, 140, 60),
    ];
    let policy = LegatoPolicy {
        mode: LegatoMode::StrictTrim,
        scope: OverlapScope::SamePitchPerChannel,
        legato_gap_ticks: 2,
        min_duration_ticks: 10,
        ..LegatoPolicy::default()
    };

    let report = match apply_legato_overlap_trim(&notes, &policy) {
        Ok(value) => value,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    assert_eq!(report.notes.len(), 3);
    assert_eq!(report.notes[0].duration_ticks, 98);
    assert_eq!(report.notes[1].duration_ticks, 38);
    assert_eq!(report.notes[2].duration_ticks, 60);
    assert_eq!(report.extended_count, 1);
    assert_eq!(report.trimmed_count, 1);
    assert_eq!(report.remaining_overlap_count, 0);
    assert_eq!(report.channel_pitch_counts.get(&(0, 60)), Some(&3));
}

#[test]
fn max_extension_caps_legato_bridge() {
    let notes = vec![
        make_note(1, 0, 64, 90, 0, 40),
        make_note(2, 0, 64, 90, 200, 50),
    ];
    let policy = LegatoPolicy {
        mode: LegatoMode::StrictTrim,
        legato_gap_ticks: 4,
        max_extension_ticks: Some(30),
        ..LegatoPolicy::default()
    };

    let report = match apply_legato_overlap_trim(&notes, &policy) {
        Ok(value) => value,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    assert_eq!(report.notes[0].duration_ticks, 70);
    assert_eq!(report.extended_count, 1);
    assert_eq!(report.trimmed_count, 0);
}

#[test]
fn overlap_trim_only_never_extends() {
    let notes = vec![
        make_note(1, 1, 67, 80, 0, 40),
        make_note(2, 1, 67, 80, 120, 60),
        make_note(3, 1, 67, 80, 150, 40),
    ];
    let policy = LegatoPolicy {
        mode: LegatoMode::OverlapTrimOnly,
        legato_gap_ticks: 5,
        ..LegatoPolicy::default()
    };

    let report = match apply_legato_overlap_trim(&notes, &policy) {
        Ok(value) => value,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    assert_eq!(report.notes[0].duration_ticks, 40);
    assert_eq!(report.notes[1].duration_ticks, 25);
    assert_eq!(report.extended_count, 0);
    assert_eq!(report.trimmed_count, 1);
    assert_eq!(report.remaining_overlap_count, 0);
}

#[test]
fn preserve_existing_keeps_overlap_but_extends_gap() {
    let notes = vec![
        make_note(1, 0, 60, 100, 0, 40),
        make_note(2, 0, 60, 100, 100, 80),
        make_note(3, 0, 60, 100, 150, 40),
    ];
    let policy = LegatoPolicy {
        mode: LegatoMode::PreserveExisting,
        legato_gap_ticks: 2,
        ..LegatoPolicy::default()
    };

    let report = match apply_legato_overlap_trim(&notes, &policy) {
        Ok(value) => value,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    assert_eq!(report.notes[0].duration_ticks, 98);
    assert_eq!(report.notes[1].duration_ticks, 80);
    assert_eq!(report.extended_count, 1);
    assert_eq!(report.trimmed_count, 0);
    assert_eq!(report.remaining_overlap_count, 1);
}

#[test]
fn monophonic_scope_trims_different_pitches_on_same_channel() {
    let notes = vec![
        make_note(1, 2, 60, 100, 0, 120),
        make_note(2, 2, 64, 100, 80, 60),
        make_note(3, 3, 60, 100, 20, 100),
    ];
    let policy = LegatoPolicy {
        mode: LegatoMode::StrictTrim,
        scope: OverlapScope::MonophonicPerChannel,
        legato_gap_ticks: 2,
        ..LegatoPolicy::default()
    };

    let report = match apply_legato_overlap_trim(&notes, &policy) {
        Ok(value) => value,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    let first = report.notes.iter().find(|item| item.id == 1);
    let third = report.notes.iter().find(|item| item.id == 3);
    assert_eq!(first.map(|item| item.duration_ticks), Some(78));
    assert_eq!(third.map(|item| item.duration_ticks), Some(100));
    assert_eq!(report.remaining_overlap_count, 0);
}

#[test]
fn global_same_pitch_trims_across_channels() {
    let notes = vec![
        make_note(1, 0, 62, 100, 0, 100),
        make_note(2, 5, 62, 100, 60, 40),
    ];
    let policy = LegatoPolicy {
        mode: LegatoMode::StrictTrim,
        scope: OverlapScope::GlobalSamePitch,
        legato_gap_ticks: 4,
        ..LegatoPolicy::default()
    };

    let report = match apply_legato_overlap_trim(&notes, &policy) {
        Ok(value) => value,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    assert_eq!(report.notes[0].duration_ticks, 56);
    assert_eq!(report.remaining_overlap_count, 0);
}

#[test]
fn dedupe_identical_starts_keeps_highest_velocity() {
    let notes = vec![
        make_note(1, 0, 60, 70, 100, 40),
        make_note(2, 0, 60, 118, 100, 50),
        make_note(3, 0, 60, 90, 100, 60),
    ];
    let policy = LegatoPolicy::default();

    let report = match apply_legato_overlap_trim(&notes, &policy) {
        Ok(value) => value,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    assert_eq!(report.notes.len(), 1);
    assert_eq!(report.notes[0].id, 2);
    assert_eq!(report.dropped_duplicate_count, 2);
    assert_eq!(report.remaining_overlap_count, 0);
}

#[test]
fn drop_or_clamp_swallowed_notes() {
    let notes = vec![
        make_note(1, 0, 60, 100, 0, 80),
        make_note(2, 0, 60, 100, 6, 40),
    ];
    let drop_policy = LegatoPolicy {
        mode: LegatoMode::StrictTrim,
        legato_gap_ticks: 2,
        min_duration_ticks: 10,
        drop_swallowed_notes: true,
        ..LegatoPolicy::default()
    };
    let drop_report = match apply_legato_overlap_trim(&notes, &drop_policy) {
        Ok(value) => value,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(drop_report.notes.len(), 1);
    assert_eq!(drop_report.notes[0].id, 2);
    assert_eq!(drop_report.dropped_swallowed_count, 1);

    let clamp_policy = LegatoPolicy {
        drop_swallowed_notes: false,
        ..drop_policy
    };
    let clamp_report = match apply_legato_overlap_trim(&notes, &clamp_policy) {
        Ok(value) => value,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(clamp_report.notes.len(), 2);
    assert_eq!(clamp_report.notes[0].duration_ticks, 10);
    assert_eq!(clamp_report.clamped_count, 1);
    assert_eq!(clamp_report.remaining_overlap_count, 1);
}

#[test]
fn channel_filter_leaves_other_channels_untouched() {
    let mut filter = BTreeSet::new();
    filter.insert(0);
    let notes = vec![
        make_note(1, 0, 60, 100, 0, 100),
        make_note(2, 0, 60, 100, 50, 40),
        make_note(3, 1, 60, 100, 0, 100),
        make_note(4, 1, 60, 100, 50, 40),
    ];
    let policy = LegatoPolicy {
        mode: LegatoMode::StrictTrim,
        legato_gap_ticks: 1,
        channel_filter: Some(filter),
        ..LegatoPolicy::default()
    };

    let report = match apply_legato_overlap_trim(&notes, &policy) {
        Ok(value) => value,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    let ch0 = report.notes.iter().find(|item| item.id == 1);
    let ch1 = report.notes.iter().find(|item| item.id == 3);
    assert_eq!(ch0.map(|item| item.duration_ticks), Some(49));
    assert_eq!(ch1.map(|item| item.duration_ticks), Some(100));
    assert_eq!(report.remaining_overlap_count, 1);
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let bad_channel = vec![make_note(1, 16, 60, 100, 0, 10)];
    assert!(matches!(
        validate_notes(&bad_channel),
        Err(VoiceGuardError::InvalidChannel {
            note_id: 1,
            channel: 16
        })
    ));
    let bad_pitch = vec![make_note(2, 0, 128, 100, 0, 10)];
    assert!(matches!(
        validate_notes(&bad_pitch),
        Err(VoiceGuardError::InvalidPitch {
            note_id: 2,
            pitch: 128
        })
    ));
    let zero_vel = vec![make_note(3, 0, 60, 0, 0, 10)];
    assert!(matches!(
        validate_notes(&zero_vel),
        Err(VoiceGuardError::InvalidVelocity {
            note_id: 3,
            velocity: 0
        })
    ));
    let zero_dur = vec![make_note(4, 0, 60, 100, 0, 0)];
    assert!(matches!(
        validate_notes(&zero_dur),
        Err(VoiceGuardError::ZeroDuration { note_id: 4 })
    ));
    let dup_id = vec![
        make_note(5, 0, 60, 100, 0, 10),
        make_note(5, 0, 62, 100, 20, 10),
    ];
    assert!(matches!(
        validate_notes(&dup_id),
        Err(VoiceGuardError::DuplicateNoteId { note_id: 5 })
    ));
    let overflow = vec![make_note(6, 0, 60, 100, u64::MAX - 5, 10)];
    assert!(matches!(
        validate_notes(&overflow),
        Err(VoiceGuardError::TickOverflow { note_id: 6, .. })
    ));

    let bad_policy = LegatoPolicy {
        min_duration_ticks: 0,
        ..LegatoPolicy::default()
    };
    let err_text = match validate_policy(&bad_policy) {
        Ok(()) => String::new(),
        Err(err) => err.to_string(),
    };
    assert!(err_text.contains("最小时值配置无效"));

    let zero_ext = LegatoPolicy {
        max_extension_ticks: Some(0),
        ..LegatoPolicy::default()
    };
    assert_eq!(
        validate_policy(&zero_ext),
        Err(VoiceGuardError::MaxExtensionZero)
    );
}

#[test]
fn clean_check_and_summary_reflect_resolution() {
    let notes = vec![
        make_note(1, 0, 60, 100, 0, 100),
        make_note(2, 0, 60, 100, 60, 40),
    ];
    assert_eq!(
        is_voice_guard_clean(&notes, OverlapScope::SamePitchPerChannel, 1),
        Ok(false)
    );
    let policy = LegatoPolicy::default();
    let report = match apply_legato_overlap_trim(&notes, &policy) {
        Ok(value) => value,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    let summary = summarize_report(notes.len(), &report);
    assert_eq!(summary.total_input_notes, 2);
    assert_eq!(summary.total_output_notes, 2);
    assert_eq!(summary.total_conflicts_resolved, 1);
    assert_eq!(summary.total_remaining_conflicts, 0);
    assert_eq!(
        is_voice_guard_clean(&report.notes, OverlapScope::SamePitchPerChannel, 1),
        Ok(true)
    );
}
