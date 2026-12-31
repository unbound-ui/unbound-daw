use super::{
    ActiveOutputState, CueTriggerEvent, FailoverQuorumConfig, FailoverQuorumError,
    LiveFailoverQuorumDsp, MAX_TIMECODE_CUES, NodeHealth, QuorumNode, SwitchPolicy, Timecode,
};

#[test]
fn config_validation_and_zh_messages() {
    let mut cfg = FailoverQuorumConfig::default_48k();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 0.0;
    assert_eq!(cfg.validate(), Err(FailoverQuorumError::InvalidSampleRate));
    assert!(!FailoverQuorumError::InvalidSampleRate.as_zh().is_empty());

    cfg = FailoverQuorumConfig::default_48k();
    cfg.timecode_fps = 0;
    assert_eq!(
        cfg.validate(),
        Err(FailoverQuorumError::InvalidTimecodeRate)
    );

    cfg = FailoverQuorumConfig::default_48k();
    cfg.heartbeat_timeout_ticks = 0;
    assert_eq!(
        cfg.validate(),
        Err(FailoverQuorumError::InvalidTimeoutTicks)
    );

    cfg = FailoverQuorumConfig::default_48k();
    cfg.suspect_threshold_ticks = cfg.heartbeat_timeout_ticks;
    assert_eq!(
        cfg.validate(),
        Err(FailoverQuorumError::InvalidSuspectThreshold)
    );

    cfg = FailoverQuorumConfig::default_48k();
    cfg.recovery_healthy_windows = 0;
    assert_eq!(
        cfg.validate(),
        Err(FailoverQuorumError::InvalidRecoveryWindows)
    );

    cfg = FailoverQuorumConfig::default_48k();
    cfg.crossfade_frames = 0;
    assert_eq!(
        cfg.validate(),
        Err(FailoverQuorumError::InvalidCrossfadeFrames)
    );

    let msg_display = FailoverQuorumError::InvalidBufferLength.as_zh();
    assert_eq!(msg_display, "输入与输出缓冲区长度不一致");
}

#[test]
fn timecode_conversion_and_cue_triggering() -> Result<(), FailoverQuorumError> {
    let tc = Timecode::new(0, 1, 2, 15, 30)?;
    assert_eq!(tc.to_total_frames(30)?, 62 * 30 + 15);
    assert_eq!(
        Timecode::new(25, 0, 0, 0, 30),
        Err(FailoverQuorumError::InvalidTimecodeField)
    );

    let from_pos = Timecode::from_sample_position(48_000 * 62 + 24_000, 48_000, 30)?;
    assert_eq!(from_pos, tc);

    let mut dsp = LiveFailoverQuorumDsp::new(FailoverQuorumConfig::default_48k())?;
    dsp.register_timecode_cue(101, tc, 1)?;

    let mut events = [CueTriggerEvent {
        cue_id: 0,
        frame: 0,
        active_node: QuorumNode::PrimaryA,
    }; 4];

    let early = Timecode::new(0, 1, 0, 0, 30)?;
    assert_eq!(dsp.advance_timecode(early, &mut events)?, 0);

    let hit = Timecode::new(0, 1, 2, 14, 30)?;
    assert_eq!(dsp.advance_timecode(hit, &mut events)?, 1);
    assert_eq!(events[0].cue_id, 101);
    assert_eq!(events[0].active_node, QuorumNode::PrimaryA);

    assert_eq!(dsp.advance_timecode(hit, &mut events)?, 0);
    assert!(dsp.rearm_cue(101));
    assert!(!dsp.rearm_cue(999));
    assert_eq!(dsp.advance_timecode(tc, &mut events)?, 1);

    let mut idx = 0usize;
    while idx < MAX_TIMECODE_CUES - 1 {
        let cue_tc = Timecode::new(0, 0, (idx % 60) as u8, 0, 30)?;
        dsp.register_timecode_cue(1000 + idx as u32, cue_tc, 0)?;
        idx += 1;
    }
    assert_eq!(
        dsp.register_timecode_cue(9999, Timecode::new(0, 2, 0, 0, 30)?, 0),
        Err(FailoverQuorumError::InvalidCueCapacity)
    );
    Ok(())
}

#[test]
fn heartbeat_timeout_failover_and_hysteresis_recovery() -> Result<(), FailoverQuorumError> {
    let mut cfg = FailoverQuorumConfig::default_48k();
    cfg.heartbeat_timeout_ticks = 4;
    cfg.suspect_threshold_ticks = 2;
    cfg.recovery_healthy_windows = 3;
    cfg.crossfade_frames = 8;
    cfg.policy = SwitchPolicy::AutoRevertPrimary;

    let mut dsp = LiveFailoverQuorumDsp::new(cfg)?;
    let _ = dsp.ingest_heartbeat_tick(true, 1, true, 1);
    assert_eq!(dsp.snapshot().primary_health, NodeHealth::Healthy);
    assert_eq!(dsp.snapshot().quorum_votes_a, 2);
    assert_eq!(dsp.snapshot().quorum_votes_b, 2);

    let _ = dsp.ingest_heartbeat_tick(false, 1, true, 2);
    assert_eq!(dsp.snapshot().primary_missed_ticks, 1);
    assert_eq!(dsp.snapshot().primary_health, NodeHealth::Healthy);

    let _ = dsp.ingest_heartbeat_tick(true, 1, true, 3);
    assert_eq!(dsp.snapshot().primary_missed_ticks, 2);
    assert_eq!(dsp.snapshot().primary_health, NodeHealth::Suspect);
    assert_eq!(dsp.snapshot().active_node, QuorumNode::PrimaryA);

    let _ = dsp.ingest_heartbeat_tick(false, 1, true, 4);
    assert_eq!(dsp.snapshot().primary_missed_ticks, 3);
    assert_eq!(dsp.snapshot().primary_health, NodeHealth::Suspect);

    let state = dsp.ingest_heartbeat_tick(false, 1, true, 5);
    assert_eq!(state, ActiveOutputState::SwitchingToStandbyB);
    assert_eq!(dsp.snapshot().primary_health, NodeHealth::TimedOut);
    assert_eq!(dsp.snapshot().active_node, QuorumNode::StandbyB);
    assert_eq!(dsp.snapshot().quorum_votes_a, 0);
    assert_eq!(dsp.snapshot().switch_count, 1);

    let mut i = 0u32;
    while i < 8 {
        let _ = dsp.process_sample(0.25, 0.75);
        i += 1;
    }
    assert_eq!(dsp.snapshot().active_state, ActiveOutputState::StandbyB);
    assert!((dsp.snapshot().gain_b - 1.0).abs() < 1.0e-6);

    let _ = dsp.ingest_heartbeat_tick(true, 2, true, 6);
    assert_eq!(dsp.snapshot().primary_health, NodeHealth::Recovering);
    assert_eq!(dsp.snapshot().primary_healthy_streak, 1);
    assert_eq!(dsp.snapshot().active_node, QuorumNode::StandbyB);

    let _ = dsp.ingest_heartbeat_tick(true, 3, true, 7);
    assert_eq!(dsp.snapshot().primary_health, NodeHealth::Recovering);
    assert_eq!(dsp.snapshot().primary_healthy_streak, 2);
    assert_eq!(dsp.snapshot().active_node, QuorumNode::StandbyB);

    let revert_state = dsp.ingest_heartbeat_tick(true, 4, true, 8);
    assert_eq!(dsp.snapshot().primary_health, NodeHealth::Healthy);
    assert_eq!(revert_state, ActiveOutputState::SwitchingToPrimaryA);
    assert_eq!(dsp.snapshot().active_node, QuorumNode::PrimaryA);
    assert_eq!(dsp.snapshot().switch_count, 2);
    Ok(())
}

#[test]
fn sticky_policy_and_dual_fail_mute_fade() -> Result<(), FailoverQuorumError> {
    let mut cfg = FailoverQuorumConfig::default_48k();
    cfg.heartbeat_timeout_ticks = 2;
    cfg.suspect_threshold_ticks = 1;
    cfg.recovery_healthy_windows = 2;
    cfg.crossfade_frames = 16;
    cfg.policy = SwitchPolicy::AutoSticky;

    let mut dsp = LiveFailoverQuorumDsp::new(cfg)?;
    let _ = dsp.ingest_heartbeat_tick(true, 1, true, 1);
    let _ = dsp.ingest_heartbeat_tick(false, 1, true, 2);
    let _ = dsp.ingest_heartbeat_tick(false, 1, true, 3);
    assert_eq!(dsp.snapshot().active_node, QuorumNode::StandbyB);

    let _ = dsp.ingest_heartbeat_tick(true, 2, true, 4);
    let _ = dsp.ingest_heartbeat_tick(true, 3, true, 5);
    assert_eq!(dsp.snapshot().primary_health, NodeHealth::Healthy);
    assert_eq!(dsp.snapshot().active_node, QuorumNode::StandbyB);

    let _ = dsp.ingest_heartbeat_tick(false, 3, false, 5);
    let mute_state = dsp.ingest_heartbeat_tick(false, 3, false, 5);
    assert_eq!(mute_state, ActiveOutputState::MutedBothDown);

    let mut prev = 0.0_f32;
    let mut step_idx = 0u32;
    while step_idx < 32 {
        let out = dsp.process_sample(1.0, 1.0);
        if step_idx > 0 {
            assert!((out - prev).abs() <= 0.15);
        }
        prev = out;
        step_idx += 1;
    }
    let snap = dsp.snapshot();
    assert_eq!(snap.active_state, ActiveOutputState::MutedBothDown);
    assert_eq!(snap.gain_a, 0.0);
    assert_eq!(snap.gain_b, 0.0);
    assert!(snap.mute_frames >= 16);
    assert_eq!(
        dsp.set_policy(SwitchPolicy::LockPrimaryA),
        Err(FailoverQuorumError::InvalidNodeLock)
    );
    Ok(())
}

#[test]
fn anti_pop_crossfade_and_sanitize_block() -> Result<(), FailoverQuorumError> {
    let mut cfg = FailoverQuorumConfig::default_48k();
    cfg.heartbeat_timeout_ticks = 2;
    cfg.suspect_threshold_ticks = 1;
    cfg.recovery_healthy_windows = 2;
    cfg.crossfade_frames = 64;

    let mut dsp = LiveFailoverQuorumDsp::new(cfg)?;
    let _ = dsp.ingest_heartbeat_tick(true, 1, true, 1);

    let mut in_a = [0.0_f32; 128];
    let mut in_b = [0.0_f32; 128];
    let mut out = [0.0_f32; 128];
    let mut i = 0usize;
    while i < 128 {
        let phase = 2.0 * core::f32::consts::PI * 1000.0 * (i as f32) / 48_000.0;
        let sample = phase.sin() * 0.5;
        in_a[i] = sample;
        in_b[i] = sample;
        i += 1;
    }

    let _ = dsp.ingest_heartbeat_tick(false, 1, true, 2);
    let _ = dsp.ingest_heartbeat_tick(false, 1, true, 3);
    dsp.process_block(&in_a, &in_b, &mut out)?;

    assert!(dsp.snapshot().peak_step_delta < 0.08);
    assert_eq!(dsp.snapshot().active_state, ActiveOutputState::StandbyB);

    let bad_a = [f32::NAN, f32::INFINITY, 1.0e-35_f32, 0.25_f32];
    let bad_b = [f32::NEG_INFINITY, 0.5_f32, 1.0e-35_f32, 0.25_f32];
    let mut clean = [0.0_f32; 4];
    dsp.process_block(&bad_a, &bad_b, &mut clean)?;
    assert_eq!(clean[0], 0.0);
    assert_eq!(clean[1], 0.5);
    assert_eq!(clean[2], 0.0);
    assert_eq!(clean[3], 0.25);
    assert!(dsp.snapshot().sanitized_sample_count >= 4);

    let short = [0.0_f32; 2];
    assert_eq!(
        dsp.process_block(&bad_a, &bad_b, &mut [0.0_f32; 2]),
        Err(FailoverQuorumError::InvalidBufferLength)
    );
    assert_eq!(
        dsp.process_block(&short, &bad_b, &mut clean),
        Err(FailoverQuorumError::InvalidBufferLength)
    );

    dsp.reset();
    assert_eq!(dsp.snapshot().switch_count, 0);
    assert_eq!(dsp.snapshot().sanitized_sample_count, 0);
    assert_eq!(dsp.snapshot().active_state, ActiveOutputState::PrimaryA);
    Ok(())
}

#[test]
fn lock_standby_and_deterministic_replay() -> Result<(), FailoverQuorumError> {
    let mut cfg = FailoverQuorumConfig::default_48k();
    cfg.policy = SwitchPolicy::LockStandbyB;
    cfg.crossfade_frames = 8;

    let mut d1 = LiveFailoverQuorumDsp::new(cfg)?;
    let mut d2 = LiveFailoverQuorumDsp::new(cfg)?;

    let mut idx = 0usize;
    while idx < 16 {
        let a = ((idx as f32) * 0.1).sin();
        let b = ((idx as f32) * 0.2).cos();
        assert_eq!(d1.process_sample(a, b), d2.process_sample(a, b));
        idx += 1;
    }
    assert_eq!(d1.snapshot(), d2.snapshot());
    assert_eq!(d1.snapshot().active_node, QuorumNode::StandbyB);
    Ok(())
}
