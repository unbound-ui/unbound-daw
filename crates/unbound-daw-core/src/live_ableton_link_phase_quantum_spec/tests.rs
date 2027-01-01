use super::*;

#[test]
fn test_clock_offset_estimation_and_filter_modes() {
    let mut session = match LinkPhaseQuantumSession::new(
        120.0,
        4.0,
        0,
        TempoSlewConfig::default_live(),
        ClockFilterMode::Median,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "会话初始化失败: {}", err);
            return;
        }
    };
    assert!(session.register_peer("peer-a", 1_000_000).is_ok());

    let samples = [
        ClockExchangeSample {
            client_send_us: 1_000_000,
            peer_recv_us: 1_005_000,
            peer_send_us: 1_006_000,
            client_recv_us: 1_009_000,
        },
        ClockExchangeSample {
            client_send_us: 2_000_000,
            peer_recv_us: 2_004_500,
            peer_send_us: 2_005_500,
            client_recv_us: 2_008_500,
        },
        ClockExchangeSample {
            client_send_us: 3_000_000,
            peer_recv_us: 3_020_000,
            peer_send_us: 3_021_000,
            client_recv_us: 3_025_000,
        },
    ];

    for sample in samples {
        assert!(session.record_clock_sample("peer-a", sample).is_ok());
    }

    let peer = match session.peer_state("peer-a") {
        Some(p) => p,
        None => {
            assert!(false, "未找到节点 peer-a");
            return;
        }
    };
    assert_eq!(peer.filtered_offset_us, 1_000);
    assert_eq!(peer.min_rtt_us, 7_500);
    assert_eq!(peer.to_local_time(5_001_000), 5_000_000);
    assert_eq!(peer.to_peer_time(5_000_000), 5_001_000);

    let timeout_sample = ClockExchangeSample {
        client_send_us: 4_000_000,
        peer_recv_us: 4_100_000,
        peer_send_us: 4_100_500,
        client_recv_us: 4_250_000,
    };
    assert!(matches!(
        session.record_clock_sample("peer-a", timeout_sample),
        Err(LinkPhaseQuantumError::RoundTripTimeout { .. })
    ));
    let peer_after = match session.peer_state("peer-a") {
        Some(p) => p,
        None => {
            assert!(false, "未找到节点 peer-a");
            return;
        }
    };
    assert_eq!(peer_after.rejected_samples, 1);
}

#[test]
fn test_quantum_phase_alignment_and_tempo_continuity() {
    let mut anchor = match TimelineAnchor::new(120.0, 4.0, 0, 0.0, true) {
        Ok(a) => a,
        Err(err) => {
            assert!(false, "时间轴初始化失败: {}", err);
            return;
        }
    };
    assert!((anchor.beat_at_time(1_000_000) - 2.0).abs() < 1e-9);
    let phase = match anchor.phase_at_time(1_500_000, 4.0) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "相位计算失败: {}", err);
            return;
        }
    };
    assert!((phase - 3.0).abs() < 1e-9);
    assert_eq!(anchor.bar_index_at_time(2_500_000), 1);

    let beat_before = anchor.beat_at_time(1_000_000);
    assert!(anchor.set_tempo_preserving_beat(150.0, 1_000_000).is_ok());
    let beat_after = anchor.beat_at_time(1_000_000);
    assert!((beat_before - beat_after).abs() < 1e-9);

    let aligned = match anchor.request_beat_at_time(0.0, 1_400_000, 4.0) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "相位对齐请求失败: {}", err);
            return;
        }
    };
    assert!((wrap_phase(aligned, 4.0) - 0.0).abs() < 1e-9);
    assert!((shortest_phase_delta(3.5, 0.25, 4.0) - 0.75).abs() < 1e-9);
    assert!((shortest_phase_delta(0.25, 3.5, 4.0) + 0.75).abs() < 1e-9);
}

#[test]
fn test_quantized_bar_trigger_windows() {
    let mut session = match LinkPhaseQuantumSession::new(
        120.0,
        4.0,
        0,
        TempoSlewConfig::default_live(),
        ClockFilterMode::TrimmedMean,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "会话初始化失败: {}", err);
            return;
        }
    };
    let start_trigger = match session.schedule_quantized_trigger(
        TriggerAction::StartPlayback,
        QuantizeGrid::Bar1,
        500_000,
        20_000,
        30_000,
    ) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "触发调度失败: {}", err);
            return;
        }
    };
    assert!((start_trigger.target_beat - 4.0).abs() < 1e-9);
    assert_eq!(start_trigger.target_time_us, 2_000_000);
    assert!(session.poll_triggers(1_900_000).is_empty());
    assert!(!session.anchor().is_playing);

    let fired = session.poll_triggers(1_995_000);
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].trigger_id, start_trigger.trigger_id);
    assert_eq!(fired[0].status, TriggerStatus::Fired);
    assert!(session.anchor().is_playing);

    let stop_trigger = match session.schedule_quantized_trigger(
        TriggerAction::StopPlayback,
        QuantizeGrid::Beat1,
        2_100_000,
        10_000,
        10_000,
    ) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "停止触发调度失败: {}", err);
            return;
        }
    };
    assert!(session.poll_triggers(2_600_000).is_empty());
    let missed = session.trigger_window(stop_trigger.trigger_id);
    assert_eq!(missed.map(|w| w.status), Some(TriggerStatus::Missed));
    assert!(matches!(
        session.cancel_trigger(stop_trigger.trigger_id),
        Err(LinkPhaseQuantumError::TriggerAlreadyResolved(_))
    ));
}

#[test]
fn test_tempo_smooth_slew_and_jump_clamp() {
    let mut session = match LinkPhaseQuantumSession::new(
        120.0,
        4.0,
        0,
        TempoSlewConfig::default_live(),
        ClockFilterMode::LowestRtt,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "会话初始化失败: {}", err);
            return;
        }
    };
    let smooth = match session.apply_tempo_and_phase_slew(122.0, 0.05, 1_000_000, 1_000_000) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "平滑追赶失败: {}", err);
            return;
        }
    };
    assert_eq!(smooth.mode, SyncConvergenceMode::SmoothSlew);
    assert!(!smooth.tempo_clamped);
    assert!(!smooth.phase_clamped);
    assert!(smooth.next_tempo_bpm > 122.0);

    let clamped = match session.apply_tempo_and_phase_slew(220.0, 3.0, 500_000, 1_500_000) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "异常钳位测试失败: {}", err);
            return;
        }
    };
    assert_eq!(clamped.mode, SyncConvergenceMode::JumpClamped);
    assert!(clamped.tempo_clamped);
    assert!(clamped.phase_clamped);
    assert!(session.snapshot(1_500_000).total_anomaly_clamps >= 1);

    let snap =
        match session.apply_tempo_and_phase_slew(clamped.next_tempo_bpm, 1.2, 500_000, 2_000_000) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "硬对齐测试失败: {}", err);
                return;
            }
        };
    assert_eq!(snap.mode, SyncConvergenceMode::HardSnap);
    assert!((snap.applied_phase_delta - 1.2).abs() < 1e-9);
}

#[test]
fn test_peer_consensus_pruning_and_deterministic_digest() {
    let mut session = match LinkPhaseQuantumSession::new(
        120.0,
        4.0,
        0,
        TempoSlewConfig::default_live(),
        ClockFilterMode::Median,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "会话初始化失败: {}", err);
            return;
        }
    };
    assert!(session.register_peer("node-b", 1_000_000).is_ok());
    assert!(session.register_peer("node-a", 1_000_000).is_ok());
    assert!(
        session
            .update_peer_timeline("node-a", 1_000_000, 2.0, 124.0, 4.0, true)
            .is_ok()
    );
    assert!(
        session
            .update_peer_timeline("node-b", 1_000_000, 2.0, 128.0, 4.0, true)
            .is_ok()
    );
    assert!((session.consensus_tempo_bpm() - 124.0).abs() < 1e-9);

    let snap_1 = session.snapshot(1_000_000);
    let snap_2 = session.snapshot(1_000_000);
    assert_eq!(snap_1.digest_fnv1a64, snap_2.digest_fnv1a64);
    assert_eq!(snap_1.active_peer_count, 2);

    let pruned = session.prune_stale_peers(7_000_000);
    assert_eq!(pruned.len(), 2);
    assert!(session.peer_ids().is_empty());
}

#[test]
fn test_chinese_error_and_label_messages() {
    let err = LinkPhaseQuantumError::InvalidTempo(5.0);
    assert!(err.message_zh().contains("速度"));
    assert!(format!("{}", err).contains("BPM"));
    assert_eq!(ClockFilterMode::Median.label_zh(), "中位数滤波");
    assert_eq!(QuantizeGrid::Bar1.label_zh(), "一小节对齐");
    assert_eq!(TriggerAction::LaunchScene.label_zh(), "触发场景");
    assert_eq!(TriggerStatus::Armed.label_zh(), "待触发");
    assert_eq!(
        SyncConvergenceMode::JumpClamped.label_zh(),
        "异常跳变已钳位"
    );
    assert!(matches!(
        TimelineAnchor::new(f64::NAN, 4.0, 0, 0.0, false),
        Err(LinkPhaseQuantumError::InvalidTempo(_))
    ));
    assert!(matches!(
        TimelineAnchor::new(120.0, 0.5, 0, 0.0, false),
        Err(LinkPhaseQuantumError::InvalidQuantum(_))
    ));
}
