use super::*;

fn make_drum_group() -> EditGroupState {
    let policy = PhaseLockPolicy::drum_bus_default(48_000).ok();
    let mut group = EditGroupState::new(
        GroupId(1),
        "主鼓组".to_string(),
        policy.unwrap_or(PhaseLockPolicy {
            sample_rate: 48_000,
            max_phase_drift_sub: 100_000,
            require_q_reference: true,
            auto_align_to_q_ref: true,
            min_transient_strength: 120,
            min_stretch_ratio_ppm: 250_000,
            max_stretch_ratio_ppm: 4_000_000,
            snap_back_on_regroup: true,
            lock_reference_during_ungroup: true,
        }),
    )
    .ok()
    .unwrap_or_else(|| unreachable_fallback());

    let mut kick = GroupTrack::new(TrackId(10), "底鼓".to_string(), DrumRole::Kick);
    kick.is_q_reference = true;
    let mut kick_transients = BTreeMap::new();
    kick_transients.insert(
        TransientId(100),
        TransientMarker {
            id: TransientId(100),
            clip_id: ClipId(1),
            position: SamplePos::from_parts(2000, 250_000),
            strength: 950,
            confidence: 980,
            is_q_ref: true,
        },
    );
    kick.clips.insert(
        ClipId(1),
        TrackClip {
            id: ClipId(1),
            track_id: TrackId(10),
            start: SamplePos::from_whole(1000),
            duration: SamplePos::from_whole(4000),
            source_offset: SamplePos::zero(),
            stretch_ratio_ppm: 1_000_000,
            phase_anchor: SamplePos::from_whole(1000),
            transients: kick_transients,
        },
    );

    let mut snare = GroupTrack::new(TrackId(20), "军鼓".to_string(), DrumRole::Snare);
    snare.is_q_reference = true;
    let mut snare_transients = BTreeMap::new();
    snare_transients.insert(
        TransientId(200),
        TransientMarker {
            id: TransientId(200),
            clip_id: ClipId(2),
            position: SamplePos::from_parts(2000, 300_000),
            strength: 860,
            confidence: 920,
            is_q_ref: true,
        },
    );
    snare.clips.insert(
        ClipId(2),
        TrackClip {
            id: ClipId(2),
            track_id: TrackId(20),
            start: SamplePos::from_whole(1000),
            duration: SamplePos::from_whole(4000),
            source_offset: SamplePos::zero(),
            stretch_ratio_ppm: 1_000_000,
            phase_anchor: SamplePos::from_whole(1000),
            transients: snare_transients,
        },
    );

    let mut oh = GroupTrack::new(TrackId(30), "顶部话筒".to_string(), DrumRole::Overhead);
    let mut oh_transients = BTreeMap::new();
    oh_transients.insert(
        TransientId(300),
        TransientMarker {
            id: TransientId(300),
            clip_id: ClipId(3),
            position: SamplePos::from_parts(2000, 310_000),
            strength: 990,
            confidence: 990,
            is_q_ref: false,
        },
    );
    oh.clips.insert(
        ClipId(3),
        TrackClip {
            id: ClipId(3),
            track_id: TrackId(30),
            start: SamplePos::from_whole(1000),
            duration: SamplePos::from_whole(4000),
            source_offset: SamplePos::zero(),
            stretch_ratio_ppm: 1_000_000,
            phase_anchor: SamplePos::from_whole(1000),
            transients: oh_transients,
        },
    );

    let _ = group.add_track(kick);
    let _ = group.add_track(snare);
    let _ = group.add_track(oh);
    group
}

fn unreachable_fallback() -> EditGroupState {
    EditGroupState {
        id: GroupId(0),
        name: String::new(),
        phase_locked: true,
        policy: PhaseLockPolicy {
            sample_rate: 48_000,
            max_phase_drift_sub: 100_000,
            require_q_reference: true,
            auto_align_to_q_ref: true,
            min_transient_strength: 120,
            min_stretch_ratio_ppm: 250_000,
            max_stretch_ratio_ppm: 4_000_000,
            snap_back_on_regroup: true,
            lock_reference_during_ungroup: true,
        },
        tracks: BTreeMap::new(),
        temp_ungroup: None,
        next_clip_id: 1,
        next_transient_id: 1,
        edit_history: Vec::new(),
    }
}

#[test]
fn test_subsample_arithmetic_normalization() {
    let a = SamplePos::from_parts(10, 750_000);
    let b = SamplePos::from_parts(2, 500_000);
    let sum = a.add(b);
    assert_eq!(sum.whole, 13);
    assert_eq!(sum.frac_sub, 250_000);

    let diff = a.sub(SamplePos::from_parts(10, 900_000));
    assert_eq!(diff.whole, -1);
    assert_eq!(diff.frac_sub, 850_000);
    assert!(diff.is_negative());
}

#[test]
fn test_sync_translate_keeps_phase_lock() {
    let mut group = make_drum_group();
    let delta = SamplePos::from_parts(500, 125_000);
    let summary = group.sync_translate(delta);
    assert!(summary.is_ok());
    let summary = summary.ok();
    assert_eq!(summary.as_ref().map(|s| s.affected_tracks.len()), Some(3));
    assert_eq!(summary.as_ref().map(|s| s.phase_violations_after), Some(0));

    let report = group.enforce_phase_consistency();
    assert!(report.is_ok());
    assert_eq!(
        group
            .tracks
            .get(&TrackId(10))
            .and_then(|t| t.clips.get(&ClipId(1)))
            .map(|c| c.start),
        Some(SamplePos::from_parts(1500, 125_000))
    );
    assert_eq!(
        group
            .tracks
            .get(&TrackId(30))
            .and_then(|t| t.clips.get(&ClipId(3)))
            .map(|c| c.start),
        Some(SamplePos::from_parts(1500, 125_000))
    );
}

#[test]
fn test_sync_split_partitions_clips_and_transients() {
    let mut group = make_drum_group();
    let split_pos = SamplePos::from_parts(2500, 0);
    let summary = group.sync_split(split_pos);
    assert!(summary.is_ok());
    let s = summary.ok();
    assert_eq!(s.as_ref().map(|v| v.created_clips.len()), Some(3));
    assert_eq!(s.as_ref().map(|v| v.phase_violations_after), Some(0));

    for track in group.tracks.values() {
        assert_eq!(track.clips.len(), 2);
    }
    let kick_left = group
        .tracks
        .get(&TrackId(10))
        .and_then(|t| t.clips.get(&ClipId(1)));
    assert_eq!(
        kick_left.map(|c| c.duration),
        Some(SamplePos::from_whole(1500))
    );
    assert_eq!(kick_left.map(|c| c.transients.len()), Some(1));
}

#[test]
fn test_sync_stretch_preserves_phase_alignment() {
    let mut group = make_drum_group();
    let anchor = SamplePos::from_whole(1000);
    let summary = group.sync_stretch(anchor, 1_200_000);
    assert!(summary.is_ok());
    let report = group.enforce_phase_consistency();
    assert!(report.is_ok());

    let kick_clip = group
        .tracks
        .get(&TrackId(10))
        .and_then(|t| t.clips.get(&ClipId(1)));
    assert_eq!(
        kick_clip.map(|c| c.duration),
        Some(SamplePos::from_whole(4800))
    );
    assert_eq!(kick_clip.map(|c| c.stretch_ratio_ppm), Some(1_200_000));
    let marker = kick_clip.and_then(|c| c.transients.get(&TransientId(100)));
    assert_eq!(
        marker.map(|m| m.position),
        Some(SamplePos::from_parts(2200, 300_000))
    );
}

#[test]
fn test_q_reference_transient_priority_arbitration() {
    let group = make_drum_group();
    let winners = group.arbitrate_transients(200_000);
    assert!(winners.is_ok());
    let winners = winners.unwrap_or_default();
    assert_eq!(winners.len(), 1);
    assert_eq!(winners[0].source_track, TrackId(10));
    assert!(winners[0].is_q_reference);
}

#[test]
fn test_phase_drift_detection_and_auto_align() {
    let mut group = make_drum_group();
    if let Some(oh_clip) = group
        .tracks
        .get_mut(&TrackId(30))
        .and_then(|t| t.clips.get_mut(&ClipId(3)))
    {
        oh_clip.phase_anchor = oh_clip.phase_anchor.add(SamplePos::from_parts(0, 250_000));
        oh_clip.start = oh_clip.start.add(SamplePos::from_parts(0, 250_000));
    }

    let check = group.enforce_phase_consistency();
    assert!(matches!(
        check,
        Err(PhaseLockError::PhaseDriftExceeded {
            track_id: TrackId(30),
            ..
        })
    ));

    let aligned = group.align_group_to_q_reference(500_000);
    assert!(aligned.is_ok());
    let report = group.enforce_phase_consistency();
    assert!(report.is_ok());
}

#[test]
fn test_temp_ungroup_snap_back_and_reference_lock() {
    let mut group = make_drum_group();
    let baseline_fp = group.fingerprint();

    let mut lock_attempt = BTreeSet::new();
    lock_attempt.insert(TrackId(10));
    let locked_err = group.begin_temp_ungroup(lock_attempt, "尝试移动底鼓".to_string());
    assert!(matches!(
        locked_err,
        Err(PhaseLockError::ReferenceTrackLocked(TrackId(10)))
    ));

    let mut permitted = BTreeSet::new();
    permitted.insert(TrackId(30));
    assert!(
        group
            .begin_temp_ungroup(permitted, "微调顶部话筒".to_string())
            .is_ok()
    );

    assert!(matches!(
        group.edit_ungrouped_translate(TrackId(20), SamplePos::from_whole(10)),
        Err(PhaseLockError::TempUngroupTrackNotPermitted(TrackId(20)))
    ));
    assert!(
        group
            .edit_ungrouped_translate(TrackId(30), SamplePos::from_parts(1, 500_000))
            .is_ok()
    );

    let regroup = group.end_temp_ungroup_regroup(true);
    assert!(regroup.is_ok());
    assert_eq!(group.fingerprint(), baseline_fp);
    assert!(group.enforce_phase_consistency().is_ok());
}

#[test]
fn test_chinese_error_messages_and_invalid_inputs() {
    let err = PhaseLockPolicy::drum_bus_default(0);
    assert!(matches!(err, Err(PhaseLockError::InvalidSampleRate(0))));
    if let Err(e) = err {
        assert!(e.message_zh().contains("采样率"));
    }

    let mut group = make_drum_group();
    let bad_stretch = group.sync_stretch(SamplePos::zero(), 50_000);
    assert!(matches!(
        bad_stretch,
        Err(PhaseLockError::InvalidStretchRatio(50_000))
    ));
    let bad_neg = group.sync_translate(SamplePos::from_whole(-2000));
    assert!(matches!(
        bad_neg,
        Err(PhaseLockError::NegativeTimelinePosition(_))
    ));
}
