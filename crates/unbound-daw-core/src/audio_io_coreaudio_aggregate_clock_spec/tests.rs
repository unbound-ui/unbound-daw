use super::{
    AggregateClockError, AggregateClockPolicy, AggregateDeviceSpec, ClockSourceQuality,
    CoreAudioAggregateSpecRegistry, CoreAudioSubDevice, CoreAudioTransportKind,
    DriftCompensationQuality, DriftEnforcementMode, DriftQualityProfile,
    MasterClockSelectionPolicy, RuntimeClockAction, RuntimeClockDriftSample,
    RuntimeClockHealthLevel, SampleRateSyncPolicy, compute_frames_drift_per_minute_x100,
    compute_one_frame_drift_interval_ms, evaluate_runtime_clock_health, frames_to_micros,
    validate_and_resolve_aggregate_clock,
};
use std::collections::BTreeSet;

fn make_rates(rates: &[u32]) -> BTreeSet<u32> {
    rates.iter().copied().collect()
}

fn make_sub_device(
    uid: &str,
    name: &str,
    transport: CoreAudioTransportKind,
    clock_domain_id: u32,
    clock_source: ClockSourceQuality,
    nominal_rate: u32,
    supported: &[u32],
) -> CoreAudioSubDevice {
    CoreAudioSubDevice {
        uid: uid.to_string(),
        display_name: name.to_string(),
        transport,
        clock_domain_id,
        clock_source,
        nominal_sample_rate_hz: nominal_rate,
        supported_sample_rates_hz: make_rates(supported),
        input_channels: 2,
        output_channels: 2,
        io_buffer_frames: 128,
        safety_offset_frames: 32,
        device_latency_frames: 64,
        is_active: true,
        drift_compensation_enabled: false,
        drift_compensation_quality: DriftCompensationQuality::Medium,
        measured_drift_ppm: 12,
        hardware_clock_locked: false,
    }
}

#[test]
fn test_external_hardware_clock_election_and_shared_domain_drift_normalization() {
    let mut master_wc = make_sub_device(
        "dev-tb-master",
        "雷雳主声卡",
        CoreAudioTransportKind::Thunderbolt,
        100,
        ClockSourceQuality::ExternalWordClock,
        48_000,
        &[44_100, 48_000, 96_000],
    );
    master_wc.hardware_clock_locked = true;
    master_wc.drift_compensation_enabled = true;
    master_wc.measured_drift_ppm = 0;

    let mut locked_slave = make_sub_device(
        "dev-adat-slave",
        "ADAT 扩展话放",
        CoreAudioTransportKind::Thunderbolt,
        100,
        ClockSourceQuality::SpdifOrAdat,
        48_000,
        &[48_000, 96_000],
    );
    locked_slave.hardware_clock_locked = true;
    locked_slave.drift_compensation_enabled = true;
    locked_slave.measured_drift_ppm = 1;

    let mut usb_aux = make_sub_device(
        "dev-usb-aux",
        "USB 合成器声卡",
        CoreAudioTransportKind::Usb,
        0,
        ClockSourceQuality::InternalCrystal,
        44_100,
        &[44_100, 48_000],
    );
    usb_aux.drift_compensation_enabled = false;
    usb_aux.measured_drift_ppm = 25;

    let spec = AggregateDeviceSpec {
        aggregate_uid: "agg-studio-main".to_string(),
        display_name: "棚内多接口聚合设备".to_string(),
        is_stacked_aggregate: false,
        sub_devices: vec![usb_aux, locked_slave, master_wc],
        policy: AggregateClockPolicy::default(),
    };

    let Ok(plan) = validate_and_resolve_aggregate_clock(&spec) else {
        assert!(false, "合法多设备聚合规划不应失败");
        return;
    };

    assert_eq!(plan.master_clock_uid, "dev-tb-master");
    assert_eq!(plan.resolved_sample_rate_hz, 48_000);
    assert_eq!(plan.active_sub_device_count, 3);
    assert_eq!(plan.drift_corrected_sub_device_count, 1);
    assert_eq!(plan.retune_actions.len(), 1);
    assert_eq!(plan.retune_actions[0].sub_device_uid, "dev-usb-aux");
    assert_eq!(plan.retune_actions[0].from_rate_hz, 44_100);
    assert_eq!(plan.retune_actions[0].to_rate_hz, 48_000);

    let Some(master_dec) = plan.drift_decisions.get("dev-tb-master") else {
        assert!(false, "缺少主时钟决策记录");
        return;
    };
    assert!(master_dec.is_master_clock);
    assert!(!master_dec.required_drift_enabled);
    assert_eq!(master_dec.resolved_drift_quality, None);
    assert_eq!(master_dec.alignment_compensation_frames, 32);

    let Some(slave_dec) = plan.drift_decisions.get("dev-adat-slave") else {
        assert!(false, "缺少同域从设备决策记录");
        return;
    };
    assert!(slave_dec.shares_master_clock_domain);
    assert!(!slave_dec.required_drift_enabled);

    let Some(usb_dec) = plan.drift_decisions.get("dev-usb-aux") else {
        assert!(false, "缺少独立时钟域 USB 子设备决策记录");
        return;
    };
    assert!(!usb_dec.shares_master_clock_domain);
    assert!(usb_dec.required_drift_enabled);
    assert_eq!(
        usb_dec.resolved_drift_quality,
        Some(DriftCompensationQuality::Medium)
    );
    assert_eq!(usb_dec.estimated_src_latency_frames, 32);
    assert_eq!(usb_dec.alignment_compensation_frames, 0);
    assert_eq!(plan.max_path_latency_frames, 128);
    assert_ne!(plan.plan_fingerprint_fnv1a64, 0);
}

#[test]
fn test_strict_validation_rejects_master_drift_and_missing_slave_drift() {
    let mut master = make_sub_device(
        "dev-master",
        "主声卡",
        CoreAudioTransportKind::BuiltIn,
        1,
        ClockSourceQuality::InternalCrystal,
        48_000,
        &[48_000],
    );
    master.drift_compensation_enabled = true;

    let mut slave = make_sub_device(
        "dev-slave",
        "副声卡",
        CoreAudioTransportKind::Usb,
        2,
        ClockSourceQuality::InternalCrystal,
        48_000,
        &[48_000],
    );
    slave.drift_compensation_enabled = false;

    let mut policy = AggregateClockPolicy::default();
    policy.master_selection = MasterClockSelectionPolicy::ExplicitUid("dev-master".to_string());
    policy.sample_rate_sync = SampleRateSyncPolicy::StrictExactMatch;
    policy.drift_mode = DriftEnforcementMode::StrictValidate;

    let spec = AggregateDeviceSpec {
        aggregate_uid: "agg-strict".to_string(),
        display_name: "严格校验聚合设备".to_string(),
        is_stacked_aggregate: false,
        sub_devices: vec![master.clone(), slave.clone()],
        policy: policy.clone(),
    };

    let err = validate_and_resolve_aggregate_clock(&spec);
    assert_eq!(
        err,
        Err(AggregateClockError::MasterDriftCompensationForbidden {
            uid: "dev-master".to_string(),
        })
    );
    if let Err(e) = err {
        assert!(e.message_zh().contains("主时钟子设备"));
    }

    master.drift_compensation_enabled = false;
    let spec_missing_drift = AggregateDeviceSpec {
        aggregate_uid: "agg-strict".to_string(),
        display_name: "严格校验聚合设备".to_string(),
        is_stacked_aggregate: false,
        sub_devices: vec![master.clone(), slave.clone()],
        policy: policy.clone(),
    };
    assert_eq!(
        validate_and_resolve_aggregate_clock(&spec_missing_drift),
        Err(AggregateClockError::MissingDriftCompensationStrict {
            uid: "dev-slave".to_string(),
        })
    );

    slave.drift_compensation_enabled = true;
    slave.drift_compensation_quality = DriftCompensationQuality::Low;
    policy.drift_quality_profile = DriftQualityProfile::MasteringHighQuality;
    let spec_low_quality = AggregateDeviceSpec {
        aggregate_uid: "agg-strict".to_string(),
        display_name: "严格校验聚合设备".to_string(),
        is_stacked_aggregate: false,
        sub_devices: vec![master, slave],
        policy,
    };
    assert_eq!(
        validate_and_resolve_aggregate_clock(&spec_low_quality),
        Err(AggregateClockError::DriftQualityBelowProfileStrict {
            uid: "dev-slave".to_string(),
            current: DriftCompensationQuality::Low,
            minimum: DriftCompensationQuality::High,
        })
    );
}

#[test]
fn test_sample_rate_fallback_to_common_rate_and_strict_mismatch() {
    let dev_a = make_sub_device(
        "dev-a",
        "声卡甲",
        CoreAudioTransportKind::BuiltIn,
        10,
        ClockSourceQuality::InternalCrystal,
        48_000,
        &[44_100, 48_000],
    );
    let dev_b = make_sub_device(
        "dev-b",
        "声卡乙",
        CoreAudioTransportKind::Usb,
        20,
        ClockSourceQuality::InternalCrystal,
        44_100,
        &[44_100, 48_000, 88_200],
    );

    let mut policy = AggregateClockPolicy::default();
    policy.target_sample_rate_hz = 96_000;
    policy.sample_rate_sync = SampleRateSyncPolicy::FallbackToCommonRate;

    let spec = AggregateDeviceSpec {
        aggregate_uid: "agg-fallback".to_string(),
        display_name: "采样率回退测试".to_string(),
        is_stacked_aggregate: false,
        sub_devices: vec![dev_a.clone(), dev_b.clone()],
        policy,
    };

    let Ok(plan) = validate_and_resolve_aggregate_clock(&spec) else {
        assert!(false, "公共采样率回退策略应当成功");
        return;
    };
    assert_eq!(plan.resolved_sample_rate_hz, 48_000);
    assert_eq!(plan.retune_actions.len(), 1);
    assert_eq!(plan.retune_actions[0].sub_device_uid, "dev-b");

    let mut strict_policy = AggregateClockPolicy::default();
    strict_policy.target_sample_rate_hz = 48_000;
    strict_policy.sample_rate_sync = SampleRateSyncPolicy::StrictExactMatch;
    let strict_spec = AggregateDeviceSpec {
        aggregate_uid: "agg-strict-rate".to_string(),
        display_name: "严格采样率测试".to_string(),
        is_stacked_aggregate: false,
        sub_devices: vec![dev_a, dev_b],
        policy: strict_policy,
    };
    assert_eq!(
        validate_and_resolve_aggregate_clock(&strict_spec),
        Err(AggregateClockError::SampleRateMismatchStrict {
            uid: "dev-b".to_string(),
            current_hz: 44_100,
            target_hz: 48_000,
        })
    );
}

#[test]
fn test_bluetooth_master_rejected_and_stacked_aggregate_blocked() {
    let bt = make_sub_device(
        "dev-bt",
        "蓝牙耳机",
        CoreAudioTransportKind::Bluetooth,
        0,
        ClockSourceQuality::InternalCrystal,
        48_000,
        &[48_000],
    );

    let spec_bt = AggregateDeviceSpec {
        aggregate_uid: "agg-bt".to_string(),
        display_name: "蓝牙聚合测试".to_string(),
        is_stacked_aggregate: false,
        sub_devices: vec![bt.clone()],
        policy: AggregateClockPolicy::default(),
    };
    assert_eq!(
        validate_and_resolve_aggregate_clock(&spec_bt),
        Err(AggregateClockError::BluetoothMasterDisallowed {
            uid: "dev-bt".to_string(),
        })
    );

    let spec_stacked = AggregateDeviceSpec {
        aggregate_uid: "agg-stacked".to_string(),
        display_name: "堆叠聚合测试".to_string(),
        is_stacked_aggregate: true,
        sub_devices: vec![bt],
        policy: AggregateClockPolicy::default(),
    };
    assert_eq!(
        validate_and_resolve_aggregate_clock(&spec_stacked),
        Err(AggregateClockError::StackedAggregateNotAllowed {
            aggregate_uid: "agg-stacked".to_string(),
        })
    );
}

#[test]
fn test_drift_limit_and_latency_budget_enforcement() {
    let master = make_sub_device(
        "dev-main",
        "主接口",
        CoreAudioTransportKind::Pci,
        1,
        ClockSourceQuality::InternalCrystal,
        48_000,
        &[48_000],
    );
    let mut drifting = make_sub_device(
        "dev-drift",
        "高漂移副接口",
        CoreAudioTransportKind::Usb,
        2,
        ClockSourceQuality::InternalCrystal,
        48_000,
        &[48_000],
    );
    drifting.measured_drift_ppm = -310;

    let spec_over_drift = AggregateDeviceSpec {
        aggregate_uid: "agg-drift".to_string(),
        display_name: "漂移越界测试".to_string(),
        is_stacked_aggregate: false,
        sub_devices: vec![master.clone(), drifting.clone()],
        policy: AggregateClockPolicy::default(),
    };
    assert_eq!(
        validate_and_resolve_aggregate_clock(&spec_over_drift),
        Err(AggregateClockError::DriftExceedsMaxLimit {
            uid: "dev-drift".to_string(),
            measured_abs_ppm: 310,
            max_ppm: 250,
        })
    );

    drifting.measured_drift_ppm = 20;
    let mut tight_budget = AggregateClockPolicy::default();
    tight_budget.max_aggregate_latency_frames = Some(100);
    let spec_over_budget = AggregateDeviceSpec {
        aggregate_uid: "agg-budget".to_string(),
        display_name: "延迟预算越界测试".to_string(),
        is_stacked_aggregate: false,
        sub_devices: vec![master, drifting],
        policy: tight_budget,
    };
    assert_eq!(
        validate_and_resolve_aggregate_clock(&spec_over_budget),
        Err(AggregateClockError::AggregateLatencyExceedsBudget {
            computed_frames: 128,
            max_frames: 100,
        })
    );
}

#[test]
fn test_math_helpers_and_runtime_clock_health_evaluation() {
    assert_eq!(frames_to_micros(480, 48_000), Ok(10_000));
    assert_eq!(
        frames_to_micros(480, 0),
        Err(AggregateClockError::InvalidSampleRate {
            uid: None,
            rate_hz: 0,
        })
    );
    assert_eq!(compute_one_frame_drift_interval_ms(0, 48_000), None);
    assert_eq!(compute_one_frame_drift_interval_ms(100, 48_000), Some(209));
    assert_eq!(compute_frames_drift_per_minute_x100(100, 48_000), 28_800);

    let dev_a = make_sub_device(
        "dev-master",
        "主时钟",
        CoreAudioTransportKind::Thunderbolt,
        1,
        ClockSourceQuality::InternalCrystal,
        48_000,
        &[48_000],
    );
    let dev_b = make_sub_device(
        "dev-usb",
        "副时钟",
        CoreAudioTransportKind::Usb,
        2,
        ClockSourceQuality::InternalCrystal,
        48_000,
        &[48_000],
    );
    let policy = AggregateClockPolicy::default();
    let spec = AggregateDeviceSpec {
        aggregate_uid: "agg-rt".to_string(),
        display_name: "运行期健康测试".to_string(),
        is_stacked_aggregate: false,
        sub_devices: vec![dev_a, dev_b],
        policy: policy.clone(),
    };
    let Ok(plan) = validate_and_resolve_aggregate_clock(&spec) else {
        assert!(false, "运行期测试基线规划不应失败");
        return;
    };

    let warn_samples = vec![RuntimeClockDriftSample {
        timestamp_ms: 1000,
        sub_device_uid: "dev-usb".to_string(),
        measured_drift_ppm: 65,
        sample_rate_changed: false,
        master_disconnected: false,
        src_buffer_underrun_count: 1,
        src_buffer_overrun_count: 0,
    }];
    let Ok(warn_report) = evaluate_runtime_clock_health(&plan, &policy, &warn_samples) else {
        assert!(false, "告警样本评估不应报错");
        return;
    };
    assert_eq!(warn_report.level, RuntimeClockHealthLevel::Warning);
    assert_eq!(
        warn_report.recommended_action,
        RuntimeClockAction::IncreaseDriftQuality
    );
    assert_eq!(warn_report.total_src_glitches, 1);

    let lost_master_samples = vec![RuntimeClockDriftSample {
        timestamp_ms: 2000,
        sub_device_uid: "dev-master".to_string(),
        measured_drift_ppm: 0,
        sample_rate_changed: false,
        master_disconnected: true,
        src_buffer_underrun_count: 0,
        src_buffer_overrun_count: 0,
    }];
    let Ok(crit_report) = evaluate_runtime_clock_health(&plan, &policy, &lost_master_samples)
    else {
        assert!(false, "主时钟失联样本评估不应报错");
        return;
    };
    assert_eq!(crit_report.level, RuntimeClockHealthLevel::Critical);
    assert_eq!(
        crit_report.recommended_action,
        RuntimeClockAction::ReElectMasterClock
    );
}

#[test]
fn test_registry_pool_audit_and_shared_sub_device_detection() {
    let mut registry = CoreAudioAggregateSpecRegistry::new();
    assert!(registry.is_empty());

    let shared_dev = make_sub_device(
        "dev-shared",
        "共享物理接口",
        CoreAudioTransportKind::BuiltIn,
        1,
        ClockSourceQuality::InternalCrystal,
        48_000,
        &[48_000],
    );
    let aux_dev = make_sub_device(
        "dev-aux",
        "扩展接口",
        CoreAudioTransportKind::Usb,
        2,
        ClockSourceQuality::InternalCrystal,
        48_000,
        &[48_000],
    );

    let spec_ok = AggregateDeviceSpec {
        aggregate_uid: "agg-1".to_string(),
        display_name: "正常聚合".to_string(),
        is_stacked_aggregate: false,
        sub_devices: vec![shared_dev.clone(), aux_dev],
        policy: AggregateClockPolicy::default(),
    };
    let mut inactive_shared = shared_dev;
    inactive_shared.is_active = false;
    let spec_bad = AggregateDeviceSpec {
        aggregate_uid: "agg-2".to_string(),
        display_name: "离线异常聚合".to_string(),
        is_stacked_aggregate: false,
        sub_devices: vec![inactive_shared],
        policy: AggregateClockPolicy::default(),
    };

    assert_eq!(registry.register(spec_ok), Ok(()));
    assert_eq!(registry.register(spec_bad), Ok(()));
    assert_eq!(registry.len(), 2);
    assert!(registry.get("agg-1").is_some());

    let audit = registry.audit_pool();
    assert_eq!(audit.total_aggregates, 2);
    assert_eq!(audit.valid_aggregates, 1);
    assert_eq!(audit.invalid_aggregates.len(), 1);
    assert!(audit.invalid_aggregates.contains_key("agg-2"));
    assert!(audit.shared_sub_device_uids.contains("dev-shared"));
}
