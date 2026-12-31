use super::*;

fn make_cue(cue_id: &str, checksum: &str) -> CueManifest {
    let mut required = BTreeSet::new();
    required.insert("drums".to_string());
    required.insert("synth_pad".to_string());
    let mut preloaded = required.clone();
    preloaded.insert("click".to_string());
    CueManifest {
        cue_id: cue_id.to_string(),
        title: format!("现场场景-{}", cue_id),
        sample_rate_hz: 48_000,
        bit_depth: 24,
        channel_count: 16,
        frame_count: 48_000 * 180,
        checksum_hex: checksum.to_string(),
        required_tracks: required,
        preloaded_tracks: preloaded,
        latency_samples: 128,
        tempo_bpm_milli: 120_000,
    }
}

fn make_heartbeat(
    node_id: &str,
    role: NodeRole,
    timestamp_ms: u64,
    sequence: u64,
    cue_id: &str,
) -> HeartbeatSample {
    HeartbeatSample {
        node_id: node_id.to_string(),
        role,
        timestamp_ms,
        sequence,
        audio_block_jitter_us: 180,
        cpu_load_permille: 320,
        buffer_underruns: 0,
        active_cue_id: Some(cue_id.to_string()),
    }
}

fn setup_healthy_fsm() -> LiveRedundancyFsm {
    let policy = FailoverPolicy {
        heartbeat_timeout_ms: 1_000,
        hysteresis_fail_threshold: 3,
        hysteresis_recover_threshold: 2,
        min_switch_dwell_ms: 2_000,
        crossfade_ms: 20,
        sample_rate_hz: 48_000,
        ..FailoverPolicy::default()
    };
    let created = LiveRedundancyFsm::new(policy, "node-a", "node-b");
    assert!(created.is_ok());
    let mut fsm = match created {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败: {}", err);
            return LiveRedundancyFsm {
                policy: FailoverPolicy::default(),
                state: FsmState::SafeHold,
                active_role: NodeRole::Primary,
                primary: NodeStatus::new("fallback-a", NodeRole::Primary),
                standby: NodeStatus::new("fallback-b", NodeRole::Standby),
                active_tx: None,
                last_clock_ms: 0,
                last_switch_ms: None,
                next_tx_id: 1,
                next_audit_seq: 1,
                failover_count: 0,
                manual_switch_count: 0,
                scene_switch_count: 0,
                rollback_count: 0,
                timeout_count: 0,
                rejected_cue_count: 0,
                audit_log: VecDeque::new(),
            };
        }
    };

    let cue_a = make_cue("cue-01", "0123456789abcdef");
    assert!(
        fsm.register_preloaded_cue(NodeRole::Primary, cue_a.clone())
            .is_ok()
    );
    assert!(fsm.register_preloaded_cue(NodeRole::Standby, cue_a).is_ok());
    assert!(
        fsm.ingest_heartbeat(make_heartbeat(
            "node-a",
            NodeRole::Primary,
            100,
            1,
            "cue-01"
        ))
        .is_ok()
    );
    assert!(
        fsm.ingest_heartbeat(make_heartbeat(
            "node-b",
            NodeRole::Standby,
            100,
            1,
            "cue-01"
        ))
        .is_ok()
    );
    fsm
}

#[test]
fn policy_validation_rejects_zero_values() {
    let bad = FailoverPolicy {
        heartbeat_timeout_ms: 0,
        ..FailoverPolicy::default()
    };
    let res = LiveRedundancyFsm::new(bad, "a", "b");
    assert!(res.is_err());
    if let Err(err) = res {
        assert!(err.to_string().contains("心跳超时阈值"));
    }

    let same_id = LiveRedundancyFsm::new(FailoverPolicy::default(), "dup", "dup");
    assert!(same_id.is_err());
}

#[test]
fn cue_validation_and_parity_check() {
    let mut fsm = setup_healthy_fsm();

    let mut missing_track_cue = make_cue("cue-bad", "abcdef0123456789");
    missing_track_cue.preloaded_tracks.remove("drums");
    let err = fsm.register_preloaded_cue(NodeRole::Primary, missing_track_cue);
    assert!(err.is_err());
    if let Err(msg) = err {
        assert!(msg.to_string().contains("缺少必需预加载音轨"));
    }

    let bad_rate_cue = CueManifest {
        sample_rate_hz: 44_100,
        ..make_cue("cue-rate", "abcdef0123456789")
    };
    assert!(
        fsm.register_preloaded_cue(NodeRole::Standby, bad_rate_cue)
            .is_err()
    );

    let cue_p = make_cue("cue-02", "1111222233334444");
    let cue_s = make_cue("cue-02", "9999888877776666");
    assert!(fsm.register_preloaded_cue(NodeRole::Primary, cue_p).is_ok());
    assert!(fsm.register_preloaded_cue(NodeRole::Standby, cue_s).is_ok());
    let parity = fsm.verify_cue_parity("cue-02");
    assert!(parity.is_err());
    if let Err(msg) = parity {
        assert!(msg.to_string().contains("校验和不一致"));
    }
    assert_eq!(fsm.audit_summary().rejected_cue_count, 2);
}

#[test]
fn heartbeat_sequence_and_timestamp_monotonicity() {
    let mut fsm = setup_healthy_fsm();
    let stale_seq = fsm.ingest_heartbeat(make_heartbeat(
        "node-a",
        NodeRole::Primary,
        150,
        1,
        "cue-01",
    ));
    assert!(stale_seq.is_err());

    let backward_ts =
        fsm.ingest_heartbeat(make_heartbeat("node-a", NodeRole::Primary, 50, 2, "cue-01"));
    assert!(backward_ts.is_err());

    let unknown_node = fsm.ingest_heartbeat(make_heartbeat(
        "node-x",
        NodeRole::Primary,
        200,
        2,
        "cue-01",
    ));
    assert!(unknown_node.is_err());
}

#[test]
fn timeout_triggers_failover_after_hysteresis_and_click_free_crossfade() {
    let mut fsm = setup_healthy_fsm();

    assert!(
        fsm.ingest_heartbeat(make_heartbeat(
            "node-b",
            NodeRole::Standby,
            1_100,
            2,
            "cue-01"
        ))
        .is_ok()
    );
    let d1 = fsm.evaluate_tick(1_100, CrossfadeCurve::EqualPower);
    assert_eq!(
        d1,
        Ok(TickDecision::SuppressedByHysteresis {
            role: NodeRole::Primary,
            current_count: 1,
            threshold: 3,
        })
    );

    assert!(
        fsm.ingest_heartbeat(make_heartbeat(
            "node-b",
            NodeRole::Standby,
            1_200,
            3,
            "cue-01"
        ))
        .is_ok()
    );
    let d2 = fsm.evaluate_tick(1_200, CrossfadeCurve::EqualPower);
    assert_eq!(
        d2,
        Ok(TickDecision::SuppressedByHysteresis {
            role: NodeRole::Primary,
            current_count: 2,
            threshold: 3,
        })
    );

    assert!(
        fsm.ingest_heartbeat(make_heartbeat(
            "node-b",
            NodeRole::Standby,
            1_300,
            4,
            "cue-01"
        ))
        .is_ok()
    );
    let d3 = fsm.evaluate_tick(1_300, CrossfadeCurve::EqualPower);
    assert_eq!(
        d3,
        Ok(TickDecision::SwitchoverPrepared {
            tx_id: 1,
            to_role: NodeRole::Standby,
            reason: SwitchoverReason::HeartbeatTimeout,
        })
    );
    assert_eq!(fsm.state(), FsmState::PreparingSwitchover);

    assert!(fsm.arm_dual_buffers(1_305).is_ok());
    assert!(fsm.start_crossfade(1_310).is_ok());
    assert_eq!(fsm.state(), FsmState::Crossfading);

    let early_commit = fsm.commit_switchover_tx(1_320);
    assert!(early_commit.is_err());

    let mut prev_out = 1.0_f64;
    let mut prev_in = 0.0_f64;
    let total_samples = fsm.policy().crossfade_samples();
    let step = 64_u64;
    let mut pushed = 0_u64;
    while pushed < total_samples {
        let gains = fsm.advance_crossfade(step);
        assert!(gains.is_ok());
        if let Ok((out_g, in_g)) = gains {
            assert!(out_g <= prev_out + 1e-12);
            assert!(in_g + 1e-12 >= prev_in);
            assert!((out_g * out_g + in_g * in_g - 1.0).abs() < 1e-9);
            prev_out = out_g;
            prev_in = in_g;
        }
        pushed = pushed.saturating_add(step);
    }

    assert!((prev_out - 0.0).abs() < 1e-12);
    assert!((prev_in - 1.0).abs() < 1e-12);

    let committed = fsm.commit_switchover_tx(1_330);
    assert_eq!(committed, Ok(NodeRole::Standby));
    assert_eq!(fsm.active_role(), NodeRole::Standby);
    assert_eq!(fsm.state(), FsmState::DegradedSingleNode);
    assert_eq!(fsm.audit_summary().failover_count, 1);
}

#[test]
fn dwell_time_blocks_immediate_ping_pong_and_rollback_preserves_active_role() {
    let mut fsm = setup_healthy_fsm();
    let cue_2 = make_cue("cue-02", "aaaa1111bbbb2222");
    assert!(
        fsm.register_preloaded_cue(NodeRole::Primary, cue_2.clone())
            .is_ok()
    );
    assert!(fsm.register_preloaded_cue(NodeRole::Standby, cue_2).is_ok());

    let tx_id = fsm.begin_switchover_tx(
        NodeRole::Standby,
        "cue-02",
        SwitchoverReason::ManualFailover,
        200,
        CrossfadeCurve::RaisedCosine,
    );
    assert!(tx_id.is_ok());
    assert!(fsm.arm_dual_buffers(210).is_ok());
    assert!(fsm.start_crossfade(220).is_ok());
    let total = fsm.policy().crossfade_samples();
    assert!(fsm.advance_crossfade(total).is_ok());
    assert_eq!(fsm.commit_switchover_tx(240), Ok(NodeRole::Standby));

    let blocked = fsm.begin_switchover_tx(
        NodeRole::Primary,
        "cue-02",
        SwitchoverReason::Failback,
        500,
        CrossfadeCurve::Linear,
    );
    assert!(blocked.is_err());
    if let Err(msg) = blocked {
        assert!(msg.to_string().contains("防抖驻留时间未满"));
    }

    let allowed = fsm.begin_switchover_tx(
        NodeRole::Primary,
        "cue-02",
        SwitchoverReason::Failback,
        2_500,
        CrossfadeCurve::Linear,
    );
    assert!(allowed.is_ok());
    let rolled = fsm.rollback_switchover_tx(2_510, "现场临时取消回切");
    assert_eq!(rolled, Ok(NodeRole::Standby));
    assert_eq!(fsm.state(), FsmState::ActiveStandby);
    assert_eq!(fsm.audit_summary().rollback_count, 1);
}

#[test]
fn both_nodes_timed_out_enters_safe_hold() {
    let mut fsm = setup_healthy_fsm();
    let _ = fsm.evaluate_tick(1_500, CrossfadeCurve::EqualPower);
    let _ = fsm.evaluate_tick(1_600, CrossfadeCurve::EqualPower);
    let decision = fsm.evaluate_tick(1_700, CrossfadeCurve::EqualPower);
    assert!(matches!(decision, Ok(TickDecision::EnteredSafeHold { .. })));
    assert_eq!(fsm.state(), FsmState::SafeHold);
}

#[test]
fn deterministic_audit_digest_matches_across_replays() {
    let run_once = || {
        let mut fsm = setup_healthy_fsm();
        let _ = fsm.ingest_heartbeat(make_heartbeat(
            "node-a",
            NodeRole::Primary,
            900,
            2,
            "cue-01",
        ));
        let _ = fsm.ingest_heartbeat(make_heartbeat(
            "node-b",
            NodeRole::Standby,
            900,
            2,
            "cue-01",
        ));
        let _ = fsm.evaluate_tick(1_100, CrossfadeCurve::EqualPower);
        let _ = fsm.begin_switchover_tx(
            NodeRole::Standby,
            "cue-01",
            SwitchoverReason::SceneChange,
            1_200,
            CrossfadeCurve::EqualPower,
        );
        let _ = fsm.arm_dual_buffers(1_210);
        let _ = fsm.start_crossfade(1_220);
        let total = fsm.policy().crossfade_samples();
        let _ = fsm.advance_crossfade(total);
        let _ = fsm.commit_switchover_tx(1_240);
        fsm.audit_summary()
    };

    let s1 = run_once();
    let s2 = run_once();
    assert_eq!(s1, s2);
    assert_eq!(s1.digest_hex.len(), 16);
    assert_eq!(s1.scene_switch_count, 1);
}

#[test]
fn degraded_heartbeat_triggers_recovery_after_hysteresis() {
    let mut fsm = setup_healthy_fsm();
    let degraded_hb = HeartbeatSample {
        node_id: "node-a".to_string(),
        role: NodeRole::Primary,
        timestamp_ms: 200,
        sequence: 2,
        audio_block_jitter_us: 2_500,
        cpu_load_permille: 920,
        buffer_underruns: 3,
        active_cue_id: Some("cue-01".to_string()),
    };
    assert!(fsm.ingest_heartbeat(degraded_hb).is_ok());
    assert_eq!(
        fsm.node_status(NodeRole::Primary).health,
        NodeHealthState::Healthy
    );

    let degraded_hb2 = HeartbeatSample {
        timestamp_ms: 300,
        sequence: 3,
        ..make_heartbeat("node-a", NodeRole::Primary, 300, 3, "cue-01")
    };
    let degraded_hb2 = HeartbeatSample {
        cpu_load_permille: 950,
        ..degraded_hb2
    };
    let degraded_hb3 = HeartbeatSample {
        timestamp_ms: 400,
        sequence: 4,
        cpu_load_permille: 960,
        ..make_heartbeat("node-a", NodeRole::Primary, 400, 4, "cue-01")
    };
    assert!(fsm.ingest_heartbeat(degraded_hb2).is_ok());
    assert!(fsm.ingest_heartbeat(degraded_hb3).is_ok());
    assert_eq!(
        fsm.node_status(NodeRole::Primary).health,
        NodeHealthState::Degraded
    );

    assert!(
        fsm.ingest_heartbeat(make_heartbeat(
            "node-a",
            NodeRole::Primary,
            500,
            5,
            "cue-01"
        ))
        .is_ok()
    );
    assert_eq!(
        fsm.node_status(NodeRole::Primary).health,
        NodeHealthState::Degraded
    );
    assert!(
        fsm.ingest_heartbeat(make_heartbeat(
            "node-a",
            NodeRole::Primary,
            600,
            6,
            "cue-01"
        ))
        .is_ok()
    );
    assert_eq!(
        fsm.node_status(NodeRole::Primary).health,
        NodeHealthState::Healthy
    );
}
