use super::*;
use std::collections::BTreeSet;

fn healthy_telemetry(ts_ms: u64, frame_counter: u64) -> FiberLinkTelemetry {
    FiberLinkTelemetry {
        timestamp_ms: ts_ms,
        sync_symbol_detected: true,
        optical_rx_dbm: -16.5,
        optical_tx_dbm: -14.0,
        clock_offset_ppm: 1.2,
        bit_error_rate: 1.0e-12,
        parity_errors: 0,
        code_violations_4b5b: 0,
        frame_counter,
    }
}

fn build_locked_spec() -> Result<MadiLinkRouterSpec, String> {
    let mut policy = FrameSyncPolicy::broadcast_default();
    policy.lock_confirm_frames = 3;
    policy.unlock_loss_frames = 2;
    let red_policy = RedundancyPolicy::hitless_default();
    let pair = DualFiberPair::new(
        "madi-stage-a",
        "fiber-a-pri",
        "fiber-a-sec",
        MadiPhysicalLayer::OpticalMultiModeSc,
        red_policy,
    )
    .map_err(|e| e.to_string())?;
    let mut spec = MadiLinkRouterSpec::new(
        pair,
        MadiFrameSpec::standard_64ch_48k(),
        ClockSyncSource::ExternalWordClockBnc,
        policy,
    )
    .map_err(|e| e.to_string())?;

    for idx in 1..=3u64 {
        let p = healthy_telemetry(idx * 100, idx * 4800);
        let s = healthy_telemetry(idx * 100, idx * 4800);
        spec.ingest_pair_telemetry(&p, &s, 12)
            .map_err(|e| e.to_string())?;
    }
    Ok(spec)
}

#[test]
fn test_madi_frame_spec_and_subframe_parity_roundtrip() -> Result<(), String> {
    let spec_48k = MadiFrameSpec::standard_64ch_48k();
    assert_eq!(spec_48k.effective_channels(), 64);
    assert_eq!(spec_48k.subframes_per_frame(), 64);
    assert!((spec_48k.line_rate_mbps() - 125.0).abs() < 1e-6);
    assert!((spec_48k.bit_budget_utilization_pct() - 98.304).abs() < 0.01);

    let spec_96k = MadiFrameSpec::new(
        MadiSampleRate::Rate96000,
        MadiChannelFormat::Extended64Ch,
        MadiFrameMode::Frame96kNative,
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(spec_96k.effective_channels(), 32);
    assert_eq!(spec_96k.subframes_per_frame(), 32);

    let invalid = MadiFrameSpec::new(
        MadiSampleRate::Rate48000,
        MadiChannelFormat::Extended64Ch,
        MadiFrameMode::Frame96kNative,
    );
    assert!(matches!(
        invalid,
        Err(MadiRouterError::IncompatibleFrameFormat(_))
    ));

    let word = MadiSubframeWord::new(0, -1_234_567, true, false, true, true, true)
        .map_err(|e| e.to_string())?;
    assert!(word.is_channel_zero);
    assert!(word.verify_parity());

    let encoded = word.encode_32bit();
    let decoded = MadiSubframeWord::decode_32bit(encoded, 0).map_err(|e| e.to_string())?;
    assert_eq!(decoded, word);
    assert!(decoded.verify_parity());

    let corrupted =
        MadiSubframeWord::decode_32bit(encoded ^ (1 << 10), 0).map_err(|e| e.to_string())?;
    assert!(!corrupted.verify_parity());
    Ok(())
}

#[test]
fn test_frame_sync_hysteresis_holdover_and_slip_recovery() -> Result<(), String> {
    let mut policy = FrameSyncPolicy::broadcast_default();
    policy.lock_confirm_frames = 3;
    policy.unlock_loss_frames = 2;
    policy.holdover_max_ms = 250;

    let mut mon = FiberLinkMonitor::new(
        "fiber-pri",
        FiberRole::Primary,
        MadiPhysicalLayer::OpticalSingleModeSc,
    )
    .map_err(|e| e.to_string())?;

    let t1 = mon
        .ingest_telemetry(&healthy_telemetry(100, 100), &policy)
        .map_err(|e| e.to_string())?;
    assert_eq!(t1.current_state, FrameSyncState::HuntingSyncSymbol);

    let t2 = mon
        .ingest_telemetry(&healthy_telemetry(200, 200), &policy)
        .map_err(|e| e.to_string())?;
    assert_eq!(t2.current_state, FrameSyncState::ConfirmingLock);

    let t3 = mon
        .ingest_telemetry(&healthy_telemetry(300, 300), &policy)
        .map_err(|e| e.to_string())?;
    assert_eq!(t3.current_state, FrameSyncState::Locked);

    let mut loss_sample = healthy_telemetry(400, 400);
    loss_sample.sync_symbol_detected = false;
    let t4 = mon
        .ingest_telemetry(&loss_sample, &policy)
        .map_err(|e| e.to_string())?;
    assert_eq!(t4.current_state, FrameSyncState::Holdover);

    let mut loss_sample_2 = healthy_telemetry(500, 500);
    loss_sample_2.sync_symbol_detected = false;
    let t5 = mon
        .ingest_telemetry(&loss_sample_2, &policy)
        .map_err(|e| e.to_string())?;
    assert_eq!(t5.current_state, FrameSyncState::Unlocked);

    for step in 1..=3u64 {
        mon.ingest_telemetry(
            &healthy_telemetry(500 + step * 100, 500 + step * 100),
            &policy,
        )
        .map_err(|e| e.to_string())?;
    }
    assert_eq!(mon.state, FrameSyncState::Locked);

    let slip = healthy_telemetry(900, 750);
    let t_slip = mon
        .ingest_telemetry(&slip, &policy)
        .map_err(|e| e.to_string())?;
    assert!(t_slip.slip_detected);
    assert_eq!(mon.total_slips, 1);
    assert_eq!(t_slip.current_state, FrameSyncState::HuntingSyncSymbol);
    Ok(())
}

#[test]
fn test_dual_fiber_hitless_failover_and_revertive_restore() -> Result<(), String> {
    let mut spec = build_locked_spec()?;
    assert_eq!(spec.pair.active_role, FiberRole::Primary);
    assert!(spec.pair.alignment.is_sample_aligned);
    assert_eq!(spec.pair.alignment.primary_delay_samples, 12);
    assert_eq!(spec.pair.alignment.secondary_delay_samples, 0);

    let mut pri_los = healthy_telemetry(400, 20_000);
    pri_los.optical_rx_dbm = -45.0;
    pri_los.sync_symbol_detected = false;
    let sec_ok = healthy_telemetry(400, 20_000);
    let (_, _, sw1) = spec
        .ingest_pair_telemetry(&pri_los, &sec_ok, 12)
        .map_err(|e| e.to_string())?;
    assert!(sw1.is_some());
    assert_eq!(spec.pair.active_role, FiberRole::Secondary);

    for idx in 1..=3u64 {
        let ts = 1_000 + idx * 100;
        let fc = 30_000 + idx * 4800;
        spec.ingest_pair_telemetry(&healthy_telemetry(ts, fc), &healthy_telemetry(ts, fc), -8)
            .map_err(|e| e.to_string())?;
    }
    assert_eq!(spec.pair.primary.state, FrameSyncState::Locked);
    assert_eq!(spec.pair.active_role, FiberRole::Secondary);

    let (_, _, sw_revert) = spec
        .ingest_pair_telemetry(
            &healthy_telemetry(7_000, 90_000),
            &healthy_telemetry(7_000, 90_000),
            -8,
        )
        .map_err(|e| e.to_string())?;
    assert!(sw_revert.is_some());
    assert_eq!(spec.pair.active_role, FiberRole::Primary);
    assert!(spec.pair.alignment.is_sample_aligned);
    assert_eq!(spec.pair.alignment.secondary_delay_samples, 8);
    Ok(())
}

#[test]
fn test_manual_lockout_and_both_fibers_unavailable_error() -> Result<(), String> {
    let mut spec = build_locked_spec()?;
    spec.pair.set_manual_lockout(true);

    let err = spec
        .pair
        .manual_switchover(FiberRole::Secondary, 500, "测试锁定");
    assert!(matches!(err, Err(MadiRouterError::ManualLockoutActive(_))));

    spec.pair.set_manual_lockout(false);
    let sw = spec
        .pair
        .manual_switchover(FiberRole::Secondary, 500, "演播室人工切备")
        .map_err(|e| e.to_string())?;
    assert_eq!(sw.to_role, FiberRole::Secondary);
    assert!(sw.hitless_aligned);

    let mut bad_p = healthy_telemetry(600, 25_000);
    bad_p.optical_rx_dbm = -50.0;
    bad_p.sync_symbol_detected = false;
    let mut bad_s = healthy_telemetry(600, 25_000);
    bad_s.optical_rx_dbm = -50.0;
    bad_s.sync_symbol_detected = false;
    let both_down = spec.ingest_pair_telemetry(&bad_p, &bad_s, 0);
    assert!(matches!(
        both_down,
        Err(MadiRouterError::BothFibersUnavailable(_))
    ));
    Ok(())
}

#[test]
fn test_64ch_crosspoint_routing_fanout_groups_and_salvo() -> Result<(), String> {
    let mut router = MadiCrosspointRouter::new(MadiFrameSpec::standard_64ch_48k());
    let patched = router
        .patch_1to1_range(1, 1, 64, "STAGE")
        .map_err(|e| e.to_string())?;
    assert_eq!(patched, 64);
    assert!(router.detect_unrouted_destinations().is_empty());

    router.save_salvo("full-64ch").map_err(|e| e.to_string())?;

    let mut route_ch2 = ChannelRoute::new(1, 2, "主唱副本反相");
    route_ch2.polarity_invert = true;
    route_ch2.gain_db_tenths = -60;
    router.set_route(route_ch2).map_err(|e| e.to_string())?;

    router
        .fanout_source(5, &[61, 62, 63, 64], "耳返总线广播")
        .map_err(|e| e.to_string())?;
    let fanout = router.fanout_map();
    let ch5_targets = fanout
        .get(&5)
        .ok_or_else(|| "缺少通道 5 扇出映射".to_string())?;
    assert!(ch5_targets.contains(&61));
    assert!(ch5_targets.contains(&64));

    let mut drum_set = BTreeSet::new();
    drum_set.insert(1);
    drum_set.insert(2);
    router
        .register_group("drums", drum_set, true, false)
        .map_err(|e| e.to_string())?;
    let muted_count = router
        .mute_group("drums", true)
        .map_err(|e| e.to_string())?;
    assert_eq!(muted_count, 2);

    let mut input = [0i32; 64];
    input[0] = 1_000_000;
    input[4] = 500_000;
    let output_muted = router.route_frame_samples(&input);
    assert_eq!(output_muted[0], 0);
    assert_eq!(output_muted[1], 0);
    assert_eq!(output_muted[60], 500_000);

    router
        .mute_group("drums", false)
        .map_err(|e| e.to_string())?;
    let output_active = router.route_frame_samples(&input);
    assert_eq!(output_active[0], 1_000_000);
    assert!((output_active[1] + 501_187).abs() <= 2);

    let restored = router
        .recall_salvo("full-64ch")
        .map_err(|e| e.to_string())?;
    assert_eq!(restored, 64);
    Ok(())
}

#[test]
fn test_snapshot_integrity_diff_and_chinese_audit_report() -> Result<(), String> {
    let mut spec = build_locked_spec()?;
    spec.router
        .patch_1to1_range(1, 1, 32, "FOH")
        .map_err(|e| e.to_string())?;

    let snap_before = spec.capture_snapshot();
    snap_before.verify_integrity().map_err(|e| e.to_string())?;

    let mut tampered = snap_before.clone();
    tampered.active_role = FiberRole::Secondary;
    assert!(matches!(
        tampered.verify_integrity(),
        Err(MadiRouterError::SnapshotIntegrityMismatch { .. })
    ));

    spec.router
        .set_route(ChannelRoute::new(33, 33, "新增通道"))
        .map_err(|e| e.to_string())?;
    spec.router.clear_route(1).map_err(|e| e.to_string())?;
    spec.router
        .set_channel_mute(2, true)
        .map_err(|e| e.to_string())?;

    let snap_after = spec.capture_snapshot();
    let diff = diff_snapshots(&snap_before, &snap_after);
    assert!(diff.added_routes.contains(&33));
    assert!(diff.removed_routes.contains(&1));
    assert!(diff.modified_routes.contains(&2));

    let report = spec.audit();
    assert_eq!(report.compliance_score_bps, 10_000);
    assert!(report.hitless_ready);
    assert_eq!(report.active_routes_count, 32);
    assert_eq!(report.muted_routes_count, 1);

    let summary = spec.format_summary_zh();
    assert!(summary.contains("MADI 冗余光纤对"));
    assert!(summary.contains("合规评分=10000 bps"));

    let rate_err = MadiSampleRate::from_hz(32_000);
    assert!(matches!(
        rate_err,
        Err(MadiRouterError::InvalidSampleRate(32_000))
    ));
    if let Err(e) = rate_err {
        assert!(e.message_zh().contains("不支持的 MADI 采样率"));
    }
    Ok(())
}
