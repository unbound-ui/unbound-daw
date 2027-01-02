use super::{
    AssignmentReason, GlidePairingMode, IncomingNote, PolyGlideAssignError, PolyGlideConfig,
    PolyGlideVoiceAssigner, ReleaseRecycleRule, VoiceState, VoiceStealPolicy,
    is_glide_within_limit, poly_glide_voice_pitch_assign, semitone_distance, signed_semitone_delta,
};

fn note(note_id: u64, pitch: u8, start_tick: u64) -> IncomingNote {
    IncomingNote {
        note_id,
        pitch,
        velocity: 100,
        start_tick,
        channel: 0,
    }
}

#[test]
fn config_validation_rejects_invalid_bounds_with_chinese_errors() {
    let mut cfg = PolyGlideConfig::default_spec();
    cfg.voice_capacity = 0;
    let err = PolyGlideVoiceAssigner::new(cfg.clone()).err();
    assert!(matches!(
        err,
        Some(PolyGlideAssignError::InvalidVoiceCapacity { .. })
    ));
    assert!(err.map_or(false, |e| e.to_string().contains("声部容量无效")));

    cfg.voice_capacity = 8;
    cfg.max_glide_interval_semitones = 49;
    let err = PolyGlideVoiceAssigner::new(cfg.clone()).err();
    assert!(matches!(
        err,
        Some(PolyGlideAssignError::InvalidGlideInterval { .. })
    ));
    assert!(err.map_or(false, |e| e.to_string().contains("最大滑音半音程无效")));

    cfg.max_glide_interval_semitones = 12;
    cfg.release_tail_ticks = 20_000;
    let err = PolyGlideVoiceAssigner::new(cfg).err();
    assert!(matches!(
        err,
        Some(PolyGlideAssignError::InvalidReleaseTailTicks { .. })
    ));
    assert!(err.map_or(false, |e| e.to_string().contains("释放尾音时长越界")));
}

#[test]
fn semitone_helpers_compute_distance_delta_and_limit() {
    assert_eq!(semitone_distance(60, 64), 4);
    assert_eq!(semitone_distance(64, 60), 4);
    assert_eq!(signed_semitone_delta(60, 67), 7);
    assert_eq!(signed_semitone_delta(67, 60), -7);
    assert!(is_glide_within_limit(60, 72, 12));
    assert!(!is_glide_within_limit(60, 73, 12));
}

#[test]
fn optimal_pairing_minimizes_total_semitone_cost() {
    let src = [60, 64, 67];
    let tgt = [62, 65, 69];
    let pairs =
        poly_glide_voice_pitch_assign(&src, &tgt, 12, GlidePairingMode::MinimumTotalSemitoneCost);
    assert!(pairs.is_ok());
    let pairs = pairs.ok().unwrap_or_default();
    assert_eq!(pairs, vec![(0, 0, 2), (1, 1, 1), (2, 2, 2)]);
}

#[test]
fn optimal_pairing_handles_unsorted_and_mismatched_counts() {
    let src = [72, 60, 64];
    let tgt = [65, 61];
    let pairs =
        poly_glide_voice_pitch_assign(&src, &tgt, 12, GlidePairingMode::MinimumTotalSemitoneCost);
    assert!(pairs.is_ok());
    let pairs = pairs.ok().unwrap_or_default();
    let total_cost: u8 = pairs.iter().map(|&(_, _, d)| d).sum();
    assert_eq!(pairs.len(), 2);
    assert_eq!(total_cost, 2);
}

#[test]
fn prefer_same_pitch_then_nearest_reuses_exact_match_first() {
    let src = [60, 64, 67];
    let tgt = [64, 61, 68];
    let pairs =
        poly_glide_voice_pitch_assign(&src, &tgt, 12, GlidePairingMode::PreferSamePitchThenNearest);
    assert!(pairs.is_ok());
    let pairs = pairs.ok().unwrap_or_default();
    assert!(pairs.contains(&(1, 0, 0)));
    assert!(pairs.contains(&(0, 1, 1)));
    assert!(pairs.contains(&(2, 2, 1)));
}

#[test]
fn releasing_voice_is_reused_for_nearest_pitch_glide() {
    let mut cfg = PolyGlideConfig::default_spec();
    cfg.voice_capacity = 4;
    cfg.release_tail_ticks = 960;
    cfg.glide_time_ticks = 180;
    let assigner = PolyGlideVoiceAssigner::new(cfg);
    assert!(assigner.is_ok());
    let mut assigner = assigner.ok();
    if let Some(ref mut a) = assigner {
        let r1 = a.assign_note_on(note(1, 60, 0));
        assert!(r1.is_ok());
        let r2 = a.assign_note_on(note(2, 67, 0));
        assert!(r2.is_ok());

        let v1 = r1.ok().map(|x| x.voice_id);
        let rel = a.release_note(1, 240);
        assert_eq!(rel.ok().flatten(), v1);
        assert_eq!(a.releasing_count(), 1);

        let r3 = a.assign_note_on(note(3, 62, 300));
        assert!(r3.is_ok());
        if let Ok(assigned) = r3 {
            assert_eq!(Some(assigned.voice_id), v1);
            assert_eq!(assigned.source_pitch, 60);
            assert_eq!(assigned.target_pitch, 62);
            assert_eq!(assigned.semitone_distance, 2);
            assert_eq!(assigned.signed_semitone_delta, 2);
            assert!(assigned.glide_active);
            assert_eq!(assigned.glide_time_ticks, 180);
            assert_eq!(assigned.reason, AssignmentReason::ReusedReleasingVoice);
        }
        assert_eq!(a.releasing_count(), 0);
        assert_eq!(a.stats().total_glides, 1);
    }
}

#[test]
fn exact_pitch_releasing_voice_reused_without_glide() {
    let mut cfg = PolyGlideConfig::default_spec();
    cfg.voice_capacity = 4;
    let mut assigner = PolyGlideVoiceAssigner::new(cfg);
    if let Ok(ref mut a) = assigner {
        let first = a.assign_note_on(note(10, 64, 0));
        let v0 = first.ok().map(|x| x.voice_id);
        let _ = a.release_note(10, 120);

        let second = a.assign_note_on(note(11, 64, 240));
        assert!(second.is_ok());
        if let Ok(assigned) = second {
            assert_eq!(Some(assigned.voice_id), v0);
            assert_eq!(assigned.semitone_distance, 0);
            assert!(!assigned.glide_active);
            assert_eq!(assigned.glide_time_ticks, 0);
            assert_eq!(assigned.reason, AssignmentReason::ReusedExactPitch);
        }
    }
}

#[test]
fn expired_releasing_voices_are_recycled_to_idle() {
    let mut cfg = PolyGlideConfig::default_spec();
    cfg.voice_capacity = 3;
    cfg.release_tail_ticks = 480;
    let mut assigner = PolyGlideVoiceAssigner::new(cfg);
    if let Ok(ref mut a) = assigner {
        let _ = a.assign_note_on(note(1, 60, 0));
        let _ = a.assign_note_on(note(2, 64, 0));
        let _ = a.release_note(1, 100);
        let _ = a.release_note(2, 200);
        assert_eq!(a.releasing_count(), 2);

        let rec1 = a.advance_tick(579);
        assert_eq!(rec1.ok().map(|v| v.len()), Some(0));

        let rec2 = a.advance_tick(580);
        assert_eq!(rec2.ok().map(|v| v.len()), Some(1));
        assert_eq!(a.releasing_count(), 1);
        assert_eq!(a.idle_count(), 2);

        let rec3 = a.advance_tick(700);
        assert_eq!(rec3.ok().map(|v| v.len()), Some(1));
        assert_eq!(a.releasing_count(), 0);
        assert_eq!(a.idle_count(), 3);
        assert_eq!(a.stats().total_recycled, 2);
    }
}

#[test]
fn immediate_recycle_rule_frees_voice_on_note_off() {
    let mut cfg = PolyGlideConfig::default_spec();
    cfg.voice_capacity = 2;
    cfg.recycle_rule = ReleaseRecycleRule::ImmediateOnZeroTail;
    let mut assigner = PolyGlideVoiceAssigner::new(cfg);
    if let Ok(ref mut a) = assigner {
        let _ = a.assign_note_on(note(1, 60, 0));
        let _ = a.release_note(1, 120);
        assert_eq!(a.active_count(), 0);
        assert_eq!(a.releasing_count(), 0);
        assert_eq!(a.idle_count(), 2);
        assert_eq!(a.stats().total_recycled, 1);
        assert!(a.voices().iter().all(|v| v.state == VoiceState::Idle));
    }
}

#[test]
fn capacity_pressure_steals_active_or_rejects_when_disallowed() {
    let mut cfg = PolyGlideConfig::default_spec();
    cfg.voice_capacity = 2;
    cfg.allow_active_steal = false;
    let mut assigner = PolyGlideVoiceAssigner::new(cfg.clone());
    if let Ok(ref mut a) = assigner {
        let _ = a.assign_note_on(note(1, 60, 0));
        let _ = a.assign_note_on(note(2, 64, 10));
        let err = a.assign_note_on(note(3, 67, 20)).err();
        assert!(matches!(
            err,
            Some(PolyGlideAssignError::NoAvailableVoice {
                note_id: 3,
                tick: 20
            })
        ));
    }

    cfg.allow_active_steal = true;
    cfg.steal_policy = VoiceStealPolicy::OldestActive;
    let mut assigner2 = PolyGlideVoiceAssigner::new(cfg);
    if let Ok(ref mut a) = assigner2 {
        let first = a.assign_note_on(note(1, 60, 0)).ok().map(|x| x.voice_id);
        let _ = a.assign_note_on(note(2, 64, 10));
        let stolen = a.assign_note_on(note(3, 67, 20));
        assert!(stolen.is_ok());
        if let Ok(s) = stolen {
            assert_eq!(Some(s.voice_id), first);
            assert_eq!(s.reason, AssignmentReason::StolenActiveVoice);
            assert_eq!(s.preempted_note_id, Some(1));
        }
        assert!(a.find_voice_for_note(1).is_none());
        assert!(a.find_voice_for_note(3).is_some());
        assert_eq!(a.stats().total_stolen, 1);
    }
}

#[test]
fn batch_chord_transition_minimizes_total_glide_span() {
    let mut cfg = PolyGlideConfig::default_spec();
    cfg.voice_capacity = 4;
    cfg.max_glide_interval_semitones = 12;
    cfg.release_tail_ticks = 960;
    cfg.glide_time_ticks = 120;
    let mut assigner = PolyGlideVoiceAssigner::new(cfg);
    if let Ok(ref mut a) = assigner {
        let c_major = [note(1, 60, 0), note(2, 64, 0), note(3, 67, 0)];
        let s1 = a.assign_chord_batch(&c_major);
        assert!(s1.is_ok());
        assert_eq!(a.active_count(), 3);

        let _ = a.release_note(1, 480);
        let _ = a.release_note(2, 480);
        let _ = a.release_note(3, 480);
        assert_eq!(a.releasing_count(), 3);

        let d_minor = [note(4, 62, 500), note(5, 65, 500), note(6, 69, 500)];
        let s2 = a.assign_chord_batch(&d_minor);
        assert!(s2.is_ok());
        if let Ok(summary) = s2 {
            assert_eq!(summary.assignments.len(), 3);
            assert_eq!(summary.total_semitone_cost, 5);
            assert_eq!(summary.exact_pitch_matches, 0);
            assert_eq!(summary.glide_transitions, 3);
            assert_eq!(summary.max_glide_span, 2);
            assert!(
                summary
                    .assignments
                    .iter()
                    .all(|x| x.reason == AssignmentReason::BatchOptimalPairing)
            );
        }
        assert_eq!(a.releasing_count(), 0);
        assert_eq!(a.snapshot_pitch_map().len(), 3);
    }
}

#[test]
fn force_recycle_and_error_paths_work_deterministically() {
    let cfg = PolyGlideConfig::default_spec();
    let mut assigner = PolyGlideVoiceAssigner::new(cfg);
    if let Ok(ref mut a) = assigner {
        let _ = a.assign_note_on(note(1, 60, 100));
        let dup = a.assign_note_on(note(1, 62, 120)).err();
        assert!(matches!(
            dup,
            Some(PolyGlideAssignError::DuplicateActiveNoteId { note_id: 1 })
        ));

        let bad_pitch = a.assign_note_on(note(2, 128, 120)).err();
        assert!(matches!(
            bad_pitch,
            Some(PolyGlideAssignError::InvalidMidiPitch { pitch: 128 })
        ));

        let bad_tick = a.advance_tick(50).err();
        assert!(matches!(
            bad_tick,
            Some(PolyGlideAssignError::InvalidTickOrder {
                current_tick: 50,
                previous_tick: 100
            })
        ));

        let missing = a.release_note(999, 150).err();
        assert!(matches!(
            missing,
            Some(PolyGlideAssignError::ActiveNoteNotFound { note_id: 999 })
        ));

        let _ = a.release_note(1, 160);
        let forced = a.force_recycle_all_releasing(170);
        assert_eq!(forced.ok().map(|v| v.len()), Some(1));
        assert_eq!(a.releasing_count(), 0);
    }
}
