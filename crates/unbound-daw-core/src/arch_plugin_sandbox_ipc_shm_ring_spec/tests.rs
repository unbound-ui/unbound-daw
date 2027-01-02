use std::collections::BTreeSet;

use super::{
    AudioSampleFormat, CompatibilityLevel, DeadlineBudgetConfig, DeadlineVerdict,
    DiagnosticSeverity, FallbackAudioMode, FallbackPolicy, FrameCompletionReport, FrameFlags,
    HandshakeResponse, ProtocolCapability, ProtocolCompatibilityAuditor, ProtocolDescriptor,
    ProtocolVersion, SandboxHealthFlag, SandboxIpcSession, SandboxLifecycleState, ShmDuplexLayout,
    ShmIpcError, ShmRingConfig, SlotState, WatchdogBackoffConfig, WatchdogHeartbeatFrame,
};

fn default_shm_config() -> ShmRingConfig {
    ShmRingConfig {
        sample_rate_hz: 48_000,
        block_frames: 256,
        input_channels: 2,
        output_channels: 2,
        sample_format: AudioSampleFormat::F32Planar,
        slot_count: 8,
        alignment_bytes: 64,
        control_header_bytes: 128,
    }
}

fn default_protocol_descriptor(version: ProtocolVersion) -> ProtocolDescriptor {
    let mut required = BTreeSet::new();
    required.insert(ProtocolCapability::DuplexAudioRing);
    required.insert(ProtocolCapability::WatchdogHeartbeat);
    required.insert(ProtocolCapability::ZeroCopyAligned64);

    let mut optional = BTreeSet::new();
    optional.insert(ProtocolCapability::InlineParameterDelta);
    optional.insert(ProtocolCapability::LatencyCompensationReport);
    optional.insert(ProtocolCapability::TailFlushControl);

    ProtocolDescriptor {
        version,
        layout_revision: 1,
        pointer_width_bits: 64,
        cache_line_bytes: 64,
        required_capabilities: required,
        optional_capabilities: optional,
    }
}

fn default_budget_config() -> DeadlineBudgetConfig {
    DeadlineBudgetConfig {
        soft_warning_permille: 700,
        hard_limit_permille: 920,
        ipc_overhead_reserve_us: 150,
        jitter_guard_us: 100,
        telemetry_window_size: 16,
    }
}

fn default_watchdog_config(policy: FallbackPolicy) -> WatchdogBackoffConfig {
    WatchdogBackoffConfig {
        heartbeat_interval_us: 5_000,
        max_missed_heartbeats: 3,
        consecutive_deadline_limit: 2,
        fallback_policy: policy,
        crossfade_ramp_samples: 64,
        base_backoff_ms: 100,
        backoff_multiplier: 2,
        max_backoff_ms: 1_000,
        max_restarts_in_window: 2,
        restart_window_ms: 60_000,
        stable_frames_to_recover: 2,
        stable_frames_to_reset_backoff: 4,
    }
}

#[test]
fn test_shm_duplex_layout_alignment_and_offsets() -> Result<(), String> {
    let cfg = default_shm_config();
    let layout = ShmDuplexLayout::compute(cfg).map_err(|e| format!("布局计算失败：{e}"))?;

    assert_eq!(layout.header_region.offset_bytes, 0);
    assert_eq!(layout.header_region.size_bytes % 64, 0);
    assert_eq!(
        layout.host_to_sandbox_ring.offset_bytes,
        layout.header_region.size_bytes
    );
    assert_eq!(layout.host_to_sandbox_ring.stride_bytes % 64, 0);
    assert_eq!(layout.sandbox_to_host_ring.stride_bytes % 64, 0);
    assert_eq!(layout.slot_mask, 7);
    assert_eq!(layout.input_slot_payload_bytes, 256 * 2 * 4);
    assert_eq!(layout.output_slot_payload_bytes, 256 * 2 * 4);
    assert_eq!(layout.block_period_us(), 5_333);
    assert_eq!(layout.slot_index_for_seq(10), 2);

    let h2s_slot3 = layout
        .slot_offset_host_to_sandbox(3)
        .map_err(|e| format!("上行槽位偏移计算失败：{e}"))?;
    let s2h_slot3 = layout
        .slot_offset_sandbox_to_host(3)
        .map_err(|e| format!("下行槽位偏移计算失败：{e}"))?;
    assert_eq!(h2s_slot3 % 64, 0);
    assert_eq!(s2h_slot3 % 64, 0);
    assert!(s2h_slot3 > h2s_slot3);
    assert!(layout.heartbeat_region.offset_bytes >= s2h_slot3);
    assert!(layout.total_shm_bytes > layout.heartbeat_region.offset_bytes);

    let out_of_bounds = layout.slot_offset_host_to_sandbox(8);
    assert!(matches!(
        out_of_bounds,
        Err(ShmIpcError::SlotIndexOutOfBounds {
            slot_index: 8,
            slot_count: 8
        })
    ));

    let mut bad_cfg = cfg;
    bad_cfg.slot_count = 6;
    let bad_err = ShmDuplexLayout::compute(bad_cfg);
    assert!(matches!(
        bad_err,
        Err(ShmIpcError::InvalidLayoutParam { .. })
    ));

    let f64_cfg = ShmRingConfig {
        sample_format: AudioSampleFormat::F64Planar,
        ..cfg
    };
    let f64_layout =
        ShmDuplexLayout::compute(f64_cfg).map_err(|e| format!("F64 布局计算失败：{e}"))?;
    assert_eq!(f64_layout.input_slot_payload_bytes, 256 * 2 * 8);
    assert_ne!(
        layout.layout_checksum_fnv64,
        f64_layout.layout_checksum_fnv64
    );
    Ok(())
}

#[test]
fn test_protocol_compatibility_auditor_matrix() -> Result<(), String> {
    let v120 = ProtocolVersion::current_default();
    let v110 = ProtocolVersion::new(1, 1, 0).map_err(|e| format!("版本构造失败：{e}"))?;
    let v200 = ProtocolVersion::new(2, 0, 0).map_err(|e| format!("版本构造失败：{e}"))?;

    assert!(ProtocolVersion::new(0, 0, 0).is_err());
    assert_eq!(format!("{v120}"), "1.2.0");

    let host = default_protocol_descriptor(v120);
    let sandbox_exact = default_protocol_descriptor(v120);
    let exact_report = ProtocolCompatibilityAuditor::audit(&host, &sandbox_exact);
    assert_eq!(exact_report.level, CompatibilityLevel::FullCompatible);
    assert_eq!(exact_report.negotiated_version, Some(v120));
    assert!(exact_report.missing_required_capabilities.is_empty());
    assert!(exact_report.downgraded_optional_capabilities.is_empty());
    assert_eq!(exact_report.level.label_zh(), "完全兼容");

    let mut sandbox_older = default_protocol_descriptor(v110);
    sandbox_older
        .optional_capabilities
        .remove(&ProtocolCapability::TailFlushControl);
    sandbox_older
        .optional_capabilities
        .insert(ProtocolCapability::CrashDumpRing);
    sandbox_older.cache_line_bytes = 128;
    let degraded_report = ProtocolCompatibilityAuditor::audit(&host, &sandbox_older);
    assert_eq!(
        degraded_report.level,
        CompatibilityLevel::BackwardCompatibleDegraded
    );
    assert_eq!(degraded_report.negotiated_version, Some(v110));
    assert!(
        degraded_report
            .downgraded_optional_capabilities
            .contains(&ProtocolCapability::TailFlushControl)
    );
    assert!(
        degraded_report
            .downgraded_optional_capabilities
            .contains(&ProtocolCapability::CrashDumpRing)
    );
    assert_ne!(
        exact_report.audit_fingerprint_fnv64,
        degraded_report.audit_fingerprint_fnv64
    );

    let mut sandbox_major_mismatch = default_protocol_descriptor(v200);
    sandbox_major_mismatch.pointer_width_bits = 32;
    sandbox_major_mismatch.layout_revision = 2;
    sandbox_major_mismatch
        .required_capabilities
        .insert(ProtocolCapability::MidiEventLane);
    let bad_report = ProtocolCompatibilityAuditor::audit(&host, &sandbox_major_mismatch);
    assert_eq!(bad_report.level, CompatibilityLevel::Incompatible);
    assert_eq!(bad_report.negotiated_version, None);
    assert!(
        bad_report
            .missing_required_capabilities
            .contains(&ProtocolCapability::MidiEventLane)
    );
    assert!(bad_report.findings.len() >= 4);
    Ok(())
}

#[test]
fn test_handshake_audio_frame_sequence_and_deadline_budget() -> Result<(), String> {
    let v120 = ProtocolVersion::current_default();
    let host_proto = default_protocol_descriptor(v120);
    let mut session = SandboxIpcSession::new(
        "synth-pro-vst3",
        default_shm_config(),
        host_proto.clone(),
        default_budget_config(),
        default_watchdog_config(FallbackPolicy::DryBypassPassthrough),
    )
    .map_err(|e| format!("会话创建失败：{e}"))?;

    assert_eq!(
        session.lifecycle_state(),
        SandboxLifecycleState::Uninitialized
    );
    assert_eq!(
        session.fallback_mode(),
        FallbackAudioMode::DryBypassPassthrough
    );

    let req = session
        .begin_handshake(10_000)
        .map_err(|e| format!("发起握手失败：{e}"))?;
    assert_eq!(req.epoch, 1);
    assert_eq!(
        session.lifecycle_state(),
        SandboxLifecycleState::Handshaking
    );

    let bad_magic_resp = HandshakeResponse {
        plugin_id: String::from("synth-pro-vst3"),
        sandbox_pid: 4201,
        epoch: 1,
        magic_tag: 0xDEAD_BEEF,
        layout_checksum_fnv64: req.layout_checksum_fnv64,
        mapped_shm_bytes: req.total_shm_bytes,
        sandbox_protocol: host_proto.clone(),
    };
    assert!(matches!(
        session.complete_handshake(&bad_magic_resp, 10_100),
        Err(ShmIpcError::HandshakeRejected { .. })
    ));

    let ok_resp = HandshakeResponse {
        plugin_id: String::from("synth-pro-vst3"),
        sandbox_pid: 4201,
        epoch: 1,
        magic_tag: req.magic_tag,
        layout_checksum_fnv64: req.layout_checksum_fnv64,
        mapped_shm_bytes: req.total_shm_bytes,
        sandbox_protocol: host_proto,
    };
    let receipt = session
        .complete_handshake(&ok_resp, 10_200)
        .map_err(|e| format!("完成握手失败：{e}"))?;
    assert_eq!(receipt.epoch, 1);
    assert!(session.negotiated_audit().is_some());
    assert_eq!(session.lifecycle_state(), SandboxLifecycleState::Running);
    assert_eq!(session.fallback_mode(), FallbackAudioMode::ActiveSandbox);

    let hdr1 = session
        .submit_audio_block(20_000, FrameFlags::normal())
        .map_err(|e| format!("投递帧 1 失败：{e}"))?;
    assert_eq!(hdr1.frame_seq, 1);
    assert_eq!(hdr1.slot_index, 1);

    let outcome1 = session
        .complete_audio_block(&FrameCompletionReport {
            epoch: 1,
            frame_seq: 1,
            slot_index: hdr1.slot_index,
            complete_timestamp_us: 21_500,
            sandbox_dsp_us: 1_200,
            output_silent: false,
            reported_latency_samples: 128,
        })
        .map_err(|e| format!("回收帧 1 失败：{e}"))?;
    assert_eq!(outcome1.verdict, DeadlineVerdict::WithinBudget);
    assert_eq!(outcome1.elapsed_us, 1_500);

    let hdr2 = session
        .submit_audio_block(25_333, FrameFlags::normal())
        .map_err(|e| format!("投递帧 2 失败：{e}"))?;
    let outcome2 = session
        .complete_audio_block(&FrameCompletionReport {
            epoch: 1,
            frame_seq: 2,
            slot_index: hdr2.slot_index,
            complete_timestamp_us: 29_333,
            sandbox_dsp_us: 3_600,
            output_silent: false,
            reported_latency_samples: 128,
        })
        .map_err(|e| format!("回收帧 2 失败：{e}"))?;
    assert_eq!(outcome2.verdict, DeadlineVerdict::SoftWarning);

    let snap = session.status_snapshot();
    assert_eq!(snap.telemetry.total_frames, 2);
    assert_eq!(snap.telemetry.soft_warning_frames, 1);
    assert_eq!(snap.telemetry.hard_exceeded_frames, 0);
    assert_eq!(snap.reported_latency_samples, 128);
    assert_eq!(snap.counters.get("frames_completed"), Some(&2));
    Ok(())
}

#[test]
fn test_watchdog_timeout_fallback_backoff_and_recovery() -> Result<(), String> {
    let v120 = ProtocolVersion::current_default();
    let host_proto = default_protocol_descriptor(v120);
    let mut session = SandboxIpcSession::new(
        "reverb-hall-clap",
        default_shm_config(),
        host_proto.clone(),
        default_budget_config(),
        default_watchdog_config(FallbackPolicy::SilentMute),
    )
    .map_err(|e| format!("会话创建失败：{e}"))?;

    let req1 = session
        .begin_handshake(100_000)
        .map_err(|e| format!("纪元 1 握手发起失败：{e}"))?;
    session
        .complete_handshake(
            &HandshakeResponse {
                plugin_id: String::from("reverb-hall-clap"),
                sandbox_pid: 5100,
                epoch: 1,
                magic_tag: req1.magic_tag,
                layout_checksum_fnv64: req1.layout_checksum_fnv64,
                mapped_shm_bytes: req1.total_shm_bytes,
                sandbox_protocol: host_proto.clone(),
            },
            100_500,
        )
        .map_err(|e| format!("纪元 1 握手完成失败：{e}"))?;

    session
        .record_heartbeat(&WatchdogHeartbeatFrame {
            epoch: 1,
            heartbeat_seq: 1,
            timestamp_us: 105_000,
            last_completed_frame_seq: 0,
            health: SandboxHealthFlag::HighLoad,
            cpu_load_permille: 820,
        })
        .map_err(|e| format!("心跳记录失败：{e}"))?;

    let route_ok = session.evaluate_watchdog(115_000);
    assert_eq!(route_ok.mode, FallbackAudioMode::ActiveSandbox);
    assert!(route_ok.use_sandbox_output);

    let _inflight = session
        .submit_audio_block(116_000, FrameFlags::normal())
        .map_err(|e| format!("投递在途帧失败：{e}"))?;

    let route_timeout = session.evaluate_watchdog(125_000);
    assert_eq!(route_timeout.mode, FallbackAudioMode::SilentMute);
    assert!(!route_timeout.use_sandbox_output);
    assert_eq!(route_timeout.ramp_samples, 64);
    assert_eq!(
        session.lifecycle_state(),
        SandboxLifecycleState::DegradedFallback
    );

    let ready_at = session
        .schedule_isolated_restart(125_000)
        .map_err(|e| format!("排期重启失败：{e}"))?;
    assert_eq!(ready_at, 225_000);
    assert_eq!(
        session.lifecycle_state(),
        SandboxLifecycleState::RestartBackoffWait
    );

    let early = session
        .try_begin_shm_rebuild(200_000)
        .map_err(|e| format!("提前检查重建失败：{e}"))?;
    assert!(!early);

    let ready = session
        .try_begin_shm_rebuild(225_000)
        .map_err(|e| format!("到达退避期后重建失败：{e}"))?;
    assert!(ready);
    assert_eq!(
        session.lifecycle_state(),
        SandboxLifecycleState::RebuildingShm
    );

    let req2 = session
        .begin_handshake(226_000)
        .map_err(|e| format!("纪元 2 握手发起失败：{e}"))?;
    assert_eq!(req2.epoch, 2);
    session
        .complete_handshake(
            &HandshakeResponse {
                plugin_id: String::from("reverb-hall-clap"),
                sandbox_pid: 5101,
                epoch: 2,
                magic_tag: req2.magic_tag,
                layout_checksum_fnv64: req2.layout_checksum_fnv64,
                mapped_shm_bytes: req2.total_shm_bytes,
                sandbox_protocol: host_proto,
            },
            226_500,
        )
        .map_err(|e| format!("纪元 2 握手完成失败：{e}"))?;

    let route_observing = session.evaluate_watchdog(227_000);
    assert_eq!(route_observing.mode, FallbackAudioMode::SilentMute);
    assert!(!route_observing.use_sandbox_output);

    for step in 1..=4u64 {
        let ts = 227_000 + step * 5_333;
        let hdr = session
            .submit_audio_block(ts, FrameFlags::normal())
            .map_err(|e| format!("恢复期投递帧失败：{e}"))?;
        session
            .complete_audio_block(&FrameCompletionReport {
                epoch: 2,
                frame_seq: hdr.frame_seq,
                slot_index: hdr.slot_index,
                complete_timestamp_us: ts + 800,
                sandbox_dsp_us: 600,
                output_silent: false,
                reported_latency_samples: 64,
            })
            .map_err(|e| format!("恢复期回收帧失败：{e}"))?;
        if step == 2 {
            assert_eq!(session.fallback_mode(), FallbackAudioMode::ActiveSandbox);
        }
    }

    let snap = session.status_snapshot();
    assert_eq!(snap.backoff_level, 0);
    assert_eq!(snap.fallback_mode, FallbackAudioMode::ActiveSandbox);
    assert!(
        session
            .diagnostics()
            .iter()
            .any(|d| d.code == "BACKOFF_LEVEL_RESET" && d.severity == DiagnosticSeverity::Info)
    );
    Ok(())
}

#[test]
fn test_consecutive_overrun_quarantine_and_manual_reset() -> Result<(), String> {
    let v120 = ProtocolVersion::current_default();
    let host_proto = default_protocol_descriptor(v120);
    let mut session = SandboxIpcSession::new(
        "heavy-convolution-vst3",
        default_shm_config(),
        host_proto.clone(),
        default_budget_config(),
        default_watchdog_config(FallbackPolicy::DryBypassPassthrough),
    )
    .map_err(|e| format!("会话创建失败：{e}"))?;

    for cycle in 1..=3u64 {
        let base_ts = cycle * 1_000_000;
        let req = session
            .begin_handshake(base_ts)
            .map_err(|e| format!("第 {cycle} 轮握手发起失败：{e}"))?;
        session
            .complete_handshake(
                &HandshakeResponse {
                    plugin_id: String::from("heavy-convolution-vst3"),
                    sandbox_pid: 6000 + cycle as u32,
                    epoch: req.epoch,
                    magic_tag: req.magic_tag,
                    layout_checksum_fnv64: req.layout_checksum_fnv64,
                    mapped_shm_bytes: req.total_shm_bytes,
                    sandbox_protocol: host_proto.clone(),
                },
                base_ts + 500,
            )
            .map_err(|e| format!("第 {cycle} 轮握手完成失败：{e}"))?;

        for f in 1..=2u64 {
            let t0 = base_ts + 10_000 + f * 6_000;
            let hdr = session
                .submit_audio_block(t0, FrameFlags::normal())
                .map_err(|e| format!("投递超时测试帧失败：{e}"))?;
            let audit = session
                .complete_audio_block(&FrameCompletionReport {
                    epoch: req.epoch,
                    frame_seq: hdr.frame_seq,
                    slot_index: hdr.slot_index,
                    complete_timestamp_us: t0 + 5_100,
                    sandbox_dsp_us: 4_900,
                    output_silent: false,
                    reported_latency_samples: 256,
                })
                .map_err(|e| format!("回收超时测试帧失败：{e}"))?;
            assert_eq!(audit.verdict, DeadlineVerdict::HardExceeded);
        }

        assert_eq!(
            session.lifecycle_state(),
            SandboxLifecycleState::DegradedFallback
        );
        let sched = session.schedule_isolated_restart(base_ts + 30_000);
        if cycle < 3 {
            let ready_at = sched.map_err(|e| format!("第 {cycle} 轮退避排期失败：{e}"))?;
            let rebuilt = session
                .try_begin_shm_rebuild(ready_at)
                .map_err(|e| format!("第 {cycle} 轮重建失败：{e}"))?;
            assert!(rebuilt);
        } else {
            assert!(sched.is_err());
            assert_eq!(
                session.lifecycle_state(),
                SandboxLifecycleState::Quarantined
            );
            assert_eq!(
                session.fallback_mode(),
                FallbackAudioMode::QuarantinedBypass
            );
        }
    }

    let route_q = session.evaluate_watchdog(3_500_000);
    assert_eq!(route_q.mode, FallbackAudioMode::QuarantinedBypass);
    assert!(!route_q.use_sandbox_output);

    session
        .manual_reset_quarantine(3_600_000)
        .map_err(|e| format!("人工解除隔离失败：{e}"))?;
    assert_eq!(
        session.lifecycle_state(),
        SandboxLifecycleState::RebuildingShm
    );
    assert_eq!(session.status_snapshot().backoff_level, 0);
    Ok(())
}

#[test]
fn test_sequence_desync_heartbeat_fault_and_config_validation() -> Result<(), String> {
    let v120 = ProtocolVersion::current_default();
    let host_proto = default_protocol_descriptor(v120);

    let mut bad_budget = default_budget_config();
    bad_budget.soft_warning_permille = 950;
    assert!(
        SandboxIpcSession::new(
            "bad-budget",
            default_shm_config(),
            host_proto.clone(),
            bad_budget,
            default_watchdog_config(FallbackPolicy::SilentMute),
        )
        .is_err()
    );

    let mut bad_wd = default_watchdog_config(FallbackPolicy::SilentMute);
    bad_wd.backoff_multiplier = 1;
    assert!(
        SandboxIpcSession::new(
            "bad-wd",
            default_shm_config(),
            host_proto.clone(),
            default_budget_config(),
            bad_wd,
        )
        .is_err()
    );

    let mut session = SandboxIpcSession::new(
        "eq-master-vst3",
        default_shm_config(),
        host_proto.clone(),
        default_budget_config(),
        default_watchdog_config(FallbackPolicy::DryBypassPassthrough),
    )
    .map_err(|e| format!("会话创建失败：{e}"))?;

    let req = session
        .begin_handshake(1_000)
        .map_err(|e| format!("握手发起失败：{e}"))?;
    session
        .complete_handshake(
            &HandshakeResponse {
                plugin_id: String::from("eq-master-vst3"),
                sandbox_pid: 7001,
                epoch: 1,
                magic_tag: req.magic_tag,
                layout_checksum_fnv64: req.layout_checksum_fnv64,
                mapped_shm_bytes: req.total_shm_bytes,
                sandbox_protocol: host_proto,
            },
            1_200,
        )
        .map_err(|e| format!("握手完成失败：{e}"))?;

    let _hdr1 = session
        .submit_audio_block(2_000, FrameFlags::normal())
        .map_err(|e| format!("投递帧 1 失败：{e}"))?;

    let desync = session.complete_audio_block(&FrameCompletionReport {
        epoch: 1,
        frame_seq: 3,
        slot_index: 3,
        complete_timestamp_us: 2_500,
        sandbox_dsp_us: 400,
        output_silent: false,
        reported_latency_samples: 0,
    });
    assert!(matches!(
        desync,
        Err(ShmIpcError::FrameSequenceViolation {
            target_seq: 1,
            received_seq: 3,
            ..
        })
    ));
    assert_eq!(
        session.lifecycle_state(),
        SandboxLifecycleState::DegradedFallback
    );

    let hb_res = session.record_heartbeat(&WatchdogHeartbeatFrame {
        epoch: 1,
        heartbeat_seq: 1,
        timestamp_us: 3_000,
        last_completed_frame_seq: 0,
        health: SandboxHealthFlag::Faulted,
        cpu_load_permille: 1000,
    });
    assert!(hb_res.is_ok());

    let hb_dup = session.record_heartbeat(&WatchdogHeartbeatFrame {
        epoch: 1,
        heartbeat_seq: 1,
        timestamp_us: 3_500,
        last_completed_frame_seq: 0,
        health: SandboxHealthFlag::Healthy,
        cpu_load_permille: 100,
    });
    assert!(matches!(
        hb_dup,
        Err(ShmIpcError::FrameSequenceViolation { .. })
    ));

    let err_sample = ShmIpcError::SlotNotReady {
        slot_index: 0,
        state: SlotState::TimedOutAbandoned,
    };
    let err_text = format!("{err_sample}");
    assert!(err_text.contains("共享内存槽位"));
    assert_eq!(FallbackPolicy::SilentMute.label_zh(), "保护性静音输出");
    assert_eq!(SandboxHealthFlag::Draining.label_zh(), "排空准备重启");
    assert_eq!(DiagnosticSeverity::Critical.label_zh(), "严重");
    assert_eq!(session.layout().config.slot_count, 8);
    Ok(())
}
