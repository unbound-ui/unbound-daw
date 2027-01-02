use super::*;

fn make_request(
    channel: u8,
    note: u8,
    velocity: u8,
    sample_pos: u64,
    env: f64,
) -> NoteTriggerRequest {
    NoteTriggerRequest {
        channel,
        note,
        velocity,
        sample_pos,
        initial_envelope: env,
    }
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = VoiceStealConfig::default_balanced();
    cfg.max_voices = 0;
    assert!(matches!(
        cfg.validate(),
        Err(VoiceStealSpecError::InvalidMaxVoices { max_voices: 0 })
    ));

    let mut cfg2 = VoiceStealConfig::default_balanced();
    cfg2.fade_out_frames = 2;
    assert!(matches!(
        cfg2.validate(),
        Err(VoiceStealSpecError::InvalidFadeFrames { frames: 2, .. })
    ));

    let mut cfg3 = VoiceStealConfig::default_balanced();
    cfg3.sample_rate_hz = 1000;
    assert!(matches!(
        cfg3.validate(),
        Err(VoiceStealSpecError::InvalidSampleRate {
            sample_rate_hz: 1000
        })
    ));

    let mut cfg4 = VoiceStealConfig::default_balanced();
    cfg4.policy = VoiceStealPolicy::HybridPriority;
    cfg4.age_weight_permille = 0;
    cfg4.quietness_weight_permille = 0;
    assert!(matches!(
        cfg4.validate(),
        Err(VoiceStealSpecError::InvalidWeightConfig { .. })
    ));
}

#[test]
fn same_pitch_retrigger_steals_existing_voice() {
    let mut cfg = VoiceStealConfig::default_balanced();
    cfg.max_voices = 4;
    cfg.same_pitch_behavior = SamePitchBehavior::RetriggerSteal;
    let mut pool = match VoicePool::new(cfg, VoiceFadeCurve::EqualPower) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化声部池失败：{}", err);
            return;
        }
    };

    let first = pool.note_on(make_request(0, 60, 100, 0, 0.9));
    let first_id = match first {
        Ok(VoiceAllocationOutcome::AllocatedFresh { voice_id, .. }) => voice_id,
        other => {
            assert!(false, "预期分配新声部，实际为 {:?}", other);
            return;
        }
    };

    let retrigger = pool.note_on(make_request(0, 60, 110, 512, 1.0));
    match retrigger {
        Ok(VoiceAllocationOutcome::StolenVoice {
            stolen_voice_id,
            stolen_note,
            reason,
            ..
        }) => {
            assert_eq!(stolen_voice_id, first_id);
            assert_eq!(stolen_note, 60);
            assert_eq!(reason, StealReason::SamePitchRetrigger);
        }
        other => assert!(false, "预期同音高抢占，实际为 {:?}", other),
    }
    assert_eq!(pool.active_count(), 1);
    assert_eq!(pool.stats().same_pitch_steals, 1);
    assert!(pool.verify_invariants().is_ok());
}

#[test]
fn oldest_policy_steals_earliest_non_protected_voice() {
    let mut cfg = VoiceStealConfig::default_balanced();
    cfg.max_voices = 3;
    cfg.policy = VoiceStealPolicy::Oldest;
    cfg.same_pitch_behavior = SamePitchBehavior::StackNewVoice;
    cfg.protect_lowest_note = true;
    let mut pool = match VoicePool::new(cfg, VoiceFadeCurve::Linear) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化声部池失败：{}", err);
            return;
        }
    };

    assert!(pool.note_on(make_request(0, 48, 100, 0, 0.8)).is_ok());
    let second = pool.note_on(make_request(0, 64, 100, 100, 0.8));
    let second_id = match second {
        Ok(VoiceAllocationOutcome::AllocatedFresh { voice_id, .. }) => voice_id,
        other => {
            assert!(false, "预期分配第二声部，实际为 {:?}", other);
            return;
        }
    };
    assert!(pool.note_on(make_request(0, 67, 100, 200, 0.8)).is_ok());

    let outcome = pool.note_on(make_request(0, 72, 100, 400, 0.8));
    match outcome {
        Ok(VoiceAllocationOutcome::StolenVoice {
            stolen_voice_id,
            stolen_note,
            reason,
            ..
        }) => {
            assert_eq!(stolen_voice_id, second_id);
            assert_eq!(stolen_note, 64);
            assert_eq!(reason, StealReason::OldestVoice);
        }
        other => assert!(false, "预期保护最低音并抢占次旧声部，实际为 {:?}", other),
    }
    assert_eq!(pool.stats().oldest_steals, 1);
    assert!(pool.verify_invariants().is_ok());
}

#[test]
fn quietest_policy_steals_lowest_envelope_voice() {
    let mut cfg = VoiceStealConfig::default_balanced();
    cfg.max_voices = 3;
    cfg.policy = VoiceStealPolicy::Quietest;
    cfg.same_pitch_behavior = SamePitchBehavior::StackNewVoice;
    cfg.protect_lowest_note = false;
    let mut pool = match VoicePool::new(cfg, VoiceFadeCurve::Exponential) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化声部池失败：{}", err);
            return;
        }
    };

    assert!(pool.note_on(make_request(0, 60, 100, 0, 0.85)).is_ok());
    let quiet = pool.note_on(make_request(0, 64, 80, 100, 0.12));
    let quiet_id = match quiet {
        Ok(VoiceAllocationOutcome::AllocatedFresh { voice_id, .. }) => voice_id,
        other => {
            assert!(false, "预期分配最弱声部，实际为 {:?}", other);
            return;
        }
    };
    assert!(pool.note_on(make_request(0, 67, 100, 200, 0.72)).is_ok());

    let outcome = pool.note_on(make_request(0, 71, 100, 300, 0.9));
    match outcome {
        Ok(VoiceAllocationOutcome::StolenVoice {
            stolen_voice_id,
            stolen_note,
            reason,
            ..
        }) => {
            assert_eq!(stolen_voice_id, quiet_id);
            assert_eq!(stolen_note, 64);
            assert_eq!(reason, StealReason::QuietestVoice);
        }
        other => assert!(false, "预期抢占最弱声部，实际为 {:?}", other),
    }
    assert_eq!(pool.stats().quietest_steals, 1);
    assert!(pool.verify_invariants().is_ok());
}

#[test]
fn release_stage_voices_are_prioritized_in_hybrid_mode() {
    let mut cfg = VoiceStealConfig::default_balanced();
    cfg.max_voices = 2;
    cfg.policy = VoiceStealPolicy::HybridPriority;
    cfg.same_pitch_behavior = SamePitchBehavior::StackNewVoice;
    cfg.protect_lowest_note = false;
    let mut pool = match VoicePool::new(cfg, VoiceFadeCurve::EqualPower) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化声部池失败：{}", err);
            return;
        }
    };

    assert!(pool.note_on(make_request(0, 60, 100, 0, 0.9)).is_ok());
    let second = pool.note_on(make_request(0, 64, 100, 200, 0.9));
    let second_id = match second {
        Ok(VoiceAllocationOutcome::AllocatedFresh { voice_id, .. }) => voice_id,
        other => {
            assert!(false, "预期分配第二声部，实际为 {:?}", other);
            return;
        }
    };
    let released = pool.note_off(0, 64, 250);
    assert_eq!(released, Ok(vec![second_id]));

    let outcome = pool.note_on(make_request(0, 67, 100, 300, 0.9));
    match outcome {
        Ok(VoiceAllocationOutcome::StolenVoice {
            stolen_voice_id,
            reason,
            ..
        }) => {
            assert_eq!(stolen_voice_id, second_id);
            assert_eq!(reason, StealReason::ReleaseStageFirst);
        }
        other => assert!(false, "预期优先抢占释放阶段声部，实际为 {:?}", other),
    }
    assert_eq!(pool.stats().release_steals, 1);
    assert!(pool.verify_invariants().is_ok());
}

#[test]
fn sustain_pedal_holds_and_releases_voices() {
    let mut cfg = VoiceStealConfig::default_balanced();
    cfg.max_voices = 4;
    let mut pool = match VoicePool::new(cfg, VoiceFadeCurve::Linear) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化声部池失败：{}", err);
            return;
        }
    };

    pool.set_sustain_pedal(0, true, 0);
    let allocated = pool.note_on(make_request(0, 62, 95, 10, 0.8));
    let voice_id = match allocated {
        Ok(VoiceAllocationOutcome::AllocatedFresh { voice_id, .. }) => voice_id,
        other => {
            assert!(false, "预期分配声部，实际为 {:?}", other);
            return;
        }
    };

    let off_while_held = pool.note_off(0, 62, 100);
    assert_eq!(off_while_held, Ok(Vec::new()));
    let held_voice = pool
        .active_voices_by_slot()
        .values()
        .find(|v| v.voice_id == voice_id);
    assert!(held_voice.is_some_and(|v| v.sustain_held && !v.is_releasing()));

    pool.set_sustain_pedal(0, false, 200);
    let after_release = pool
        .active_voices_by_slot()
        .values()
        .find(|v| v.voice_id == voice_id);
    assert!(after_release.is_some_and(|v| !v.sustain_held && v.is_releasing()));
    assert!(pool.verify_invariants().is_ok());
}

#[test]
fn fade_curves_are_monotonic_and_reclaim_slots() {
    let mut cfg = VoiceStealConfig::default_balanced();
    cfg.max_voices = 2;
    cfg.fade_out_frames = 16;
    let mut pool = match VoicePool::new(cfg, VoiceFadeCurve::EqualPower) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化声部池失败：{}", err);
            return;
        }
    };

    let allocated = pool.note_on(make_request(0, 65, 100, 0, 1.0));
    let voice_id = match allocated {
        Ok(VoiceAllocationOutcome::AllocatedFresh { voice_id, .. }) => voice_id,
        other => {
            assert!(false, "预期分配声部，实际为 {:?}", other);
            return;
        }
    };

    assert_eq!(pool.begin_steal_fade(voice_id, 64), Ok(16));
    let samples = match pool.render_steal_fade_envelope(voice_id, 16) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "生成淡出包络失败：{}", err);
            return;
        }
    };
    assert_eq!(samples.len(), 16);
    assert!((samples[0] - 1.0).abs() < 1e-6);
    assert!((samples[15] - 0.0).abs() < 1e-6);
    for pair in samples.windows(2) {
        assert!(pair[0] >= pair[1]);
    }

    let reclaimed_mid = pool.advance_frames(8);
    assert!(reclaimed_mid.is_empty());
    let reclaimed_done = pool.advance_frames(8);
    assert_eq!(reclaimed_done, vec![voice_id]);
    assert_eq!(pool.active_count(), 0);
    assert_eq!(pool.stats().completed_fades, 1);
    assert!(pool.verify_invariants().is_ok());
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let cfg = VoiceStealConfig::default_balanced();
    let mut pool = match VoicePool::new(cfg, VoiceFadeCurve::Linear) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化声部池失败：{}", err);
            return;
        }
    };

    let err_ch = pool.note_on(make_request(16, 60, 100, 0, 0.5));
    assert!(matches!(
        err_ch,
        Err(VoiceStealSpecError::InvalidMidiChannel { channel: 16 })
    ));
    if let Err(err) = err_ch {
        assert!(err.to_string().contains("MIDI 通道无效"));
    }

    let err_note = pool.note_on(make_request(0, 128, 100, 0, 0.5));
    assert!(matches!(
        err_note,
        Err(VoiceStealSpecError::InvalidMidiNote { note: 128 })
    ));

    let err_vel = pool.note_on(make_request(0, 60, 0, 0, 0.5));
    assert!(matches!(
        err_vel,
        Err(VoiceStealSpecError::InvalidVelocity { velocity: 0 })
    ));

    let err_env = pool.note_on(make_request(0, 60, 100, 0, 1.5));
    assert!(matches!(
        err_env,
        Err(VoiceStealSpecError::InvalidEnvelopeLevel { .. })
    ));
}
