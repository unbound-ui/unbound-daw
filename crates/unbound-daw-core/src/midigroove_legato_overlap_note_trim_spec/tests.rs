use super::*;

fn note(id: u64, start: u64, dur: u64, pitch: u8) -> MidiNoteEvent {
    MidiNoteEvent::new(id, start, dur, pitch, 100, 0)
}

fn note_ch(id: u64, start: u64, dur: u64, pitch: u8, vel: u8, ch: u8) -> MidiNoteEvent {
    MidiNoteEvent::new(id, start, dur, pitch, vel, ch)
}

fn err_str(e: LegatoTrimError) -> String {
    format!("意外失败：{e}")
}

#[test]
fn test_public_default_accessors_match_ppq_960_spec() {
    assert_eq!(timebase_ppq(), 960);
    assert_eq!(default_min_note_duration_ticks(), 15);
    assert_eq!(default_min_gap_ticks(), 5);
    assert_eq!(default_chord_onset_window_ticks(), 30);
    assert_eq!(default_micro_overlap_ticks(), 12);
    assert_eq!(default_max_legato_gap_ticks(), 3840);
    assert_eq!(default_max_history(), 64);
}

#[test]
fn test_monophonic_legato_extends_short_notes_and_respects_min_gap() -> Result<(), String> {
    let notes = vec![
        note(1, 0, 200, 60),
        note(2, 480, 240, 62),
        note(3, 960, 300, 64),
    ];
    let plan = quick_force_legato_monophonic(&notes, 5, Some(3840)).map_err(err_str)?;
    assert!(plan.invariants.passed);
    assert_eq!(plan.resulting_notes.len(), 3);
    assert_eq!(plan.resulting_notes[0].duration_ticks, 475);
    assert_eq!(plan.resulting_notes[1].duration_ticks, 475);
    assert_eq!(plan.resulting_notes[2].duration_ticks, 300);
    assert_eq!(plan.summary.extended_notes, 2);
    assert_eq!(plan.summary.total_ticks_extended, (475 - 200) + (475 - 240));
    Ok(())
}

#[test]
fn test_monophonic_legato_respects_max_gap_over_long_rest() -> Result<(), String> {
    let notes = vec![note(1, 0, 240, 60), note(2, 4800, 240, 64)];
    let plan = quick_force_legato_monophonic(&notes, 5, Some(1920)).map_err(err_str)?;
    assert_eq!(plan.resulting_notes[0].duration_ticks, 240);
    assert_eq!(plan.summary.extended_notes, 0);
    Ok(())
}

#[test]
fn test_monophonic_legato_trims_overlapping_different_pitch_tail() -> Result<(), String> {
    let notes = vec![note(1, 0, 600, 60), note(2, 480, 300, 64)];
    let plan = quick_force_legato_monophonic(&notes, 10, Some(3840)).map_err(err_str)?;
    assert!(plan.invariants.passed);
    assert_eq!(plan.resulting_notes[0].duration_ticks, 470);
    let rec = plan
        .edits
        .get(&1)
        .ok_or_else(|| String::from("缺少音符 1 编辑记录"))?;
    assert!(rec.reasons.contains(&NoteEditReason::MonophonicTailTrimmed));
    assert!(rec.was_modified());
    Ok(())
}

#[test]
fn test_polyphonic_chord_aware_prevents_intra_chord_truncation() -> Result<(), String> {
    let notes = vec![
        note(1, 0, 300, 60),
        note(2, 12, 280, 64),
        note(3, 25, 290, 67),
        note(4, 960, 400, 65),
        note(5, 975, 380, 69),
    ];
    let plan = quick_polyphonic_chord_legato(&notes, 30, 5).map_err(err_str)?;
    assert!(plan.invariants.passed);
    assert_eq!(plan.clusters.len(), 2);
    assert_eq!(plan.summary.multi_note_chords_detected, 2);
    assert_eq!(plan.resulting_notes[0].end_tick_saturating(), 955);
    assert_eq!(plan.resulting_notes[1].end_tick_saturating(), 955);
    assert_eq!(plan.resulting_notes[2].end_tick_saturating(), 955);
    Ok(())
}

#[test]
fn test_chord_cluster_anchor_modes_earliest_latest_median() -> Result<(), String> {
    let notes = vec![
        note(1, 100, 200, 60),
        note(2, 110, 200, 64),
        note(3, 126, 200, 67),
    ];
    let c_early = detect_chord_clusters(
        &notes,
        ChannelGroupingMode::PerChannel,
        30,
        ChordClusterAnchor::EarliestOnset,
    )
    .map_err(err_str)?;
    let c_late = detect_chord_clusters(
        &notes,
        ChannelGroupingMode::PerChannel,
        30,
        ChordClusterAnchor::LatestOnset,
    )
    .map_err(err_str)?;
    let c_med = detect_chord_clusters(
        &notes,
        ChannelGroupingMode::PerChannel,
        30,
        ChordClusterAnchor::MedianOnset,
    )
    .map_err(err_str)?;
    assert_eq!(c_early[0].anchor_tick, 100);
    assert_eq!(c_late[0].anchor_tick, 126);
    assert_eq!(c_med[0].anchor_tick, 110);
    assert_eq!(c_early[0].span_ticks, 26);
    assert!(c_early[0].is_chord());
    Ok(())
}

#[test]
fn test_same_pitch_overlap_shorten_first_prevents_stuck_note() -> Result<(), String> {
    let notes = vec![
        note(1, 0, 600, 60),
        note(2, 480, 480, 60),
        note(3, 960, 480, 60),
    ];
    let plan =
        quick_same_pitch_overlap_cleanup(&notes, 5, SamePitchTrimPolicy::KeepEarlierShortenFirst)
            .map_err(err_str)?;
    assert!(plan.invariants.passed);
    assert_eq!(plan.resulting_notes[0].end_tick_saturating(), 475);
    assert_eq!(plan.resulting_notes[1].end_tick_saturating(), 955);
    assert_eq!(plan.resulting_notes[2].end_tick_saturating(), 1440);
    assert_eq!(plan.summary.same_pitch_overlaps_resolved, 1);
    Ok(())
}

#[test]
fn test_same_pitch_overlap_trim_later_start_and_velocity_and_longer_policies() -> Result<(), String>
{
    let notes_later = vec![note(1, 0, 500, 60), note(2, 400, 400, 60)];
    let p_later =
        quick_same_pitch_overlap_cleanup(&notes_later, 10, SamePitchTrimPolicy::TrimLaterStart)
            .map_err(err_str)?;
    assert!(p_later.invariants.passed);
    assert_eq!(p_later.resulting_notes[0].duration_ticks, 500);
    assert_eq!(p_later.resulting_notes[1].start_tick, 510);
    assert_eq!(p_later.resulting_notes[1].duration_ticks, 290);

    let notes_vel = vec![
        note_ch(1, 0, 500, 60, 115, 0),
        note_ch(2, 400, 400, 60, 70, 0),
    ];
    let p_vel =
        quick_same_pitch_overlap_cleanup(&notes_vel, 5, SamePitchTrimPolicy::KeepHigherVelocity)
            .map_err(err_str)?;
    assert!(p_vel.invariants.passed);
    assert_eq!(p_vel.resulting_notes[0].duration_ticks, 500);
    assert_eq!(p_vel.resulting_notes[1].start_tick, 505);

    let notes_long = vec![note(1, 0, 300, 60), note(2, 200, 600, 60)];
    let p_long =
        quick_same_pitch_overlap_cleanup(&notes_long, 5, SamePitchTrimPolicy::KeepLongerNote)
            .map_err(err_str)?;
    assert!(p_long.invariants.passed);
    assert_eq!(p_long.resulting_notes[0].duration_ticks, 195);
    assert_eq!(p_long.resulting_notes[1].start_tick, 200);
    Ok(())
}

#[test]
fn test_same_pitch_overlap_reject_policy_returns_chinese_error() {
    let notes = vec![note(1, 0, 500, 60), note(2, 300, 400, 60)];
    let res = quick_same_pitch_overlap_cleanup(&notes, 5, SamePitchTrimPolicy::RejectOnOverlap);
    assert!(matches!(
        res,
        Err(LegatoTrimError::SamePitchCollisionUnresolved(1, 2, 60, 0))
    ));
    if let Err(err) = res {
        assert!(format!("{err}").contains("同音高重叠"));
    }
}

#[test]
fn test_micro_overlap_portamento_triggers_within_semitone_limit_and_blocks_same_pitch()
-> Result<(), String> {
    let notes = vec![
        note(1, 0, 300, 60),
        note(2, 480, 300, 67),
        note(3, 960, 300, 67),
        note(4, 1440, 300, 84),
    ];
    let plan = quick_portamento_micro_overlap_legato(&notes, 12, 12).map_err(err_str)?;
    assert!(plan.invariants.passed);
    assert_eq!(plan.resulting_notes[0].end_tick_saturating(), 492);
    assert_eq!(plan.resulting_notes[1].end_tick_saturating(), 955);
    assert_eq!(plan.resulting_notes[2].end_tick_saturating(), 1435);
    assert_eq!(plan.summary.micro_overlap_glides_triggered, 1);
    let rec0 = plan
        .edits
        .get(&1)
        .ok_or_else(|| String::from("缺少音符 1 记录"))?;
    assert_eq!(rec0.micro_overlap_applied_ticks, 12);
    assert!(
        rec0.reasons
            .contains(&NoteEditReason::LegatoExtendedWithMicroOverlap)
    );
    Ok(())
}

#[test]
fn test_micro_overlap_direction_modes() {
    assert!(MicroOverlapMode::AscendingOnly(5).permits_transition(60, 65, true));
    assert!(!MicroOverlapMode::AscendingOnly(5).permits_transition(65, 60, true));
    assert!(MicroOverlapMode::DescendingOnly(5).permits_transition(65, 60, true));
    assert!(!MicroOverlapMode::DescendingOnly(5).permits_transition(60, 65, true));
    assert!(!MicroOverlapMode::AllNonSamePitch.permits_transition(60, 60, true));
    assert!(!MicroOverlapMode::Disabled.permits_transition(60, 62, true));
}

#[test]
fn test_min_duration_guard_drop_too_short_and_fail_on_collapse() -> Result<(), String> {
    let notes = vec![note(1, 0, 200, 60), note(2, 10, 400, 60)];
    let mut cfg_drop = LegatoOverlapConfig::from_preset(LegatoTrimPreset::SamePitchCleanupOnly);
    cfg_drop.min_note_duration_ticks = 20;
    cfg_drop.min_gap_ticks = 5;
    cfg_drop.min_duration_policy = MinDurationGuardPolicy::DropTooShort;
    let plan_drop = plan_legato_and_overlap_trim(&notes, &cfg_drop).map_err(err_str)?;
    assert!(plan_drop.invariants.passed);
    assert_eq!(plan_drop.summary.dropped_notes, 1);
    assert_eq!(plan_drop.resulting_notes.len(), 1);
    assert_eq!(plan_drop.resulting_notes[0].note_id, 2);

    let mut cfg_fail = cfg_drop;
    cfg_fail.min_duration_policy = MinDurationGuardPolicy::FailOnCollapse;
    let err = plan_legato_and_overlap_trim(&notes, &cfg_fail);
    assert!(matches!(
        err,
        Err(LegatoTrimError::DurationCollapseRejected(1, _, _))
    ));
    Ok(())
}

#[test]
fn test_clip_boundary_clamp_and_extend_last_note() -> Result<(), String> {
    let notes = vec![note(1, 0, 200, 60), note(2, 480, 200, 64)];
    let mut cfg = LegatoOverlapConfig::from_preset(LegatoTrimPreset::StrictMonophonicLead);
    cfg.clip_boundary = ClipBoundaryPolicy::ExtendLastNoteToClipEnd(1920);
    let plan = plan_legato_and_overlap_trim(&notes, &cfg).map_err(err_str)?;
    assert!(plan.invariants.passed);
    assert_eq!(plan.resulting_notes[1].end_tick_saturating(), 1920);

    let long_notes = vec![note(1, 1500, 800, 60)];
    let mut cfg_clamp = LegatoOverlapConfig::from_preset(LegatoTrimPreset::SamePitchCleanupOnly);
    cfg_clamp.clip_boundary = ClipBoundaryPolicy::ClampToClipEnd(1920);
    let plan_clamp = plan_legato_and_overlap_trim(&long_notes, &cfg_clamp).map_err(err_str)?;
    assert!(plan_clamp.invariants.passed);
    assert_eq!(plan_clamp.resulting_notes[0].end_tick_saturating(), 1920);
    assert_eq!(plan_clamp.summary.clip_boundary_clamps, 1);
    Ok(())
}

#[test]
fn test_channel_grouping_per_channel_vs_merge_all_and_per_voice_lane() -> Result<(), String> {
    let notes = vec![
        note_ch(1, 0, 600, 60, 100, 0).with_voice_lane(0),
        note_ch(2, 480, 480, 60, 100, 1).with_voice_lane(0),
    ];
    let mut cfg_per_ch = LegatoOverlapConfig::from_preset(LegatoTrimPreset::SamePitchCleanupOnly);
    cfg_per_ch.channel_grouping = ChannelGroupingMode::PerChannel;
    let plan_per_ch = plan_legato_and_overlap_trim(&notes, &cfg_per_ch).map_err(err_str)?;
    assert_eq!(plan_per_ch.resulting_notes[0].duration_ticks, 600);

    let mut cfg_merge = cfg_per_ch;
    cfg_merge.channel_grouping = ChannelGroupingMode::MergeAllChannels;
    let plan_merge = plan_legato_and_overlap_trim(&notes, &cfg_merge).map_err(err_str)?;
    assert_eq!(plan_merge.resulting_notes[0].end_tick_saturating(), 475);

    let lane_notes = vec![
        note(1, 0, 200, 60).with_voice_lane(0),
        note(2, 240, 200, 67).with_voice_lane(1),
        note(3, 960, 200, 62).with_voice_lane(0),
    ];
    let cfg_strings = LegatoOverlapConfig::from_preset(LegatoTrimPreset::OrchestralStringsLegato);
    let plan_strings = plan_legato_and_overlap_trim(&lane_notes, &cfg_strings).map_err(err_str)?;
    assert!(plan_strings.invariants.passed);
    assert_eq!(plan_strings.resulting_notes[0].end_tick_saturating(), 970);
    assert_eq!(plan_strings.resulting_notes[1].duration_ticks, 200);
    Ok(())
}

#[test]
fn test_scope_filter_leaves_unselected_notes_untouched() -> Result<(), String> {
    let notes = vec![
        note(1, 0, 200, 60).with_selected(false),
        note(2, 480, 200, 62).with_selected(true),
        note(3, 960, 200, 64).with_selected(true),
    ];
    let mut cfg = LegatoOverlapConfig::from_preset(LegatoTrimPreset::StrictMonophonicLead);
    cfg.scope = NoteScopeFilter::selected_only();
    let plan = plan_legato_and_overlap_trim(&notes, &cfg).map_err(err_str)?;
    assert_eq!(plan.summary.in_scope_notes, 2);
    assert_eq!(plan.resulting_notes[0].duration_ticks, 200);
    assert_eq!(plan.resulting_notes[1].duration_ticks, 475);
    let rec0 = plan
        .edits
        .get(&1)
        .ok_or_else(|| String::from("缺少音符 1 记录"))?;
    assert!(rec0.reasons.contains(&NoteEditReason::SkippedOutOfScope));
    Ok(())
}

#[test]
fn test_session_commit_undo_redo_and_presets_metadata() -> Result<(), String> {
    let notes = vec![note(1, 0, 200, 60), note(2, 480, 200, 64)];
    let cfg = LegatoOverlapConfig::from_preset(LegatoTrimPreset::StrictMonophonicLead);
    let mut session = LegatoOverlapSession::new(notes, cfg).map_err(err_str)?;
    assert_eq!(session.revision(), 0);
    assert!(!session.can_undo());
    assert!(!session.can_redo());

    let preview = session.preview_plan().map_err(err_str)?;
    assert!(
        preview
            .format_summary_zh()
            .contains("连奏与重叠裁切规划完成")
    );
    assert_eq!(session.notes()[0].duration_ticks, 200);

    let committed = session.commit_plan().map_err(err_str)?;
    assert_eq!(committed.resulting_notes[0].duration_ticks, 475);
    assert_eq!(session.revision(), 1);
    assert_eq!(session.notes()[0].duration_ticks, 475);
    assert!(session.can_undo());

    assert_eq!(session.undo().map_err(err_str)?, 0);
    assert_eq!(session.notes()[0].duration_ticks, 200);
    assert!(session.can_redo());

    assert_eq!(session.redo().map_err(err_str)?, 1);
    assert_eq!(session.notes()[0].duration_ticks, 475);

    let presets = [
        LegatoTrimPreset::StrictMonophonicLead,
        LegatoTrimPreset::PolyphonicPianoChordSafe,
        LegatoTrimPreset::SynthPortamentoGlide,
        LegatoTrimPreset::SamePitchCleanupOnly,
        LegatoTrimPreset::StaccatoGapGuard,
        LegatoTrimPreset::OrchestralStringsLegato,
    ];
    for preset in presets {
        assert!(!preset.display_name_zh().is_empty());
        assert!(!preset.summary_zh().is_empty());
        assert!(LegatoOverlapConfig::from_preset(preset).validate().is_ok());
    }
    Ok(())
}

#[test]
fn test_validation_rejects_invalid_inputs_with_chinese_errors() {
    assert!(matches!(
        validate_note_stream(&[]),
        Err(LegatoTrimError::EmptyNoteBatch)
    ));
    assert!(matches!(
        validate_note_stream(&[note(7, 0, 100, 60), note(7, 200, 100, 62)]),
        Err(LegatoTrimError::DuplicateNoteId(7))
    ));
    assert!(matches!(
        validate_note_stream(&[note(1, 0, 100, 128)]),
        Err(LegatoTrimError::InvalidNotePitch(1, 128))
    ));
    assert!(matches!(
        validate_note_stream(&[note_ch(1, 0, 100, 60, 100, 16)]),
        Err(LegatoTrimError::InvalidNoteChannel(1, 16))
    ));
    assert!(matches!(
        validate_note_stream(&[note_ch(1, 0, 100, 60, 0, 0)]),
        Err(LegatoTrimError::InvalidNoteVelocity(1, 0))
    ));
    assert!(matches!(
        validate_note_stream(&[note(1, 0, 0, 60)]),
        Err(LegatoTrimError::ZeroDurationNote(1))
    ));
    assert!(matches!(
        validate_note_stream(&[note(1, u64::MAX - 5, 10, 60)]),
        Err(LegatoTrimError::NoteTickOverflow(1, _, _))
    ));

    let mut bad_cfg = LegatoOverlapConfig::default();
    bad_cfg.min_note_duration_ticks = 0;
    assert!(matches!(
        bad_cfg.validate(),
        Err(LegatoTrimError::InvalidMinDuration(0))
    ));

    let mut conflict_cfg = LegatoOverlapConfig::from_preset(LegatoTrimPreset::SynthPortamentoGlide);
    conflict_cfg.forbid_same_pitch_micro_overlap = false;
    conflict_cfg.min_gap_ticks = 5;
    conflict_cfg.micro_overlap_ticks = 12;
    assert!(matches!(
        conflict_cfg.validate(),
        Err(LegatoTrimError::ConflictingGapAndMicroOverlap(5, 12))
    ));
}

#[test]
fn test_deterministic_planning_identical_across_shuffled_input_orders() -> Result<(), String> {
    let forward = vec![
        note(1, 0, 200, 60),
        note(2, 15, 220, 64),
        note(3, 480, 600, 60),
        note(4, 960, 300, 60),
        note(5, 970, 300, 67),
    ];
    let reversed: Vec<MidiNoteEvent> = forward.iter().rev().cloned().collect();
    let cfg = LegatoOverlapConfig::from_preset(LegatoTrimPreset::PolyphonicPianoChordSafe);

    let p1 = plan_legato_and_overlap_trim(&forward, &cfg).map_err(err_str)?;
    let p2 = plan_legato_and_overlap_trim(&reversed, &cfg).map_err(err_str)?;
    assert_eq!(p1.resulting_notes, p2.resulting_notes);
    assert_eq!(p1.summary, p2.summary);
    assert_eq!(p1.clusters, p2.clusters);
    assert!(p1.invariants.passed);
    Ok(())
}
