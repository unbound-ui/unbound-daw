use super::*;

fn sample_progression() -> Result<ChordTrackSnapshot, ChordScaleSnapError> {
    let seg1 = ChordTrackSegment::from_quality(
        1,
        0,
        PPQ * 4,
        0,
        0,
        ChordQuality::Major7,
        ScaleKind::Major,
    )?;
    let seg2 = ChordTrackSegment::from_quality(
        2,
        PPQ * 4,
        PPQ * 8,
        2,
        2,
        ChordQuality::Minor7,
        ScaleKind::Dorian,
    )?;
    let seg3 = ChordTrackSegment::from_quality(
        3,
        PPQ * 8,
        PPQ * 12,
        7,
        7,
        ChordQuality::Dominant7,
        ScaleKind::Mixolydian,
    )?;
    let seg4 = ChordTrackSegment::from_quality(
        4,
        PPQ * 12,
        PPQ * 16,
        9,
        9,
        ChordQuality::Minor7,
        ScaleKind::PentatonicMinor,
    )?;
    ChordTrackSnapshot::build(
        PPQ,
        vec![seg3, seg1, seg4, seg2],
        SegmentOverlapPolicy::Reject,
    )
}

#[test]
fn scale_masks_match_theory_definitions() {
    let c_major = ScaleKind::Major.pitch_classes(0);
    assert_eq!(c_major, BTreeSet::from([0, 2, 4, 5, 7, 9, 11]));

    let a_minor = ScaleKind::NaturalMinor.pitch_classes(9);
    assert_eq!(a_minor, BTreeSet::from([0, 2, 4, 5, 7, 9, 11]));

    let d_dorian = ScaleKind::Dorian.pitch_classes(2);
    assert_eq!(d_dorian, BTreeSet::from([0, 2, 4, 5, 7, 9, 11]));

    let c_penta_major = ScaleKind::PentatonicMajor.pitch_classes(0);
    assert_eq!(c_penta_major, BTreeSet::from([0, 2, 4, 7, 9]));

    let a_penta_minor = ScaleKind::PentatonicMinor.pitch_classes(9);
    assert_eq!(a_penta_minor, BTreeSet::from([0, 2, 4, 7, 9]));

    let custom = ScaleKind::custom(0b0000_0001_0000);
    assert_eq!(custom.bitmask(), 0b0000_0001_0001);
}

#[test]
fn normalize_legacy_ppq_480_to_960() -> Result<(), ChordScaleSnapError> {
    assert_eq!(normalize_legacy_tick(480, 480)?, 960);
    assert_eq!(normalize_legacy_tick(-240, 480)?, -480);
    assert_eq!(normalize_legacy_tick(0, 960)?, 0);
    assert!(matches!(
        normalize_legacy_tick(100, 0),
        Err(ChordScaleSnapError::UnsupportedSourcePpq { actual: 0 })
    ));
    Ok(())
}

#[test]
fn snapshot_orders_segments_and_binary_searches() -> Result<(), ChordScaleSnapError> {
    let snapshot = sample_progression()?;
    assert_eq!(snapshot.segments.len(), 4);
    assert_eq!(snapshot.total_ticks(), PPQ * 16);
    assert_eq!(
        snapshot.lookup_active_segment(0).map(|s| s.segment_id),
        Some(1)
    );
    assert_eq!(
        snapshot
            .lookup_active_segment(PPQ * 4 - 1)
            .map(|s| s.segment_id),
        Some(1)
    );
    assert_eq!(
        snapshot
            .lookup_active_segment(PPQ * 4)
            .map(|s| s.segment_id),
        Some(2)
    );
    assert_eq!(
        snapshot
            .lookup_active_segment(PPQ * 15 + 500)
            .map(|s| s.segment_id),
        Some(4)
    );
    assert_eq!(snapshot.lookup_active_segment(PPQ * 16), None);
    Ok(())
}

#[test]
fn overlap_policies_handle_segment_conflicts() -> Result<(), ChordScaleSnapError> {
    let a = ChordTrackSegment::from_quality(
        1,
        0,
        PPQ * 4,
        0,
        0,
        ChordQuality::Major,
        ScaleKind::Major,
    )?;
    let b = ChordTrackSegment::from_quality(
        2,
        PPQ * 2,
        PPQ * 6,
        7,
        7,
        ChordQuality::Dominant7,
        ScaleKind::Mixolydian,
    )?;

    let rejected = ChordTrackSnapshot::build(
        PPQ,
        vec![a.clone(), b.clone()],
        SegmentOverlapPolicy::Reject,
    );
    assert!(matches!(
        rejected,
        Err(ChordScaleSnapError::OverlappingSegments { .. })
    ));

    let trimmed = ChordTrackSnapshot::build(
        PPQ,
        vec![a.clone(), b.clone()],
        SegmentOverlapPolicy::TrimEarlier,
    )?;
    assert_eq!(trimmed.segments.len(), 2);
    assert_eq!(trimmed.segments[0].end_tick, PPQ * 2);
    assert_eq!(trimmed.segments[1].start_tick, PPQ * 2);

    let keep_earlier =
        ChordTrackSnapshot::build(PPQ, vec![a, b], SegmentOverlapPolicy::KeepEarlier)?;
    assert_eq!(keep_earlier.segments.len(), 2);
    assert_eq!(keep_earlier.segments[0].end_tick, PPQ * 4);
    assert_eq!(keep_earlier.segments[1].start_tick, PPQ * 4);
    Ok(())
}

#[test]
fn snap_pitch_respects_direction_and_tie_break() -> Result<(), ChordScaleSnapError> {
    let seg = ChordTrackSegment::from_quality(
        1,
        0,
        PPQ * 4,
        0,
        0,
        ChordQuality::Major7,
        ScaleKind::Major,
    )?;

    let lower = snap_pitch_in_segment(
        &seg,
        61,
        FollowConstraintMode::SnapToScale,
        SnapDirection::Nearest,
        TieBreakPolicy::PreferLower,
    )?;
    assert_eq!(lower.snapped_pitch, 60);
    assert_eq!(lower.semitone_delta, -1);

    let higher = snap_pitch_in_segment(
        &seg,
        61,
        FollowConstraintMode::SnapToScale,
        SnapDirection::Nearest,
        TieBreakPolicy::PreferHigher,
    )?;
    assert_eq!(higher.snapped_pitch, 62);
    assert_eq!(higher.semitone_delta, 1);

    let up = snap_pitch_in_segment(
        &seg,
        61,
        FollowConstraintMode::SnapToScale,
        SnapDirection::Up,
        TieBreakPolicy::PreferLower,
    )?;
    assert_eq!(up.snapped_pitch, 62);

    let chord_tone = snap_pitch_in_segment(
        &seg,
        61,
        FollowConstraintMode::ChordToneFollow,
        SnapDirection::Nearest,
        TieBreakPolicy::PreferChordTone,
    )?;
    assert_eq!(chord_tone.snapped_pitch, 60);

    let anchor_tie = snap_pitch_in_segment(
        &seg,
        61,
        FollowConstraintMode::SnapToScale,
        SnapDirection::Nearest,
        TieBreakPolicy::PreferRootOrBass,
    )?;
    assert_eq!(anchor_tie.snapped_pitch, 60);
    Ok(())
}

#[test]
fn voice_leading_minimizes_jump() -> Result<(), ChordScaleSnapError> {
    let g7 = ChordTrackSegment::from_quality(
        3,
        PPQ * 8,
        PPQ * 12,
        7,
        7,
        ChordQuality::Dominant7,
        ScaleKind::Mixolydian,
    )?;
    let pitch = resolve_voice_leading_pitch(&g7, 64, 65, FollowConstraintMode::ChordToneFollow)?;
    assert_eq!(pitch, 65);
    Ok(())
}

#[test]
fn plan_resolves_pitch_collisions_and_is_deterministic() -> Result<(), ChordScaleSnapError> {
    let snapshot = sample_progression()?;
    let notes = vec![
        InputMidiNote {
            note_id: 1,
            start_tick: 0,
            duration_ticks: PPQ,
            pitch: 60,
            velocity: 100,
        },
        InputMidiNote {
            note_id: 2,
            start_tick: 0,
            duration_ticks: PPQ,
            pitch: 61,
            velocity: 96,
        },
        InputMidiNote {
            note_id: 3,
            start_tick: PPQ * 12,
            duration_ticks: PPQ * 2,
            pitch: 61,
            velocity: 90,
        },
    ];
    let req = SnapPlanRequest {
        mode: FollowConstraintMode::SnapToScale,
        direction: SnapDirection::Nearest,
        tie_break: TieBreakPolicy::PreferLower,
        cross_bar_policy: CrossBarPolicy::WarnOutOfScale,
        resolve_pitch_collisions: true,
        keep_out_of_segment_notes: true,
    };

    let plan_a = plan_chord_track_scale_snap(&snapshot, &notes, &req)?;
    let plan_b = plan_chord_track_scale_snap(&snapshot, &notes, &req)?;

    assert_eq!(plan_a, plan_b);
    assert_eq!(plan_a.summary.digest_fnv1a64, plan_b.summary.digest_fnv1a64);
    assert_eq!(plan_a.summary.collision_resolutions, 1);
    assert_ne!(plan_a.notes[0].snapped_pitch, plan_a.notes[1].snapped_pitch);
    assert!(verify_plan_digest(&plan_a, plan_a.summary.digest_fnv1a64).is_ok());
    assert!(matches!(
        verify_plan_digest(&plan_a, plan_a.summary.digest_fnv1a64 ^ 1),
        Err(ChordScaleSnapError::DigestMismatch { .. })
    ));
    Ok(())
}

#[test]
fn cross_bar_split_splits_notes_across_segments() -> Result<(), ChordScaleSnapError> {
    let snapshot = sample_progression()?;
    let notes = vec![InputMidiNote {
        note_id: 10,
        start_tick: PPQ * 3,
        duration_ticks: PPQ * 2,
        pitch: 66,
        velocity: 100,
    }];
    let req = SnapPlanRequest {
        mode: FollowConstraintMode::ChordToneFollow,
        cross_bar_policy: CrossBarPolicy::SplitAtBoundary,
        ..SnapPlanRequest::default()
    };
    let plan = plan_chord_track_scale_snap(&snapshot, &notes, &req)?;
    assert_eq!(plan.notes.len(), 2);
    assert_eq!(plan.notes[0].start_tick, PPQ * 3);
    assert_eq!(plan.notes[0].duration_ticks, PPQ);
    assert_eq!(plan.notes[0].segment_id, Some(1));
    assert_eq!(plan.notes[1].start_tick, PPQ * 4);
    assert_eq!(plan.notes[1].duration_ticks, PPQ);
    assert_eq!(plan.notes[1].segment_id, Some(2));
    Ok(())
}

#[test]
fn errors_are_simplified_chinese_and_non_empty() {
    let err = ChordScaleSnapError::UnsupportedPpq {
        actual: 480,
        expected: PPQ,
    };
    let msg = err.to_string();
    assert!(msg.contains("不支持"));
    assert!(msg.contains("480"));
    assert!(msg.contains("960"));

    let digest_err = ChordScaleSnapError::DigestMismatch {
        expected: 1,
        actual: 2,
    };
    assert!(digest_err.to_string().contains("摘要校验失败"));
}
