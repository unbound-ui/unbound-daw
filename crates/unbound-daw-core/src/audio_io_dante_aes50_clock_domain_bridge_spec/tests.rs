use super::*;

fn default_ptp(priority1: u8, priority2: u8) -> PtpGrandmasterProfile {
    PtpGrandmasterProfile {
        priority1,
        priority2,
        clock_class: 248,
        clock_accuracy: 33,
        domain_number: 0,
    }
}

fn default_policy() -> SwitchoverPolicyConfig {
    SwitchoverPolicyConfig {
        mode: SwitchoverMode::GracefulHoldoverThenFailover,
        failback: FailbackPolicy::AutoSmoothFailback,
        unlock_confirm_ticks: 2,
        holdover_grace_ms: 3_000,
        failback_stability_ticks: 3,
        failback_min_dwell_ms: 5_000,
        slew_rate_ppm_per_sec: 12.5,
    }
}

fn make_coord(policy: SwitchoverPolicyConfig) -> ClockDomainBridgeCoordinator {
    match ClockDomainBridgeCoordinator::new(policy) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败：{}", e);
            loop {}
        }
    }
}

fn dante_cfg(id: &str, priority: u16, p1: u8) -> ClockDomainConfig {
    ClockDomainConfig {
        domain_id: id.to_string(),
        kind: ClockDomainKind::DantePtpV2Aes67,
        sample_rate: NominalSampleRate::Hz48000,
        election_priority: priority,
        ptp_profile: Some(default_ptp(p1, 128)),
        allow_as_master: true,
        max_jitter_ns: 250.0,
        max_offset_ns: 1_000.0,
        max_missed_announces: 3,
    }
}

fn aes50_cfg(id: &str, is_96k: bool, priority: u16) -> ClockDomainConfig {
    ClockDomainConfig {
        domain_id: id.to_string(),
        kind: if is_96k {
            ClockDomainKind::Aes50Supermac96k
        } else {
            ClockDomainKind::Aes50Supermac48k
        },
        sample_rate: if is_96k {
            NominalSampleRate::Hz96000
        } else {
            NominalSampleRate::Hz48000
        },
        election_priority: priority,
        ptp_profile: None,
        allow_as_master: true,
        max_jitter_ns: 500.0,
        max_offset_ns: 2_000.0,
        max_missed_announces: 3,
    }
}

fn wc_cfg(id: &str, priority: u16) -> ClockDomainConfig {
    ClockDomainConfig {
        domain_id: id.to_string(),
        kind: ClockDomainKind::WordClockBnc,
        sample_rate: NominalSampleRate::Hz48000,
        election_priority: priority,
        ptp_profile: None,
        allow_as_master: true,
        max_jitter_ns: 120.0,
        max_offset_ns: 400.0,
        max_missed_announces: 2,
    }
}

fn bridge_cfg(id: &str, src: &str, dst: &str) -> AsrcBridgeConfig {
    AsrcBridgeConfig {
        bridge_id: id.to_string(),
        source_domain_id: src.to_string(),
        target_domain_id: dst.to_string(),
        channel_count: 64,
        quality: AsrcQualityMode::BalancedStudio,
        buffer: ElasticBufferConfig {
            capacity_frames: 256,
            target_fill_frames: 128,
            low_watermark_frames: 48,
            high_watermark_frames: 208,
            underrun_alert_threshold: 2,
            overrun_alert_threshold: 2,
        },
        ppm_tracker: PpmTrackerConfig {
            max_abs_ppm: 120.0,
            warning_abs_ppm: 50.0,
            smoothing_alpha: 0.5,
            max_slew_ppm_per_tick: 25.0,
        },
        enabled: true,
    }
}

fn ok_sig(ts_ms: u64) -> ClockDomainSignalTelemetry {
    ClockDomainSignalTelemetry {
        jitter_ns: 45.0,
        offset_ns: 110.0,
        missed_announce_count: 0,
        signal_present: true,
        timestamp_ms: ts_ms,
    }
}

fn bad_sig(ts_ms: u64) -> ClockDomainSignalTelemetry {
    ClockDomainSignalTelemetry {
        jitter_ns: 900.0,
        offset_ns: 4_500.0,
        missed_announce_count: 5,
        signal_present: false,
        timestamp_ms: ts_ms,
    }
}

#[test]
fn test_master_election_bmca_and_priority_ordering() {
    let mut coord = make_coord(default_policy());
    assert!(coord.register_domain(dante_cfg("dante-b", 10, 120)).is_ok());
    assert!(coord.register_domain(dante_cfg("dante-a", 10, 96)).is_ok());
    assert!(coord.register_domain(wc_cfg("wc-main", 20)).is_ok());
    assert!(
        coord
            .register_domain(aes50_cfg("aes50-96", true, 30))
            .is_ok()
    );
    assert_eq!(coord.elect_master(1_000), Ok("dante-a".to_string()));
    assert_eq!(coord.active_master_id(), Some("dante-a"));
    assert_eq!(coord.standby_master_id(), Some("dante-b".to_string()));
    assert_eq!(
        coord.domain("dante-a").map(|n| n.role),
        Some(ClockRole::Grandmaster)
    );
    assert_eq!(
        coord.domain("dante-b").map(|n| n.role),
        Some(ClockRole::StandbyMaster)
    );
    assert_eq!(coord.policy().unlock_confirm_ticks, 2);
}

#[test]
fn test_aes50_sample_rate_and_ptp_profile_validation() {
    let mut coord = make_coord(default_policy());
    let mut bad_aes50 = aes50_cfg("aes50-bad", false, 20);
    bad_aes50.sample_rate = NominalSampleRate::Hz96000;
    let err = coord.register_domain(bad_aes50);
    assert!(matches!(
        err,
        Err(ClockBridgeError::InvalidSampleRate { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("不支持标称采样率"));
    }
    let mut no_ptp = dante_cfg("dante-no-ptp", 10, 100);
    no_ptp.ptp_profile = None;
    let ptp_err = coord.register_domain(no_ptp);
    assert!(matches!(
        ptp_err,
        Err(ClockBridgeError::InvalidPtpProfile(_))
    ));
    if let Err(e) = ptp_err {
        assert!(e.to_string().contains("必须提供 PTP 主时钟配置"));
    }
}

#[test]
fn test_holdover_failover_and_smooth_failback_lifecycle() {
    let mut coord = make_coord(default_policy());
    assert!(coord.register_domain(dante_cfg("dante-gm", 10, 80)).is_ok());
    assert!(coord.register_domain(wc_cfg("wc-backup", 20)).is_ok());
    assert_eq!(coord.elect_master(1_000), Ok("dante-gm".to_string()));
    assert_eq!(
        coord.ingest_domain_telemetry("dante-gm", bad_sig(2_000)),
        Ok(None)
    );

    let hold = coord.ingest_domain_telemetry("dante-gm", bad_sig(3_000));
    assert!(matches!(
        hold,
        Ok(Some(SwitchoverEvent {
            kind: SwitchoverEventKind::HoldoverEntered,
            ..
        }))
    ));
    assert_eq!(coord.active_master_id(), Some("dante-gm"));

    let failover = coord.ingest_domain_telemetry("dante-gm", bad_sig(6_500));
    assert!(matches!(
        failover,
        Ok(Some(SwitchoverEvent { kind: SwitchoverEventKind::FailoverOnUnlock, to_master_id: Some(ref t), .. })) if t == "wc-backup"
    ));
    assert_eq!(coord.active_master_id(), Some("wc-backup"));

    assert_eq!(
        coord.ingest_domain_telemetry("dante-gm", ok_sig(8_000)),
        Ok(None)
    );
    assert_eq!(
        coord.ingest_domain_telemetry("dante-gm", ok_sig(10_000)),
        Ok(None)
    );
    let back = coord.ingest_domain_telemetry("dante-gm", ok_sig(12_000));
    assert!(matches!(
        back,
        Ok(Some(SwitchoverEvent { kind: SwitchoverEventKind::SmoothFailback, to_master_id: Some(ref t), .. })) if t == "dante-gm"
    ));
    assert_eq!(coord.active_master_id(), Some("dante-gm"));
    assert!(coord.event_log().len() >= 4);
}

#[test]
fn test_hold_current_master_disables_automatic_failback() {
    let mut policy = default_policy();
    policy.mode = SwitchoverMode::ImmediateFailover;
    policy.failback = FailbackPolicy::HoldCurrentMaster;
    policy.unlock_confirm_ticks = 1;
    policy.failback_stability_ticks = 1;
    policy.failback_min_dwell_ms = 0;

    let mut coord = make_coord(policy);
    assert!(coord.register_domain(dante_cfg("gm-1", 10, 80)).is_ok());
    assert!(coord.register_domain(wc_cfg("gm-2", 20)).is_ok());
    assert_eq!(coord.elect_master(100), Ok("gm-1".to_string()));
    assert!(matches!(
        coord.ingest_domain_telemetry("gm-1", bad_sig(200)),
        Ok(Some(SwitchoverEvent {
            kind: SwitchoverEventKind::FailoverOnUnlock,
            ..
        }))
    ));
    assert_eq!(coord.active_master_id(), Some("gm-2"));
    assert_eq!(coord.ingest_domain_telemetry("gm-1", ok_sig(500)), Ok(None));
    assert_eq!(coord.active_master_id(), Some("gm-2"));
}

#[test]
fn test_clock_loop_prevention_rejects_self_and_transitive_cycles() {
    let mut coord = make_coord(default_policy());
    assert!(coord.register_domain(dante_cfg("a", 10, 80)).is_ok());
    assert!(coord.register_domain(aes50_cfg("b", false, 20)).is_ok());
    assert!(coord.register_domain(wc_cfg("c", 30)).is_ok());

    assert!(matches!(
        coord.set_clock_reference("a", Some("a")),
        Err(ClockBridgeError::ClockLoopDetected(_))
    ));
    assert!(coord.set_clock_reference("b", Some("a")).is_ok());
    assert!(coord.set_clock_reference("c", Some("b")).is_ok());
    let cycle = coord.set_clock_reference("a", Some("c"));
    assert!(matches!(cycle, Err(ClockBridgeError::ClockLoopDetected(_))));
    if let Err(ClockBridgeError::ClockLoopDetected(path)) = cycle {
        assert!(path.len() >= 4);
    }
    let report = coord.detect_clock_loops();
    assert!(!report.has_loop);
    assert!(report.summary_zh.contains("无环路"));
    assert!(coord.set_clock_reference("c", None).is_ok());
}

#[test]
fn test_asrc_ppm_tracking_slew_clamping_and_ratio() {
    let mut coord = make_coord(default_policy());
    assert!(coord.register_domain(dante_cfg("dante-48", 10, 80)).is_ok());
    assert!(
        coord
            .register_domain(aes50_cfg("aes50-96", true, 20))
            .is_ok()
    );
    assert!(
        coord
            .register_bridge(bridge_cfg("br-48-96", "dante-48", "aes50-96"))
            .is_ok()
    );

    let lvl1 = coord.step_bridge(
        "br-48-96",
        AsrcFrameUpdate {
            observed_ppm: 60.0,
            produced_frames: 64,
            consumed_frames: 64,
        },
    );
    assert_eq!(lvl1, Ok(AsrcAlertLevel::Warning));
    if let Some(rt) = coord.bridge("br-48-96") {
        assert!((rt.nominal_ratio - 2.0).abs() < 1.0e-9);
        assert!((rt.tracked_ppm - 25.0).abs() < 1.0e-9);
        assert!((rt.effective_ratio - 2.00005).abs() < 1.0e-9);
        assert!((rt.buffer_fill_ratio() - 0.5).abs() < 1.0e-9);
        assert_eq!(rt.config.quality.filter_taps(), 96);
    } else {
        assert!(false, "未找到已注册桥接器");
    }

    let lvl2 = coord.step_bridge(
        "br-48-96",
        AsrcFrameUpdate {
            observed_ppm: 180.0,
            produced_frames: 64,
            consumed_frames: 64,
        },
    );
    assert_eq!(lvl2, Ok(AsrcAlertLevel::Critical));
}

#[test]
fn test_asrc_elastic_buffer_underrun_and_overrun_slips() {
    let mut coord = make_coord(default_policy());
    assert!(coord.register_domain(dante_cfg("src-dom", 10, 80)).is_ok());
    assert!(
        coord
            .register_domain(aes50_cfg("dst-dom", false, 20))
            .is_ok()
    );
    assert!(
        coord
            .register_bridge(bridge_cfg("br-slip", "src-dom", "dst-dom"))
            .is_ok()
    );

    assert_eq!(
        coord.step_bridge(
            "br-slip",
            AsrcFrameUpdate {
                observed_ppm: 5.0,
                produced_frames: 16,
                consumed_frames: 100
            }
        ),
        Ok(AsrcAlertLevel::Warning)
    );
    assert_eq!(
        coord.step_bridge(
            "br-slip",
            AsrcFrameUpdate {
                observed_ppm: 5.0,
                produced_frames: 0,
                consumed_frames: 100
            }
        ),
        Ok(AsrcAlertLevel::Warning)
    );
    assert_eq!(
        coord.step_bridge(
            "br-slip",
            AsrcFrameUpdate {
                observed_ppm: 5.0,
                produced_frames: 0,
                consumed_frames: 200
            }
        ),
        Ok(AsrcAlertLevel::Critical)
    );
    assert_eq!(coord.bridge("br-slip").map(|b| b.underrun_slips), Some(2));

    assert!(coord.reset_bridge_slips("br-slip").is_ok());
    assert_eq!(coord.bridge("br-slip").map(|b| b.underrun_slips), Some(0));
    assert_eq!(
        coord.step_bridge(
            "br-slip",
            AsrcFrameUpdate {
                observed_ppm: 2.0,
                produced_frames: 200,
                consumed_frames: 10
            }
        ),
        Ok(AsrcAlertLevel::Warning)
    );
    assert_eq!(coord.bridge("br-slip").map(|b| b.overrun_slips), Some(1));
}

#[test]
fn test_manual_override_dwell_holdoff_and_bridge_disable() {
    let mut coord = make_coord(default_policy());
    assert!(coord.register_domain(dante_cfg("d1", 10, 80)).is_ok());
    assert!(coord.register_domain(wc_cfg("d2", 20)).is_ok());
    assert_eq!(coord.elect_master(10_000), Ok("d1".to_string()));
    assert_eq!(
        coord.force_manual_master("d2", 12_000),
        Err(ClockBridgeError::FailoverInHoldoff {
            remaining_ms: 3_000
        })
    );
    assert!(matches!(
        coord.force_manual_master("d2", 16_000),
        Ok(SwitchoverEvent {
            kind: SwitchoverEventKind::ManualOverride,
            ..
        })
    ));
    assert_eq!(coord.active_master_id(), Some("d2"));

    assert!(
        coord
            .register_bridge(bridge_cfg("br-1", "d1", "d2"))
            .is_ok()
    );
    assert!(coord.set_bridge_enabled("br-1", false).is_ok());
    let disabled = coord.step_bridge(
        "br-1",
        AsrcFrameUpdate {
            observed_ppm: 0.0,
            produced_frames: 32,
            consumed_frames: 32,
        },
    );
    assert_eq!(
        disabled,
        Err(ClockBridgeError::BridgeDisabled("br-1".to_string()))
    );
}

#[test]
fn test_domain_removal_guard_when_referenced_by_bridge() {
    let mut coord = make_coord(default_policy());
    assert!(coord.register_domain(dante_cfg("d-a", 10, 80)).is_ok());
    assert!(coord.register_domain(aes50_cfg("d-b", false, 20)).is_ok());
    assert!(coord.register_domain(wc_cfg("d-c", 30)).is_ok());
    assert!(
        coord
            .register_bridge(bridge_cfg("br-ab", "d-a", "d-b"))
            .is_ok()
    );
    assert!(matches!(
        coord.remove_domain("d-a"),
        Err(ClockBridgeError::DomainInUseByBridge { .. })
    ));
    assert!(coord.remove_domain("d-c").is_ok());
    assert!(coord.domain("d-c").is_none());
}

#[test]
fn test_sync_health_report_reflects_healthy_degraded_and_critical_states() {
    let mut coord = make_coord(default_policy());
    assert!(coord.register_domain(dante_cfg("d-main", 10, 80)).is_ok());
    assert!(
        coord
            .register_domain(aes50_cfg("a-stage", false, 20))
            .is_ok()
    );
    assert!(
        coord
            .register_bridge(bridge_cfg("br-main", "d-main", "a-stage"))
            .is_ok()
    );

    let no_master = coord.build_health_report(100);
    assert_eq!(no_master.overall_severity, HealthSeverity::Critical);
    assert!(no_master.summary_zh.contains("严重异常"));

    assert_eq!(coord.elect_master(200), Ok("d-main".to_string()));
    let healthy = coord.build_health_report(300);
    assert_eq!(healthy.overall_severity, HealthSeverity::Healthy);
    assert_eq!(healthy.domains.len(), 2);
    assert_eq!(healthy.bridges.len(), 1);
    assert!(healthy.findings.is_empty());

    assert_eq!(
        coord.step_bridge(
            "br-main",
            AsrcFrameUpdate {
                observed_ppm: 65.0,
                produced_frames: 64,
                consumed_frames: 64
            }
        ),
        Ok(AsrcAlertLevel::Warning)
    );
    let degraded = coord.build_health_report(500);
    assert_eq!(degraded.overall_severity, HealthSeverity::Degraded);
    assert_eq!(degraded.findings.len(), 1);
    assert_eq!(degraded.findings[0].code, "ASRC_BRIDGE_WARNING");
}

#[test]
fn test_config_validation_error_messages_are_chinese() {
    let bad_policy = SwitchoverPolicyConfig {
        unlock_confirm_ticks: 0,
        ..default_policy()
    };
    if let Err(e) = ClockDomainBridgeCoordinator::new(bad_policy) {
        assert!(e.to_string().contains("失锁确认周期数"));
    } else {
        assert!(false, "应当拒绝无效切换策略");
    }
    let bad_buf = ElasticBufferConfig {
        capacity_frames: 64,
        target_fill_frames: 48,
        low_watermark_frames: 50,
        high_watermark_frames: 60,
        underrun_alert_threshold: 2,
        overrun_alert_threshold: 2,
    };
    if let Err(e) = bad_buf.validate() {
        assert!(e.to_string().contains("弹性缓冲水位"));
    } else {
        assert!(false, "应当拒绝无效缓冲水位");
    }
    let same_dom = bridge_cfg("br-self", "d1", "d1");
    if let Err(e) = same_dom.validate() {
        assert!(e.to_string().contains("自环"));
    } else {
        assert!(false, "应当拒绝自环桥接器");
    }
}

#[test]
fn test_enum_labels_and_helpers_coverage() {
    assert_eq!(
        ClockDomainKind::InternalOscillator.label_zh(),
        "本机内部晶振时钟域"
    );
    assert_eq!(NominalSampleRate::Hz44100.label_zh(), "44.1 kHz");
    assert_eq!(NominalSampleRate::Hz88200.label_zh(), "88.2 kHz");
    assert_eq!(ClockLockState::Faulted.label_zh(), "故障隔离");
    assert_eq!(ClockRole::BoundaryBridge.label_zh(), "边界桥接时钟");
    assert_eq!(ClockRole::Slave.label_zh(), "从时钟");
    assert_eq!(ClockRole::Isolated.label_zh(), "独立隔离时钟");
    assert_eq!(AsrcQualityMode::LowLatencyLive.filter_taps(), 32);
    assert_eq!(AsrcQualityMode::UltraLinearMastering.filter_taps(), 256);
    assert_eq!(AsrcQualityMode::LowLatencyLive.label_zh(), "低延迟现场模式");
    assert_eq!(
        AsrcQualityMode::UltraLinearMastering.label_zh(),
        "超线性母带模式"
    );
    assert_eq!(AsrcAlertLevel::Normal.label_zh(), "正常");
    assert_eq!(AsrcAlertLevel::Warning.label_zh(), "警告");
    assert_eq!(AsrcAlertLevel::Critical.label_zh(), "严重告警");
    assert_eq!(HealthSeverity::Healthy.label_zh(), "健康");
    assert_eq!(HealthSeverity::Degraded.label_zh(), "降级运行");
    assert_eq!(HealthSeverity::Critical.label_zh(), "严重异常");
}
