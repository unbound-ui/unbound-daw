use super::{
    AggregateClockError, AggregateDeviceCoordinator, AggregateHealthState, AsrcDriftCompLoop,
    AsrcPiControllerConfig, AsrcQualityTier, AudioTransportKind, ChannelDirection,
    ClockDriftHealth, ClockMasterElectionPolicy, CoreAudioSubDeviceSpec, DualClockTimestampSample,
    ElasticRingBufferSpec, HotUnplugChannelPolicy, RingBufferWatermarkState,
    SlidingPpmRegressionEstimator, elect_clock_master_and_drift_policy,
};
use std::collections::BTreeMap;

fn make_device(
    uid: &str,
    name: &str,
    transport_type: AudioTransportKind,
    clock_domain_id: u32,
    has_external_word_clock: bool,
    input_channels: u16,
    output_channels: u16,
    clock_stability_ppm: f64,
) -> CoreAudioSubDeviceSpec {
    CoreAudioSubDeviceSpec {
        device_uid: uid.to_string(),
        device_name: name.to_string(),
        transport_type,
        clock_domain_id,
        has_external_word_clock,
        nominal_sample_rate_hz: 48_000,
        input_channels,
        output_channels,
        safety_offset_frames: 32,
        hardware_latency_frames: 64,
        clock_stability_ppm,
        online: true,
    }
}

#[test]
fn master_election_prefers_external_word_clock_and_exempts_same_domain() -> Result<(), String> {
    let devices = vec![
        make_device(
            "usb-dac-01",
            "USB声卡甲",
            AudioTransportKind::UsbIsochronous,
            20,
            false,
            2,
            2,
            18.0,
        ),
        make_device(
            "tb-iface-01",
            "雷雳主接口",
            AudioTransportKind::Thunderbolt,
            10,
            true,
            8,
            8,
            2.5,
        ),
        make_device(
            "tb-slave-sync",
            "雷雳字时钟从机",
            AudioTransportKind::Thunderbolt,
            10,
            false,
            4,
            4,
            4.0,
        ),
    ];

    let policy = ClockMasterElectionPolicy::default();
    let plan = elect_clock_master_and_drift_policy(&devices, &policy)
        .map_err(|e| format!("选举失败：{}", e))?;

    assert_eq!(plan.master_device_uid, "tb-iface-01");
    assert_eq!(plan.master_clock_domain_id, 10);
    assert!(plan.master_election_reason.contains("雷雳主接口"));

    let master_dec = plan
        .decisions
        .get("tb-iface-01")
        .ok_or_else(|| String::from("缺少主设备决策"))?;
    assert!(master_dec.is_clock_master);
    assert!(!master_dec.drift_correction_enabled);
    assert_eq!(master_dec.asrc_quality, None);

    let same_domain_dec = plan
        .decisions
        .get("tb-slave-sync")
        .ok_or_else(|| String::from("缺少同域从设备决策"))?;
    assert!(!same_domain_dec.is_clock_master);
    assert!(same_domain_dec.shares_master_clock_domain);
    assert!(!same_domain_dec.drift_correction_enabled);
    assert!(same_domain_dec.rationale.contains("共享硬件时钟域"));

    let usb_dec = plan
        .decisions
        .get("usb-dac-01")
        .ok_or_else(|| String::from("缺少USB从设备决策"))?;
    assert!(!usb_dec.is_clock_master);
    assert!(!usb_dec.shares_master_clock_domain);
    assert!(usb_dec.drift_correction_enabled);
    assert_eq!(
        usb_dec.asrc_quality,
        Some(AsrcQualityTier::BalancedPolyphase)
    );
    assert_eq!(
        AsrcQualityTier::BalancedPolyphase.extra_latency_frames(),
        32
    );
    assert_eq!(AsrcQualityTier::LowLatencyLinear.extra_latency_frames(), 4);
    assert_eq!(AsrcQualityTier::MasteringSinc.extra_latency_frames(), 128);
    assert_eq!(
        AsrcQualityTier::LowLatencyLinear.label_zh(),
        "低延迟线性插值"
    );
    assert_eq!(
        AsrcQualityTier::MasteringSinc.label_zh(),
        "母带级Sinc重采样"
    );

    Ok(())
}

#[test]
fn drift_policy_overrides_and_validation_errors_report_chinese() -> Result<(), String> {
    let devices = vec![
        make_device(
            "pci-master",
            "PCIe母带卡",
            AudioTransportKind::Pci,
            1,
            false,
            4,
            4,
            1.0,
        ),
        make_device(
            "usb-slave",
            "USB辅助卡",
            AudioTransportKind::UsbIsochronous,
            2,
            false,
            2,
            2,
            25.0,
        ),
        make_device(
            "avb-sync",
            "AVB同域扩展",
            AudioTransportKind::Avb,
            1,
            false,
            2,
            2,
            5.0,
        ),
    ];

    let mut overrides = BTreeMap::new();
    overrides.insert(String::from("pci-master"), true);
    overrides.insert(String::from("usb-slave"), false);
    overrides.insert(String::from("avb-sync"), true);

    let policy = ClockMasterElectionPolicy {
        preferred_master_uid: Some(String::from("offline-missing")),
        prefer_external_word_clock: true,
        same_clock_domain_exempt_drift: true,
        default_asrc_quality: AsrcQualityTier::MasteringSinc,
        drift_override_by_uid: overrides,
    };

    let plan = elect_clock_master_and_drift_policy(&devices, &policy)
        .map_err(|e| format!("选举异常：{}", e))?;
    assert_eq!(plan.master_device_uid, "pci-master");
    assert!(plan.master_election_reason.contains("降级选举"));

    let master_dec = plan
        .decisions
        .get("pci-master")
        .ok_or_else(|| String::from("缺少主设备"))?;
    assert!(!master_dec.drift_correction_enabled);
    assert!(master_dec.override_applied);
    assert!(
        master_dec
            .warning_diagnostic
            .as_deref()
            .is_some_and(|w| w.contains("安全红线"))
    );

    let usb_dec = plan
        .decisions
        .get("usb-slave")
        .ok_or_else(|| String::from("缺少USB从设备"))?;
    assert!(!usb_dec.drift_correction_enabled);
    assert!(
        usb_dec
            .warning_diagnostic
            .as_deref()
            .is_some_and(|w| w.contains("爆音或滑帧"))
    );

    let avb_dec = plan
        .decisions
        .get("avb-sync")
        .ok_or_else(|| String::from("缺少AVB从设备"))?;
    assert!(avb_dec.drift_correction_enabled);
    assert!(
        avb_dec
            .warning_diagnostic
            .as_deref()
            .is_some_and(|w| w.contains("额外重采样延迟"))
    );

    assert_eq!(
        elect_clock_master_and_drift_policy(&[], &policy),
        Err(AggregateClockError::EmptySubDeviceList)
    );
    let empty_msg = format!("{}", AggregateClockError::EmptySubDeviceList);
    assert!(empty_msg.contains("聚合设备子声卡列表为空"));

    let dup_err = elect_clock_master_and_drift_policy(
        &[devices[0].clone(), devices[0].clone()],
        &ClockMasterElectionPolicy::default(),
    );
    assert!(matches!(
        dup_err,
        Err(AggregateClockError::DuplicateDeviceUid { .. })
    ));

    let mut bad_rate = devices[1].clone();
    bad_rate.nominal_sample_rate_hz = 96_000;
    let mismatch_err = elect_clock_master_and_drift_policy(
        &[devices[0].clone(), bad_rate],
        &ClockMasterElectionPolicy::default(),
    );
    assert!(matches!(
        mismatch_err,
        Err(AggregateClockError::SampleRateMismatch { .. })
    ));

    for kind in [
        AudioTransportKind::Pci,
        AudioTransportKind::Thunderbolt,
        AudioTransportKind::Avb,
        AudioTransportKind::BuiltIn,
        AudioTransportKind::UsbIsochronous,
        AudioTransportKind::Virtual,
        AudioTransportKind::Bluetooth,
    ] {
        assert!(!kind.label_zh().is_empty());
    }

    Ok(())
}

#[test]
fn sliding_ppm_regression_locks_accurate_drift_and_handles_clock_jump() -> Result<(), String> {
    let mut estimator =
        SlidingPpmRegressionEstimator::with_defaults(8).map_err(|e| format!("{}", e))?;
    let true_ppm = 82.5;
    let block = 2048.0;

    let mut last_est = None;
    for idx in 0..10_u64 {
        let m_frames = 10_000.0 + (idx as f64) * block;
        let jitter = if idx % 2 == 0 { 0.005 } else { -0.005 };
        let s_frames = 20_000.0 + (idx as f64) * block * (1.0 + true_ppm * 1.0e-6) + jitter;
        let est = estimator
            .push_sample(DualClockTimestampSample {
                sequence_id: idx,
                master_frames: m_frames,
                slave_frames: s_frames,
            })
            .map_err(|e| format!("采样推入失败：{}", e))?;
        last_est = Some(est);
    }

    let final_est = last_est.ok_or_else(|| String::from("未获得估算结果"))?;
    assert_eq!(final_est.sample_count, 8);
    assert_eq!(final_est.health, ClockDriftHealth::Locked);
    assert!((final_est.clamped_ppm - true_ppm).abs() < 1.5);
    assert!(final_est.residual_rms_frames < 0.1);
    assert!(final_est.diagnostic.contains("时钟漂移已锁定"));

    let jump_est = estimator
        .push_sample(DualClockTimestampSample {
            sequence_id: 11,
            master_frames: 10_000.0 + 10.0 * block,
            slave_frames: 20_000.0 + 10.0 * block + 240.0,
        })
        .map_err(|e| format!("跳变检测失败：{}", e))?;
    assert_eq!(jump_est.health, ClockDriftHealth::ClockJumpDetected);
    assert_eq!(estimator.clock_jump_count(), 1);
    assert_eq!(estimator.sample_count(), 1);
    assert!(jump_est.diagnostic.contains("时钟跳变"));

    let non_mono = estimator.push_sample(DualClockTimestampSample {
        sequence_id: 12,
        master_frames: 10_000.0 + 9.0 * block,
        slave_frames: 20_000.0 + 9.0 * block,
    });
    assert!(matches!(
        non_mono,
        Err(AggregateClockError::NonMonotonicTimestamp { .. })
    ));

    estimator.reset();
    assert_eq!(estimator.sample_count(), 0);
    assert_eq!(
        SlidingPpmRegressionEstimator::with_defaults(2),
        Err(AggregateClockError::InvalidWindowCapacity { capacity: 2 })
    );

    Ok(())
}

#[test]
fn pi_controller_stabilizes_elastic_ring_buffer_under_sustained_drift() -> Result<(), String> {
    let buffer_spec = ElasticRingBufferSpec {
        capacity_frames: 1024,
        target_fill_frames: 512.0,
        low_watermark_frames: 256.0,
        high_watermark_frames: 768.0,
    };
    let pi_cfg = AsrcPiControllerConfig::default();
    let mut control_loop =
        AsrcDriftCompLoop::new(buffer_spec, pi_cfg).map_err(|e| format!("{}", e))?;
    let mut estimator =
        SlidingPpmRegressionEstimator::with_defaults(8).map_err(|e| format!("{}", e))?;

    let true_drift_ppm = -115.0;
    let block_frames = 256.0;
    let sample_rate_hz = 48_000.0;

    let mut master_cursor = 0.0;
    let mut slave_cursor = 0.0;
    let mut last_report = None;

    for step in 0..800_u64 {
        master_cursor += block_frames;
        slave_cursor += block_frames * (1.0 + true_drift_ppm * 1.0e-6);
        let est = estimator
            .push_sample(DualClockTimestampSample {
                sequence_id: step,
                master_frames: master_cursor,
                slave_frames: slave_cursor,
            })
            .map_err(|e| format!("{}", e))?;

        let report = control_loop
            .simulate_block(
                block_frames,
                sample_rate_hz,
                true_drift_ppm,
                est.clamped_ppm,
            )
            .map_err(|e| format!("{}", e))?;
        last_report = Some(report);
    }

    let final_rep = last_report.ok_or_else(|| String::from("缺少控制步进报告"))?;
    assert_eq!(final_rep.underrun_count, 0);
    assert_eq!(final_rep.overrun_count, 0);
    assert_eq!(final_rep.watermark_state, RingBufferWatermarkState::Nominal);
    assert!((control_loop.applied_ppm() - true_drift_ppm).abs() < 1.0);
    assert!((control_loop.current_fill_frames() - 512.0).abs() < 1.5);
    assert!(final_rep.diagnostic.contains("稳态正常水位"));

    let low_rep = control_loop
        .step_with_measured_fill(100.0, 0.0, 0.01)
        .map_err(|e| format!("{}", e))?;
    assert_eq!(
        low_rep.watermark_state,
        RingBufferWatermarkState::LowWatermark
    );
    let high_rep = control_loop
        .step_with_measured_fill(900.0, 0.0, 0.01)
        .map_err(|e| format!("{}", e))?;
    assert_eq!(
        high_rep.watermark_state,
        RingBufferWatermarkState::HighWatermark
    );
    let under_rep = control_loop
        .step_with_measured_fill(0.0, 0.0, 0.01)
        .map_err(|e| format!("{}", e))?;
    assert_eq!(
        under_rep.watermark_state,
        RingBufferWatermarkState::Underrun
    );
    assert_eq!(under_rep.underrun_count, 1);
    let over_rep = control_loop
        .step_with_measured_fill(1024.0, 0.0, 0.01)
        .map_err(|e| format!("{}", e))?;
    assert_eq!(over_rep.watermark_state, RingBufferWatermarkState::Overrun);
    assert_eq!(over_rep.overrun_count, 1);

    control_loop.reset_to_target();
    assert!((control_loop.current_fill_frames() - 512.0).abs() < 1.0e-9);
    assert!((control_loop.applied_ppm()).abs() < 1.0e-9);

    Ok(())
}

#[test]
fn hot_unplug_failover_preserves_slots_and_replug_restores_health() -> Result<(), String> {
    let devices = vec![
        make_device(
            "tb-master",
            "雷雳主声卡",
            AudioTransportKind::Thunderbolt,
            100,
            true,
            4,
            4,
            2.0,
        ),
        make_device(
            "usb-slave",
            "USB辅声卡",
            AudioTransportKind::UsbIsochronous,
            200,
            false,
            2,
            2,
            20.0,
        ),
    ];

    let mut coord = AggregateDeviceCoordinator::new(
        devices,
        ClockMasterElectionPolicy::default(),
        HotUnplugChannelPolicy::PreserveSlotsWithSilence,
    )
    .map_err(|e| format!("{}", e))?;

    assert_eq!(coord.health_state(), AggregateHealthState::Healthy);
    assert_eq!(coord.channel_map().active_input_count(), 6);
    assert_eq!(coord.channel_map().active_output_count(), 6);

    let audit_master_out = coord
        .handle_hot_unplug("tb-master")
        .map_err(|e| format!("{}", e))?;
    assert!(audit_master_out.target_was_master);
    assert_eq!(
        audit_master_out.previous_master_uid.as_deref(),
        Some("tb-master")
    );
    assert_eq!(
        audit_master_out.new_master_uid.as_deref(),
        Some("usb-slave")
    );
    assert_eq!(
        audit_master_out.health_after,
        AggregateHealthState::DegradedMasterFailover
    );
    assert_eq!(audit_master_out.muted_input_slots, vec![0, 1, 2, 3]);
    assert_eq!(audit_master_out.muted_output_slots, vec![0, 1, 2, 3]);
    assert!(audit_master_out.remapped_slots.is_empty());
    assert!(
        audit_master_out
            .drift_policy_changes
            .iter()
            .any(|c| c.contains("晋升为主时钟源"))
    );
    assert!(audit_master_out.diagnostic_summary.contains("热拔出"));
    assert_eq!(coord.channel_map().active_input_count(), 2);

    let new_plan = coord
        .election_plan()
        .ok_or_else(|| String::from("主时钟切换后应存在新选举方案"))?;
    assert_eq!(new_plan.master_device_uid, "usb-slave");

    let audit_all_out = coord
        .handle_hot_unplug("usb-slave")
        .map_err(|e| format!("{}", e))?;
    assert_eq!(
        audit_all_out.health_after,
        AggregateHealthState::HaltedNoOnlineDevice
    );
    assert!(coord.election_plan().is_none());
    assert_eq!(coord.channel_map().active_input_count(), 0);

    let audit_replug = coord
        .handle_hot_replug("tb-master")
        .map_err(|e| format!("{}", e))?;
    assert_eq!(
        audit_replug.health_after,
        AggregateHealthState::DegradedSlaveOffline
    );
    assert_eq!(audit_replug.new_master_uid.as_deref(), Some("tb-master"));
    assert!(audit_replug.diagnostic_summary.contains("热插回恢复"));

    let audit_replug_all = coord
        .handle_hot_replug("usb-slave")
        .map_err(|e| format!("{}", e))?;
    assert_eq!(audit_replug_all.health_after, AggregateHealthState::Healthy);
    assert_eq!(coord.audit_log().len(), 4);

    Ok(())
}

#[test]
fn hot_unplug_compact_policy_audits_exact_channel_migrations() -> Result<(), String> {
    let devices = vec![
        make_device(
            "dev-a",
            "声卡甲",
            AudioTransportKind::BuiltIn,
            10,
            false,
            2,
            2,
            10.0,
        ),
        make_device(
            "dev-b",
            "声卡乙",
            AudioTransportKind::UsbIsochronous,
            20,
            false,
            2,
            4,
            15.0,
        ),
    ];

    let mut coord = AggregateDeviceCoordinator::new(
        devices,
        ClockMasterElectionPolicy::default(),
        HotUnplugChannelPolicy::CompactAndReorder,
    )
    .map_err(|e| format!("{}", e))?;

    let audit = coord
        .handle_hot_unplug("dev-a")
        .map_err(|e| format!("{}", e))?;
    assert_eq!(
        audit.policy_applied,
        HotUnplugChannelPolicy::CompactAndReorder
    );
    assert_eq!(audit.remapped_slots.len(), 6);
    assert_eq!(audit.remapped_slots[0].direction, ChannelDirection::Input);
    assert_eq!(audit.remapped_slots[0].old_aggregate_index, 2);
    assert_eq!(audit.remapped_slots[0].new_aggregate_index, 0);
    assert_eq!(audit.remapped_slots[2].direction, ChannelDirection::Output);
    assert_eq!(audit.remapped_slots[2].old_aggregate_index, 2);
    assert_eq!(audit.remapped_slots[2].new_aggregate_index, 0);
    assert_eq!(ChannelDirection::Input.label_zh(), "输入");
    assert_eq!(ChannelDirection::Output.label_zh(), "输出");

    let missing_err = coord.handle_hot_unplug("non-existent");
    assert!(matches!(
        missing_err,
        Err(AggregateClockError::DeviceNotFound { .. })
    ));

    Ok(())
}
