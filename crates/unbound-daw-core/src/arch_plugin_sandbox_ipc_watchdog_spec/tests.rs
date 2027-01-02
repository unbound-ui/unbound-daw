use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn ok<T, E: core::fmt::Display>(res: Result<T, E>) -> Result<T, String> {
    res.map_err(|err| err.to_string())
}

#[test]
fn protocol_config_and_frame_integrity() -> Result<(), String> {
    let cfg = ProtocolConfig::default_spec();
    assert_eq!(
        (cfg.protocol_magic, cfg.protocol_version),
        (default_protocol_magic(), default_protocol_version())
    );
    assert_eq!(ok(cfg.audio_payload_bytes(2, 128))?, 1024);
    let stride = ok(cfg.aligned_slot_stride_bytes())?;
    assert_eq!(stride % cfg.cache_line_bytes, 0);
    assert!(ok(cfg.total_shm_region_bytes(8))? > stride * 8);

    let mut f64_cfg = cfg.clone();
    f64_cfg.sample_layout = AudioSampleLayout::PlanarF64;
    assert_eq!(ok(f64_cfg.audio_payload_bytes(2, 64))?, 1024);
    let mut inter = cfg.clone();
    inter.sample_layout = AudioSampleLayout::InterleavedF32;
    assert_eq!(ok(inter.audio_payload_bytes(2, 64))?, 512);

    let mut bad = cfg.clone();
    bad.protocol_magic = 0;
    assert!(matches!(
        bad.validate(),
        Err(SandboxSpecError::InvalidConfig(_))
    ));
    assert!(matches!(
        cfg.total_shm_region_bytes(6),
        Err(SandboxSpecError::InvalidConfig(_))
    ));

    let events = vec![
        IpcEventRecord {
            sample_offset: 0,
            kind: EventKind::MidiNoteOn,
            channel: 0,
            param_id: 60,
            value_bits: 100,
        },
        IpcEventRecord {
            sample_offset: 1,
            kind: EventKind::MidiNoteOff,
            channel: 0,
            param_id: 60,
            value_bits: 0,
        },
        IpcEventRecord {
            sample_offset: 2,
            kind: EventKind::MidiControlChange,
            channel: 1,
            param_id: 7,
            value_bits: 127,
        },
        IpcEventRecord {
            sample_offset: 3,
            kind: EventKind::ParameterAutomation,
            channel: 0,
            param_id: 1001,
            value_bits: 42_000,
        },
        IpcEventRecord {
            sample_offset: 4,
            kind: EventKind::TransportSync,
            channel: 0,
            param_id: 120,
            value_bits: 48_000,
        },
        IpcEventRecord {
            sample_offset: 5,
            kind: EventKind::SysExChunk,
            channel: 0,
            param_id: 9,
            value_bits: 0x00ff_1234,
        },
    ];
    let mut frame = ok(AudioEventFrame::build(
        &cfg,
        1,
        1,
        2,
        8,
        10_000,
        vec![0.25; 16],
        events,
    ))?;
    ok(frame.verify(&cfg))?;
    frame.audio_samples[0] = 0.5;
    assert!(matches!(
        frame.verify(&cfg),
        Err(SandboxSpecError::ChecksumMismatch(_, _))
    ));
    assert!(matches!(
        AudioEventFrame::build(&cfg, 2, 1, 2, 4, 20_000, vec![f32::NAN; 8], Vec::new()),
        Err(SandboxSpecError::InvalidFrame(_))
    ));
    Ok(())
}

#[test]
fn spsc_slot_ring_lifecycle_quarantine_and_overwrite() -> Result<(), String> {
    let p = ProtocolConfig::default_spec();
    let mut ring = ok(SpscSlotRing::new(
        SpscRingConfig {
            capacity: 2,
            allow_overwrite_on_overrun: false,
            quarantine_on_checksum_fault: true,
        },
        1,
    ))?;
    let f1 = ok(AudioEventFrame::build(
        &p,
        1,
        1,
        2,
        4,
        100,
        vec![0.5; 8],
        Vec::new(),
    ))?;
    let (s0, _) = ok(ring.host_submit_frame(f1, &p, 110))?;
    let f2 = ok(AudioEventFrame::build(
        &p,
        2,
        1,
        2,
        4,
        120,
        vec![0.25; 8],
        Vec::new(),
    ))?;
    let (s1, _) = ok(ring.host_submit_frame(f2, &p, 130))?;
    assert_eq!(ring.high_water_mark, 2);

    let f_full = ok(AudioEventFrame::build(
        &p,
        3,
        1,
        2,
        4,
        140,
        vec![0.2; 8],
        Vec::new(),
    ))?;
    assert!(matches!(
        ring.host_submit_frame(f_full, &p, 140),
        Err(SandboxSpecError::RingFull(_, 2))
    ));

    assert_eq!(ok(ring.plugin_claim_next(150))?, Some(s0));
    let out1 = ok(AudioEventFrame::build(
        &p,
        1,
        1,
        2,
        4,
        160,
        vec![0.1; 8],
        Vec::new(),
    ))?;
    ok(ring.plugin_complete_slot(s0, out1, &p, 165))?;
    assert_eq!(
        ok(ring.host_consume_ready(175))?.map(|(i, f)| (i, f.header.sequence)),
        Some((s0, 1))
    );

    assert_eq!(ok(ring.plugin_claim_next(180))?, Some(s1));
    let mut bad = ok(AudioEventFrame::build(
        &p,
        2,
        1,
        2,
        4,
        185,
        vec![0.2; 8],
        Vec::new(),
    ))?;
    bad.audio_samples[0] = 0.99;
    assert!(matches!(
        ring.plugin_complete_slot(s1, bad, &p, 190),
        Err(SandboxSpecError::ChecksumMismatch(_, _))
    ));
    assert_eq!(ring.slots[s1].state, SlotState::Quarantined);
    assert_eq!(ok(ring.host_consume_ready(195))?, None);
    assert_eq!(ring.reclaim_faulted(200), 1);

    let f3 = ok(AudioEventFrame::build(
        &p,
        3,
        1,
        2,
        4,
        210,
        vec![0.3; 8],
        Vec::new(),
    ))?;
    let (s2, _) = ok(ring.host_submit_frame(f3, &p, 215))?;
    ok(ring.quarantine_slot(s2, 220))?;
    assert_eq!(ring.abandon_in_flight_and_advance_epoch(230), (2, 0));
    assert_eq!(
        ring.slot_state_histogram()
            .get(&SlotState::Quarantined)
            .copied(),
        Some(1)
    );

    let mut ow = ok(SpscSlotRing::new(
        SpscRingConfig {
            capacity: 2,
            allow_overwrite_on_overrun: true,
            quarantine_on_checksum_fault: true,
        },
        1,
    ))?;
    let a = ok(ow.host_submit_frame(
        ok(AudioEventFrame::build(
            &p,
            1,
            1,
            1,
            4,
            10,
            vec![0.1; 4],
            Vec::new(),
        ))?,
        &p,
        11,
    ))?
    .0;
    let _ = ok(ow.host_submit_frame(
        ok(AudioEventFrame::build(
            &p,
            2,
            1,
            1,
            4,
            12,
            vec![0.2; 4],
            Vec::new(),
        ))?,
        &p,
        13,
    ))?;
    let c = ok(ow.host_submit_frame(
        ok(AudioEventFrame::build(
            &p,
            3,
            1,
            1,
            4,
            14,
            vec![0.3; 4],
            Vec::new(),
        ))?,
        &p,
        15,
    ))?
    .0;
    assert_eq!(c, a);
    Ok(())
}

#[test]
fn heartbeat_watchdog_tiered_alerts_and_hard_kill() -> Result<(), String> {
    let mut wd = ok(HeartbeatWatchdog::new(
        WatchdogConfig::default_spec(),
        4040,
        1,
        1_000,
    ))?;
    let hb = HeartbeatPacket {
        worker_pid: 4040,
        process_epoch: 1,
        heartbeat_seq: 1,
        sent_at_us: 10_500,
        audio_callback_load_permille: 920,
        last_completed_frame_seq: 12,
    };
    assert!(
        ok(wd.record_heartbeat(&hb, 11_000))?
            .reason
            .contains("负载偏高")
    );
    assert!(matches!(
        wd.record_heartbeat(&hb, 12_000),
        Err(SandboxSpecError::SequenceMismatch(_, _))
    ));
    assert!(matches!(
        wd.evaluate(10_000),
        Err(SandboxSpecError::ClockRegression(_, _))
    ));
    assert_eq!(ok(wd.evaluate(36_000))?.action, WatchdogAction::EmitWarning);
    assert_eq!(
        ok(wd.evaluate(75_000))?.action,
        WatchdogAction::EnterDegradedMonitoring
    );
    assert_eq!(
        ok(wd.evaluate(135_000))?.action,
        WatchdogAction::PrepareBypassAndSnapshot
    );
    assert_eq!(
        ok(wd.evaluate(270_000))?.action,
        WatchdogAction::TriggerHardKill
    );
    assert_eq!((wd.total_heartbeats, wd.alert_counts), (1, [1, 1, 1, 1]));
    ok(wd.reset_for_worker(5050, 2, 280_000))?;
    assert_eq!(
        (wd.worker_pid, wd.current_level),
        (5050, WatchdogAlertLevel::Healthy)
    );
    Ok(())
}

#[test]
fn snapshot_vault_retention_corruption_and_fallback() -> Result<(), String> {
    let cfg = SnapshotStoreConfig {
        max_retained_snapshots: 2,
        max_chunk_bytes: 1024,
        max_parameter_count: 16,
    };
    let mut vault = ok(SnapshotVault::new(cfg, "com.unbound.synth.v1".to_string()))?;
    let mut params = BTreeMap::new();
    params.insert(1, 500);
    let mut pins = BTreeSet::new();
    pins.insert(0);

    let id1 = ok(vault.capture(
        "初始".to_string(),
        1_000,
        SnapshotTriggerReason::InitialLoad,
        params.clone(),
        pins.clone(),
        vec![1, 2],
    ))?;
    let id2 = ok(vault.capture(
        "检查点".to_string(),
        2_000,
        SnapshotTriggerReason::ParameterCommit,
        params.clone(),
        pins.clone(),
        vec![3, 4],
    ))?;
    let id3 = ok(vault.capture(
        "紧急".to_string(),
        3_000,
        SnapshotTriggerReason::PreBypassEmergency,
        params,
        pins,
        vec![5, 6],
    ))?;
    assert_eq!((id1, vault.snapshots.len()), (1, 2));

    assert!(vault.corrupt_for_test(id3));
    let (loaded, rb) = ok(vault.reload_latest_valid(7))?;
    assert_eq!((loaded.snapshot_id, rb), (id2, 1));
    assert!(vault.mark_unusable(id2));
    assert!(matches!(
        vault.reload_latest_valid(7),
        Err(SandboxSpecError::NoValidSnapshot(7))
    ));
    Ok(())
}

#[test]
fn backoff_limiter_and_bypass_controller() -> Result<(), String> {
    let mut lim = ok(RestartBackoffLimiter::new(BackoffConfig {
        base_delay_us: 100_000,
        max_delay_us: 500_000,
        backoff_multiplier_num: 2,
        backoff_multiplier_den: 1,
        crash_window_us: 5_000_000,
        max_crashes_in_window: 3,
        circuit_open_cooldown_us: 2_000_000,
        healthy_reset_uptime_us: 1_000_000,
    }))?;
    assert_eq!(
        ok(lim.record_crash(CrashCause::ProcessSegfault, 1_000_000))?,
        RestartDecision::DelayUntil {
            earliest_restart_us: 1_100_000,
            backoff_delay_us: 100_000,
            attempt_number: 1
        }
    );
    assert!(matches!(
        lim.mark_restart_launched(1_050_000),
        Err(SandboxSpecError::RestartThrottled(_))
    ));
    ok(lim.mark_restart_launched(1_100_000))?;
    let _ = ok(lim.record_crash(CrashCause::IpcProtocolCorruption, 1_200_000))?;
    assert_eq!(
        ok(lim.record_crash(CrashCause::AbnormalExitCode(139), 1_500_000))?,
        RestartDecision::DenyCircuitOpen {
            cooldown_until_us: 3_500_000,
            crashes_in_window: 3
        }
    );
    assert!(matches!(
        lim.mark_restart_launched(2_000_000),
        Err(SandboxSpecError::CircuitBreakerOpen(_))
    ));
    assert_eq!(
        ok(lim.check_restart_permission(3_600_000))?,
        RestartDecision::AllowImmediate
    );
    ok(lim.mark_restart_launched(3_600_000))?;
    assert_eq!(
        ok(lim.notify_healthy_heartbeat(4_700_000))?,
        CircuitBreakerState::Closed
    );

    let mut ctrl = ok(HostBypassController::new(BypassConfig {
        fallback_mode: BypassFallbackMode::ZeroFillSilence,
        fade_out_frames: 4,
        fade_in_frames: 4,
        warmup_blocks_required: 1,
        preserve_plugin_latency_samples: 128,
        tail_decay_factor_permille: 900,
    }))?;
    let (dry, wet, mut out) = (vec![0.8f32; 8], vec![0.8f32; 8], vec![0.0f32; 8]);
    assert_eq!(
        ok(ctrl.render_block(&dry, &wet, 2, &mut out))?.0,
        BypassPhase::ActivePlugin
    );
    ctrl.engage_bypass();
    let (ph_out, peak_out) = ok(ctrl.render_block(&dry, &wet, 2, &mut out))?;
    assert_eq!((ph_out, out[6]), (BypassPhase::Bypassed, 0.0));
    assert!(peak_out <= 0.25);

    ctrl.begin_reloaded_warmup();
    ok(ctrl.render_block(&dry, &wet, 2, &mut out))?;
    assert_eq!(
        ctrl.record_warmup_block_ready(),
        BypassPhase::FadingToPlugin
    );
    assert_eq!(
        ok(ctrl.render_block(&dry, &wet, 2, &mut out))?.0,
        BypassPhase::ActivePlugin
    );

    let mut dry_pass = ok(HostBypassController::new(BypassConfig {
        fallback_mode: BypassFallbackMode::DryPassThrough,
        fade_out_frames: 0,
        fade_in_frames: 0,
        warmup_blocks_required: 0,
        preserve_plugin_latency_samples: 64,
        tail_decay_factor_permille: 500,
    }))?;
    dry_pass.engage_bypass();
    let mut out_dry = vec![0.0f32; 4];
    ok(dry_pass.render_block(&[0.5, -0.5, 0.25, -0.25], &[0.0; 4], 2, &mut out_dry))?;
    assert_eq!(out_dry, vec![0.5, -0.5, 0.25, -0.25]);

    let mut tail = ok(HostBypassController::new(BypassConfig {
        fallback_mode: BypassFallbackMode::FrozenTailDecay,
        fade_out_frames: 0,
        fade_in_frames: 0,
        warmup_blocks_required: 0,
        preserve_plugin_latency_samples: 0,
        tail_decay_factor_permille: 500,
    }))?;
    let mut out_tail = vec![0.0f32; 2];
    ok(tail.render_block(&[0.0; 2], &[1.0, 1.0], 1, &mut out_tail))?;
    tail.engage_bypass();
    ok(tail.render_block(&[0.0; 2], &[0.0; 2], 1, &mut out_tail))?;
    assert!((out_tail[0] - 0.5).abs() < 1e-5 && (out_tail[1] - 0.25).abs() < 1e-5);
    Ok(())
}

#[test]
fn coordinator_end_to_end_recovery_and_chinese_errors() -> Result<(), String> {
    let mut coord = ok(PluginSandboxCoordinator::new(ProtocolConfig::default_spec()))?;
    ok(coord.register_instance(101, "com.unbound.reverb.pro".to_string(), 9001, 10_000))?;
    {
        let inst = ok(coord.instance_mut(101))?;
        inst.bypass.config.fade_out_frames = 4;
        inst.bypass.config.fade_in_frames = 4;
        inst.bypass.config.warmup_blocks_required = 1;
        inst.limiter.config.max_crashes_in_window = 2;
        inst.limiter.config.base_delay_us = 100_000;
        inst.limiter.config.circuit_open_cooldown_us = 1_000_000;
    }

    let mut params = BTreeMap::new();
    params.insert(10, 7500);
    let mut pins = BTreeSet::new();
    pins.insert(0);
    let snap1 = ok(ok(coord.instance_mut(101))?.vault.capture(
        "大厅".to_string(),
        12_000,
        SnapshotTriggerReason::PresetChange,
        params.clone(),
        pins.clone(),
        vec![1, 2],
    ))?;
    let snap2 = ok(ok(coord.instance_mut(101))?.vault.capture(
        "定时".to_string(),
        15_000,
        SnapshotTriggerReason::PeriodicCheckpoint,
        params,
        pins,
        vec![3, 4],
    ))?;
    assert!(ok(coord.instance_mut(101))?.vault.corrupt_for_test(snap2));

    let p = coord.protocol.clone();
    let pending = ok(AudioEventFrame::build(
        &p,
        1,
        1,
        2,
        4,
        25_000,
        vec![0.4; 8],
        Vec::new(),
    ))?;
    let _ = ok(ok(coord.instance_mut(101))?
        .ring
        .host_submit_frame(pending, &p, 25_000))?;
    assert_eq!(
        ok(coord.tick_watchdog(101, 300_000))?.level,
        WatchdogAlertLevel::HardKillRequired
    );
    assert_eq!(ok(coord.instance(101))?.ring.active_epoch, 2);

    assert!(matches!(
        coord.attempt_hot_recovery(101, 9002, 350_000),
        Err(SandboxSpecError::RestartThrottled(_))
    ));
    let (loaded_id, rb) = ok(coord.attempt_hot_recovery(101, 9002, 450_000))?;
    assert_eq!((loaded_id, rb), (snap1, 1));

    let mut out = vec![0.0f32; 8];
    let inst = ok(coord.instance_mut(101))?;
    inst.bypass.record_warmup_block_ready();
    assert_eq!(
        ok(inst.bypass.render_block(&[0.5; 8], &[0.5; 8], 2, &mut out))?.0,
        BypassPhase::ActivePlugin
    );

    let hb = HeartbeatPacket {
        worker_pid: 9002,
        process_epoch: 2,
        heartbeat_seq: 1,
        sent_at_us: 469_000,
        audio_callback_load_permille: 300,
        last_completed_frame_seq: 2,
    };
    assert_eq!(
        ok(inst.watchdog.record_heartbeat(&hb, 470_000))?.level,
        WatchdogAlertLevel::Healthy
    );
    assert!(matches!(
        ok(coord.report_process_crash(101, CrashCause::SnapshotReloadFailure, 500_000))?,
        RestartDecision::DenyCircuitOpen { .. }
    ));
    assert_eq!(
        coord
            .fleet_summary()
            .get(&SandboxLifecycleState::IsolatedCircuitOpen)
            .copied(),
        Some(1)
    );
    ok(ok(coord.instance_mut(101))?
        .limiter
        .force_manual_reset(510_000))?;
    assert!(!coord.audit_log.is_empty());

    let msg = SandboxSpecError::InstanceStateError(1, "测试").to_string();
    assert!(
        msg.chars()
            .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
    );
    Ok(())
}
