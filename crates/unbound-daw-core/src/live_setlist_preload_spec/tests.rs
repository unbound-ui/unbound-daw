use super::{
    AuditEventKind, CuePoint, DEFAULT_MAX_AUDIT_EVENTS, PlaybackSwitchPhase, PreemptionPolicy,
    PreloadBudgetConfig, PreloadRole, PreloadSlotState, PreloadSpecError, RollbackReason,
    SetlistPreloadStateMachine, SetlistTrackSpec, SwitchQuantizeMode, TransportPosition,
};

fn sample_track(id: &str, mem_bytes: u64, priority: u8, duration_beats: u64) -> SetlistTrackSpec {
    SetlistTrackSpec {
        track_id: id.to_string(),
        title: format!("曲目-{id}"),
        memory_bytes: mem_bytes,
        tempo_bpm_milli: 120_000,
        beats_per_bar: 4,
        duration_beats,
        priority,
        cue_points: vec![
            CuePoint {
                id: String::from("cue-intro"),
                label: String::from("前奏结束"),
                beat_position: 16,
                bar_index: 4,
                is_transition_safe: true,
            },
            CuePoint {
                id: String::from("cue-chorus"),
                label: String::from("副歌切换点"),
                beat_position: 32,
                bar_index: 8,
                is_transition_safe: true,
            },
        ],
    }
}

fn base_config() -> PreloadBudgetConfig {
    PreloadBudgetConfig {
        current_slot_cap_bytes: 100,
        next_slot_cap_bytes: 100,
        reserve_pool_cap_bytes: 150,
        total_memory_cap_bytes: 300,
        reserve_lookahead_count: 2,
        default_crossfade_ms: 250,
        max_audit_events: DEFAULT_MAX_AUDIT_EVENTS,
        preemption_policy: PreemptionPolicy::PreemptReserveFirst,
        rollback_on_failure: true,
    }
}

#[test]
fn initializes_window_and_respects_memory_caps() {
    let tracks = vec![
        sample_track("t1", 80, 10, 64),
        sample_track("t2", 70, 9, 64),
        sample_track("t3", 60, 5, 64),
        sample_track("t4", 60, 3, 64),
    ];
    let machine = SetlistPreloadStateMachine::new(tracks, base_config(), "t1", 0);
    assert!(machine.is_ok());
    let Ok(machine) = machine else {
        return;
    };

    assert_eq!(machine.current_track_id(), Some("t1"));
    assert_eq!(machine.next_track_id(), Some("t2"));
    assert_eq!(
        machine.slot("t1").map(|s| s.role),
        Some(PreloadRole::Current)
    );
    assert_eq!(
        machine.slot("t1").map(|s| s.state),
        Some(PreloadSlotState::Active)
    );
    assert_eq!(machine.slot("t2").map(|s| s.role), Some(PreloadRole::Next));
    assert_eq!(
        machine.slot("t3").map(|s| s.role),
        Some(PreloadRole::Reserve)
    );
    assert_eq!(
        machine.slot("t4").map(|s| s.role),
        Some(PreloadRole::Reserve)
    );

    let snap = machine.memory_snapshot();
    assert_eq!(snap.current_used_bytes, 80);
    assert_eq!(snap.next_used_bytes, 70);
    assert_eq!(snap.reserve_used_bytes, 120);
    assert_eq!(snap.total_used_bytes, 270);
    assert!(machine.verify_invariants().is_ok());
}

#[test]
fn evicts_lowest_priority_reserve_when_budget_is_tight() {
    let mut config = base_config();
    config.reserve_pool_cap_bytes = 90;
    config.total_memory_cap_bytes = 220;
    let tracks = vec![
        sample_track("t1", 60, 10, 64),
        sample_track("t2", 60, 8, 64),
        sample_track("t3", 60, 2, 64),
        sample_track("t4", 60, 9, 64),
    ];
    let Ok(mut machine) = SetlistPreloadStateMachine::new(tracks, config, "t1", 0) else {
        assert!(false);
        return;
    };

    let pos = TransportPosition {
        track_id: String::from("t1"),
        current_beat: 4,
        current_bar: 1,
        beat_in_bar: 0,
        timestamp_ms: 100,
    };
    let req = machine.request_switch(
        "t4",
        SwitchQuantizeMode::NextBarBoundary,
        &pos,
        Some(300),
        None,
    );
    assert!(req.is_ok());
    let snap = machine.memory_snapshot();
    assert!(snap.total_used_bytes <= 220);
    assert_eq!(machine.slot("t4").map(|s| s.role), Some(PreloadRole::Next));
    assert_eq!(
        machine.slot("t3").map(|s| s.role),
        Some(PreloadRole::Evicted)
    );
    assert!(snap.evicted_count >= 1);
    assert!(machine.verify_invariants().is_ok());
}

#[test]
fn bar_boundary_and_cue_point_quantization_switch_commit() {
    let tracks = vec![
        sample_track("t1", 50, 10, 64),
        sample_track("t2", 50, 10, 64),
        sample_track("t3", 50, 5, 64),
    ];
    let Ok(mut machine) = SetlistPreloadStateMachine::new(tracks, base_config(), "t1", 0) else {
        assert!(false);
        return;
    };

    let ready = machine.advance_preload_progress("t2", 1000, 50);
    assert_eq!(ready, Ok(PreloadSlotState::Ready));

    let pos = TransportPosition {
        track_id: String::from("t1"),
        current_beat: 13,
        current_bar: 3,
        beat_in_bar: 1,
        timestamp_ms: 100,
    };
    let Ok(plan) = machine.request_switch(
        "t2",
        SwitchQuantizeMode::NextCuePoint,
        &pos,
        None,
        Some("cue-chorus"),
    ) else {
        assert!(false);
        return;
    };
    assert_eq!(plan.target_beat, 32);
    assert_eq!(plan.target_cue_id.as_deref(), Some("cue-chorus"));

    let tick_early = TransportPosition {
        current_beat: 20,
        timestamp_ms: 200,
        ..pos.clone()
    };
    assert_eq!(
        machine.evaluate_transport_tick(&tick_early),
        Ok(PlaybackSwitchPhase::Armed)
    );

    let tick_hit = TransportPosition {
        current_beat: 32,
        timestamp_ms: 300,
        ..pos
    };
    assert_eq!(
        machine.evaluate_transport_tick(&tick_hit),
        Ok(PlaybackSwitchPhase::Crossfading)
    );

    let committed = machine.commit_switch(550);
    assert_eq!(committed, Ok(String::from("t2")));
    assert_eq!(machine.current_track_id(), Some("t2"));
    assert_eq!(
        machine.slot("t1").map(|s| s.state),
        Some(PreloadSlotState::Cooldown)
    );
    assert_eq!(
        machine.slot("t2").map(|s| s.state),
        Some(PreloadSlotState::Active)
    );
    assert!(machine.verify_invariants().is_ok());
}

#[test]
fn track_skip_preemption_respects_policy() {
    let mut reject_cfg = base_config();
    reject_cfg.preemption_policy = PreemptionPolicy::RejectIfActiveSwitching;
    let tracks = vec![
        sample_track("t1", 50, 10, 64),
        sample_track("t2", 50, 8, 64),
        sample_track("t3", 50, 6, 64),
    ];
    let Ok(mut strict_machine) =
        SetlistPreloadStateMachine::new(tracks.clone(), reject_cfg, "t1", 0)
    else {
        assert!(false);
        return;
    };
    let pos = TransportPosition {
        track_id: String::from("t1"),
        current_beat: 5,
        current_bar: 1,
        beat_in_bar: 1,
        timestamp_ms: 100,
    };
    assert!(
        strict_machine
            .request_switch("t2", SwitchQuantizeMode::NextBarBoundary, &pos, None, None)
            .is_ok()
    );
    let err = strict_machine.request_switch(
        "t3",
        SwitchQuantizeMode::Immediate,
        &TransportPosition {
            timestamp_ms: 120,
            ..pos.clone()
        },
        None,
        None,
    );
    assert!(matches!(
        err,
        Err(PreloadSpecError::SwitchAlreadyInProgress { .. })
    ));

    let Ok(mut preempt_machine) = SetlistPreloadStateMachine::new(tracks, base_config(), "t1", 0)
    else {
        assert!(false);
        return;
    };
    assert!(
        preempt_machine
            .request_switch("t2", SwitchQuantizeMode::NextBarBoundary, &pos, None, None)
            .is_ok()
    );
    let preempt = preempt_machine.request_switch(
        "t3",
        SwitchQuantizeMode::NextBeat,
        &TransportPosition {
            timestamp_ms: 150,
            ..pos
        },
        Some(100),
        None,
    );
    assert!(preempt.is_ok());
    let Ok(plan) = preempt else {
        return;
    };
    assert!(plan.is_preemption);
    assert_eq!(plan.to_track_id, "t3");
    assert_eq!(plan.target_beat, 6);
    assert!(
        preempt_machine
            .audit_events()
            .iter()
            .any(|e| e.kind == AuditEventKind::SwitchPreempted)
    );
}

#[test]
fn rollback_protection_on_unready_and_failed_target() {
    let tracks = vec![
        sample_track("t1", 50, 10, 64),
        sample_track("t2", 50, 8, 64),
        sample_track("t3", 50, 6, 64),
    ];
    let Ok(mut machine) = SetlistPreloadStateMachine::new(tracks, base_config(), "t1", 0) else {
        assert!(false);
        return;
    };
    let pos = TransportPosition {
        track_id: String::from("t1"),
        current_beat: 7,
        current_bar: 1,
        beat_in_bar: 3,
        timestamp_ms: 100,
    };
    assert!(
        machine
            .request_switch("t2", SwitchQuantizeMode::NextBarBoundary, &pos, None, None)
            .is_ok()
    );
    let hit = TransportPosition {
        current_beat: 8,
        timestamp_ms: 200,
        ..pos.clone()
    };
    assert_eq!(
        machine.evaluate_transport_tick(&hit),
        Ok(PlaybackSwitchPhase::RolledBack)
    );
    assert_eq!(machine.current_track_id(), Some("t1"));
    assert_eq!(
        machine.slot("t1").map(|s| s.state),
        Some(PreloadSlotState::Active)
    );

    assert!(
        machine
            .request_switch(
                "t3",
                SwitchQuantizeMode::EndOfSong,
                &TransportPosition {
                    timestamp_ms: 250,
                    ..pos
                },
                None,
                None,
            )
            .is_ok()
    );
    assert!(machine.mark_track_failed("t3", 503, 300).is_ok());
    assert!(machine.pending_switch().is_none());
    assert_eq!(machine.current_track_id(), Some("t1"));
    assert!(
        machine
            .audit_events()
            .iter()
            .any(|e| e.kind == AuditEventKind::SwitchRolledBack)
    );
    assert!(machine.verify_invariants().is_ok());
}

#[test]
fn deterministic_digest_matches_across_identical_runs() {
    let tracks = vec![
        sample_track("t1", 50, 10, 64),
        sample_track("t2", 50, 9, 64),
        sample_track("t3", 50, 7, 64),
    ];
    let run = || -> Result<u64, PreloadSpecError> {
        let mut machine = SetlistPreloadStateMachine::new(tracks.clone(), base_config(), "t1", 0)?;
        let _ = machine.advance_preload_progress("t2", 500, 10)?;
        let _ = machine.advance_preload_progress("t2", 1000, 20)?;
        let pos = TransportPosition {
            track_id: String::from("t1"),
            current_beat: 4,
            current_bar: 1,
            beat_in_bar: 0,
            timestamp_ms: 30,
        };
        let _ =
            machine.request_switch("t2", SwitchQuantizeMode::NextBarBoundary, &pos, None, None)?;
        let _ = machine.rollback_switch(RollbackReason::ManualAbort, 40)?;
        Ok(machine.state_digest())
    };
    let d1 = run();
    let d2 = run();
    assert!(d1.is_ok());
    assert_eq!(d1, d2);
}

#[test]
fn chinese_error_messages_and_monotonic_timestamp_guard() {
    let tracks = vec![sample_track("t1", 50, 10, 64)];
    let Ok(mut machine) = SetlistPreloadStateMachine::new(tracks, base_config(), "t1", 500) else {
        assert!(false);
        return;
    };
    let err = machine.refresh_preload_window(499);
    assert!(matches!(
        err,
        Err(PreloadSpecError::InvalidTimestamp { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("时间戳"));
    }
    let bad_empty = SetlistPreloadStateMachine::new(Vec::new(), base_config(), "t1", 0);
    assert!(matches!(bad_empty, Err(PreloadSpecError::EmptySetlist)));
    if let Err(e) = bad_empty {
        assert!(e.to_string().contains("演出曲目单"));
    }
}
