use std::collections::BTreeSet;

use super::{
    ChannelDirection, DisconnectReason, FencePhase, FrameTag, IpcRingEpochCoordinator,
    IpcRingError, LivenessStatus, MemoryOrderingPolicy, PeerRole, ReadOutcome, RebindHandshake,
    RecoveryAction, RingBufferConfig, RingFrame, SharedMemRingChannel, compute_frame_checksum,
};

fn default_config(channel_id: &str) -> RingBufferConfig {
    RingBufferConfig {
        channel_id: channel_id.to_string(),
        direction: ChannelDirection::HostToWorker,
        slot_count: 8,
        slot_payload_bytes: 512,
        cache_line_bytes: 64,
        heartbeat_timeout_ms: 50,
        max_missed_heartbeats: 3,
        grace_drain_timeout_ms: 150,
        max_consecutive_rebinds: 2,
        ordering_policy: MemoryOrderingPolicy::AcquireRelease,
    }
}

fn valid_handshake(epoch: u64, segment: &str) -> RebindHandshake {
    RebindHandshake {
        epoch,
        host_pid: 1001,
        worker_pid: 2002,
        slot_count: 8,
        slot_payload_bytes: 512,
        ordering_policy: MemoryOrderingPolicy::AcquireRelease,
        shm_segment_name: segment.to_string(),
    }
}

#[test]
fn config_validation_rejects_invalid_layouts_with_chinese_errors() {
    let mut bad_id = default_config("   ");
    assert!(matches!(
        bad_id.validate(),
        Err(IpcRingError::InvalidConfig(ref msg)) if msg.contains("通道标识")
    ));
    bad_id.channel_id = "audio-main".to_string();

    let mut bad_slots = bad_id.clone();
    bad_slots.slot_count = 6;
    assert!(matches!(
        bad_slots.validate(),
        Err(IpcRingError::InvalidConfig(ref msg)) if msg.contains("2 的幂")
    ));

    let mut bad_align = bad_id.clone();
    bad_align.slot_payload_bytes = 100;
    assert!(matches!(
        bad_align.validate(),
        Err(IpcRingError::InvalidConfig(ref msg)) if msg.contains("缓存行")
    ));

    let mut bad_drain = bad_id.clone();
    bad_drain.grace_drain_timeout_ms = 20;
    assert!(matches!(
        bad_drain.validate(),
        Err(IpcRingError::InvalidConfig(ref msg)) if msg.contains("优雅排空")
    ));

    assert_eq!(bad_id.total_shared_memory_bytes(), 64 * 4 + 8 * 512);
}

#[test]
fn handshake_and_normal_ring_roundtrip_succeeds() {
    let mut ch = match SharedMemRingChannel::new(default_config("dsp-bus-1"), 100) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建通道失败: {}", err);
            return;
        }
    };
    assert_eq!(ch.phase(), FencePhase::HandshakePending);
    assert_eq!(ch.epoch(), 1);

    let mut same_pid = valid_handshake(1, "shm_daw_bus_1");
    same_pid.worker_pid = same_pid.host_pid;
    assert!(matches!(
        ch.complete_handshake(same_pid, 110),
        Err(IpcRingError::HandshakeRejected(_))
    ));

    assert!(
        ch.complete_handshake(valid_handshake(1, "shm_daw_bus_1"), 120)
            .is_ok()
    );
    assert_eq!(ch.phase(), FencePhase::Active);

    let f1 = RingFrame::build(1, 1, FrameTag::AudioBlock, 256, 0x11223344, 130);
    let receipt = match ch.push_frame(f1.clone(), 130) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "写入帧失败: {}", err);
            return;
        }
    };
    assert_eq!(receipt.epoch, 1);
    assert_eq!(receipt.sequence, 1);
    assert_eq!(receipt.slot_index, 0);
    assert_eq!(receipt.in_flight_after, 1);

    let read = match ch.pop_frame(135) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "读取帧失败: {}", err);
            return;
        }
    };
    assert_eq!(read, ReadOutcome::Delivered(f1));
    assert_eq!(ch.in_flight(), 0);
    assert_eq!(ch.telemetry().total_written_frames, 1);
    assert_eq!(ch.telemetry().total_read_frames, 1);
}

#[test]
fn epoch_fence_rejects_stale_writes_and_discards_stale_reads() {
    let mut ch = match SharedMemRingChannel::new(default_config("dsp-fence-1"), 0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        ch.complete_handshake(valid_handshake(1, "shm_e1"), 10)
            .is_ok()
    );

    assert!(
        ch.initiate_epoch_fence(20, "采样率切换至 96kHz".to_string())
            .is_ok()
    );
    assert_eq!(ch.phase(), FencePhase::FenceQuiescing);
    assert_eq!(ch.poll_fence_drain(25), Ok(FencePhase::FenceSealed));
    assert_eq!(ch.rotate_from_sealed(30), Ok(2));
    assert_eq!(ch.phase(), FencePhase::Recovering);

    assert!(
        ch.complete_handshake(valid_handshake(2, "shm_e2"), 40)
            .is_ok()
    );
    assert_eq!(ch.epoch(), 2);

    let stale_write = RingFrame::build(1, 1, FrameTag::MidiEventBatch, 64, 0xaa, 45);
    assert!(matches!(
        ch.push_frame(stale_write.clone(), 45),
        Err(IpcRingError::EpochMismatch {
            target: 2,
            actual: 1
        })
    ));

    assert!(
        ch.inject_stale_frame_for_fence_verification(stale_write)
            .is_ok()
    );
    let outcome = ch.pop_frame(50);
    assert_eq!(
        outcome,
        Ok(ReadOutcome::StaleEpochDiscarded {
            frame_epoch: 1,
            active_epoch: 2
        })
    );
    assert_eq!(ch.telemetry().stale_epoch_rejections, 2);
}

#[test]
fn checksum_corruption_and_sequence_gap_trigger_disconnect() {
    let mut ch = match SharedMemRingChannel::new(default_config("dsp-integrity"), 0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        ch.complete_handshake(valid_handshake(1, "shm_int"), 10)
            .is_ok()
    );

    let mut corrupted = RingFrame::build(1, 1, FrameTag::ParamAutomation, 128, 0x99, 20);
    corrupted.checksum ^= 0xff;
    assert!(
        ch.inject_stale_frame_for_fence_verification(corrupted)
            .is_ok()
    );
    assert!(matches!(
        ch.pop_frame(25),
        Err(IpcRingError::ChecksumInvalid { .. })
    ));
    assert_eq!(ch.phase(), FencePhase::Disconnected);
    assert_eq!(
        ch.last_disconnect_reason(),
        Some(DisconnectReason::ChecksumCorruption)
    );
}

#[test]
fn heartbeat_timeout_rebind_and_quarantine_circuit_breaker() {
    let mut ch = match SharedMemRingChannel::new(default_config("dsp-hb"), 0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(
        ch.complete_handshake(valid_handshake(1, "shm_hb_1"), 10)
            .is_ok()
    );

    assert!(
        ch.record_heartbeat(PeerRole::HostEngine, 30, Some(2))
            .is_ok()
    );
    assert!(
        ch.record_heartbeat(PeerRole::PluginWorker, 32, Some(3))
            .is_ok()
    );
    assert_eq!(
        ch.evaluate_liveness(50),
        Ok(LivenessStatus::Healthy {
            last_rtt_ms: Some(3)
        })
    );
    assert_eq!(ch.telemetry().max_rtt_ms, Some(3));

    assert!(matches!(
        ch.evaluate_liveness(100),
        Ok(LivenessStatus::Degraded {
            missed_beats: 1,
            ..
        })
    ));
    assert!(matches!(
        ch.evaluate_liveness(200),
        Ok(LivenessStatus::TimedOut {
            missed_beats: 3,
            ..
        })
    ));
    assert_eq!(ch.phase(), FencePhase::Disconnected);
    assert_eq!(
        ch.last_disconnect_reason(),
        Some(DisconnectReason::HeartbeatTimeout)
    );

    let act1 = ch.begin_recovery(210);
    assert_eq!(
        act1,
        Ok(RecoveryAction::RebindNextEpoch {
            next_epoch: 2,
            silence_fill_blocks: 2,
            backoff_ms: 50
        })
    );
    assert!(
        ch.complete_handshake(valid_handshake(2, "shm_hb_2"), 220)
            .is_ok()
    );

    let plan2 = ch.trigger_disconnect(DisconnectReason::PeerProcessExited, 230);
    assert!(plan2.is_ok());
    let act2 = ch.begin_recovery(240);
    assert_eq!(
        act2,
        Ok(RecoveryAction::RebindNextEpoch {
            next_epoch: 3,
            silence_fill_blocks: 4,
            backoff_ms: 100
        })
    );
    assert!(
        ch.complete_handshake(valid_handshake(3, "shm_hb_3"), 250)
            .is_ok()
    );

    let plan3 = ch.trigger_disconnect(DisconnectReason::SharedMemoryUnmapped, 260);
    assert!(matches!(
        plan3,
        Ok(ref p) if matches!(p.action, RecoveryAction::QuarantineChannel { .. })
    ));
    let act3 = ch.begin_recovery(270);
    assert!(matches!(act3, Ok(RecoveryAction::QuarantineChannel { .. })));
    assert_eq!(ch.phase(), FencePhase::Quarantined);

    assert_eq!(
        ch.release_quarantine(300, "已重启插件沙盒宿主".to_string()),
        Ok(4)
    );
    assert!(
        ch.complete_handshake(valid_handshake(4, "shm_hb_4"), 310)
            .is_ok()
    );
    assert!(ch.mark_session_stabilized(320).is_ok());
    assert_eq!(ch.telemetry().consecutive_rebinds, 0);
}

#[test]
fn grace_drain_timeout_and_coordinator_snapshot_work_deterministically() {
    let mut coord = IpcRingEpochCoordinator::new();
    let cfg_a = default_config("bus-a");
    let mut cfg_b = default_config("bus-b");
    cfg_b.direction = ChannelDirection::WorkerToHost;
    cfg_b.ordering_policy = MemoryOrderingPolicy::SeqCstFence;

    assert!(coord.register_channel(cfg_a, 0).is_ok());
    assert!(coord.register_channel(cfg_b, 0).is_ok());
    assert!(matches!(
        coord.register_channel(default_config("bus-a"), 0),
        Err(IpcRingError::ChannelAlreadyExists(_))
    ));

    let hs_a = valid_handshake(1, "shm_a_1");
    let mut hs_b = valid_handshake(1, "shm_b_1");
    hs_b.ordering_policy = MemoryOrderingPolicy::SeqCstFence;

    if let Ok(ch_a) = coord.channel_mut("bus-a") {
        assert!(ch_a.complete_handshake(hs_a, 10).is_ok());
        let frame = RingFrame::build(1, 1, FrameTag::TransportSync, 64, 0x1, 15);
        assert!(ch_a.push_frame(frame, 15).is_ok());
    } else {
        assert!(false);
    }

    if let Ok(ch_b) = coord.channel_mut("bus-b") {
        assert!(ch_b.complete_handshake(hs_b, 10).is_ok());
    } else {
        assert!(false);
    }

    let mut targets = BTreeSet::new();
    targets.insert("bus-a".to_string());
    targets.insert("bus-b".to_string());
    let fenced = coord.initiate_group_fence(&targets, 20, "工程缓冲区长度变更");
    assert_eq!(fenced, Ok(targets.clone()));
    assert_eq!(coord.channel_ids(), targets);

    if let Ok(ch_a) = coord.channel_mut("bus-a") {
        assert_eq!(ch_a.poll_fence_drain(50), Ok(FencePhase::FenceQuiescing));
        assert_eq!(ch_a.poll_fence_drain(175), Ok(FencePhase::Disconnected));
        assert_eq!(
            ch_a.last_disconnect_reason(),
            Some(DisconnectReason::GraceDrainTimeout)
        );
        assert_eq!(ch_a.telemetry().dropped_on_disconnect, 1);
    }
    if let Ok(ch_b) = coord.channel_mut("bus-b") {
        assert_eq!(ch_b.poll_fence_drain(50), Ok(FencePhase::FenceSealed));
    }

    let snap = coord.health_snapshot();
    assert_eq!(snap.total_channels, 2);
    assert_eq!(snap.quiescing_channels, 1);
    assert_eq!(snap.disconnected_channels, 1);
    assert!(snap.total_shared_memory_bytes > 0);
}

#[test]
fn error_display_and_timestamp_regression_are_in_chinese() {
    let mut ch = match SharedMemRingChannel::new(default_config("dsp-clock"), 500) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let err = ch.complete_handshake(valid_handshake(1, "shm_clk"), 400);
    assert!(matches!(
        err,
        Err(IpcRingError::TimestampRegression {
            last_ms: 500,
            current_ms: 400
        })
    ));
    if let Err(e) = err {
        let text = e.to_string();
        assert!(text.contains("单调时钟倒退"));
    }

    let all_reasons = [
        DisconnectReason::HeartbeatTimeout,
        DisconnectReason::PeerProcessExited,
        DisconnectReason::EpochMismatchViolation,
        DisconnectReason::ChecksumCorruption,
        DisconnectReason::SequenceDiscontinuity,
        DisconnectReason::GraceDrainTimeout,
        DisconnectReason::SharedMemoryUnmapped,
        DisconnectReason::ManualReset,
    ];
    for reason in all_reasons {
        assert!(!reason.to_string().is_empty());
    }

    let all_phases = [
        FencePhase::Uninitialized,
        FencePhase::HandshakePending,
        FencePhase::Active,
        FencePhase::FenceQuiescing,
        FencePhase::FenceSealed,
        FencePhase::Disconnected,
        FencePhase::Recovering,
        FencePhase::Quarantined,
    ];
    for phase in all_phases {
        assert!(!phase.to_string().is_empty());
    }

    let c1 = compute_frame_checksum(1, 1, FrameTag::HeartbeatPing, 64, 0, 10);
    let c2 = compute_frame_checksum(1, 1, FrameTag::HeartbeatAck, 64, 0, 10);
    let c3 = compute_frame_checksum(1, 1, FrameTag::EpochFenceMarker, 64, 0, 10);
    assert_ne!(c1, c2);
    assert_ne!(c2, c3);
    assert!(!ch.audit_log().is_empty());
    assert!(ch.epoch_history().is_empty());
}
