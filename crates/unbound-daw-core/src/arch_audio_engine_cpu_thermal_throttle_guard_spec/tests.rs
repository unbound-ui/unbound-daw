use super::*;

fn sample_at(
    timestamp_us: u64,
    temp_deci_c: i32,
    current_freq_mhz: u32,
    callback_load_permille: u16,
    xrun_count: u32,
    hw_flag: bool,
) -> ThermalSample {
    ThermalSample {
        timestamp_us,
        sensor: ThermalSensorKind::CpuPackage,
        temp_deci_c,
        current_freq_mhz,
        nominal_freq_mhz: 4000,
        callback_load_permille,
        callback_duration_us: u32::from(callback_load_permille) * 5,
        buffer_budget_us: 5333,
        xrun_count,
        hardware_throttle_flag: hw_flag,
    }
}

fn make_node(
    id: u64,
    label: &str,
    category: AudioNodeCategory,
    priority: u8,
    cost: u16,
    oversampling: u8,
    can_bypass: bool,
    live_armed: bool,
) -> AudioNodeProfile {
    AudioNodeProfile {
        node_id: NodeId(id),
        label: label.to_string(),
        category,
        priority,
        cpu_cost_permille: cost,
        oversampling_factor: oversampling,
        can_bypass,
        is_live_armed: live_armed,
        tail_sensitive: false,
        active: true,
    }
}

#[test]
fn presets_validate_and_error_messages_are_chinese() {
    let studio = ThermalGuardPolicy::studio_default(48_000);
    assert!(studio.is_ok());
    let live = ThermalGuardPolicy::live_stage_low_latency(96_000);
    assert!(live.is_ok());
    let laptop = ThermalGuardPolicy::laptop_battery_saver(44_100);
    assert!(laptop.is_ok());

    let err = ThermalGuardPolicy::studio_default(8_000);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.message_zh();
        assert!(msg.contains("采样率"));
    }

    let mut bad =
        ThermalGuardPolicy::studio_default(48_000).unwrap_or_else(|_| ThermalGuardPolicy {
            elevated_temp_deci_c: 700,
            warm_temp_deci_c: 650,
            hot_temp_deci_c: 800,
            critical_temp_deci_c: 900,
            emergency_temp_deci_c: 950,
            hysteresis_deci_c: 30,
            freq_drop_warn_permille: 850,
            freq_drop_throttle_permille: 700,
            freq_drop_critical_permille: 550,
            load_warn_permille: 700,
            load_throttle_permille: 800,
            load_critical_permille: 900,
            sustain_window_us: 1_000_000,
            escalation_dwell_us: 500_000,
            recovery_cooldown_us: 2_000_000,
            emergency_xrun_burst: 3,
            sample_rate_hz: 48_000,
            base_buffer_frames: 256,
            allowed_buffer_frames: vec![128, 256, 512],
            max_samples_retained: 64,
            max_audit_entries: 64,
            max_registered_nodes: 64,
            prefer_isolated_p_cores: true,
        });
    bad.warm_temp_deci_c = bad.elevated_temp_deci_c;
    assert!(bad.validate().is_err());
}

#[test]
fn escalation_and_protected_node_safety() {
    let policy = match ThermalGuardPolicy::studio_default(48_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut guard = match ThermalThrottleGuard::new(policy) {
        Ok(g) => g,
        Err(_) => return,
    };
    assert!(
        guard
            .register_core(CpuCoreInfo {
                core_id: CoreId(0),
                class: CoreClass::Performance,
                base_freq_mhz: 3600,
                max_turbo_freq_mhz: 5000,
                is_isolated: false,
            })
            .is_ok()
    );
    assert!(
        guard
            .register_core(CpuCoreInfo {
                core_id: CoreId(1),
                class: CoreClass::Performance,
                base_freq_mhz: 3600,
                max_turbo_freq_mhz: 5000,
                is_isolated: true,
            })
            .is_ok()
    );
    assert!(
        guard
            .register_core(CpuCoreInfo {
                core_id: CoreId(8),
                class: CoreClass::Efficiency,
                base_freq_mhz: 2400,
                max_turbo_freq_mhz: 3600,
                is_isolated: false,
            })
            .is_ok()
    );

    let mut node_map = BTreeMap::new();
    let nodes = vec![
        make_node(
            1,
            "主输出总线",
            AudioNodeCategory::MasterOutput,
            100,
            50,
            1,
            false,
            true,
        ),
        make_node(
            2,
            "现场监听轨",
            AudioNodeCategory::LiveInputMonitor,
            95,
            40,
            2,
            true,
            true,
        ),
        make_node(
            3,
            "频谱分析器",
            AudioNodeCategory::VisualAnalyzer,
            10,
            80,
            1,
            true,
            false,
        ),
        make_node(
            4,
            "母带饱和器",
            AudioNodeCategory::InsertEffect,
            40,
            150,
            4,
            true,
            false,
        ),
    ];
    for n in nodes {
        node_map.insert(n.node_id, n.clone());
        assert!(guard.register_node(n).is_ok());
    }

    assert_eq!(guard.select_realtime_p_cores(), vec![CoreId(1)]);

    let p1 = guard.ingest_sample(sample_at(1_000_000, 620, 4000, 450, 0, false));
    assert!(p1.is_ok());
    assert_eq!(guard.current_level(), ThermalLevel::Nominal);

    let p2 = guard.ingest_sample(sample_at(2_000_000, 820, 3500, 740, 0, false));
    assert!(p2.is_ok());
    assert_eq!(guard.current_level(), ThermalLevel::Elevated);
    assert_eq!(guard.capped_oversampling().get(&NodeId(4)), Some(&2));
    assert!(!guard.capped_oversampling().contains_key(&NodeId(2)));

    let p3 = guard.ingest_sample(sample_at(3_000_000, 890, 2900, 870, 1, true));
    assert!(p3.is_ok());
    assert_eq!(guard.current_level(), ThermalLevel::Throttling);
    assert!(guard.bypassed_nodes().contains(&NodeId(3)));
    assert_eq!(guard.current_buffer_frames(), 512);
    if let Ok(plan) = p3 {
        assert!(verify_master_never_bypassed(&plan, &node_map));
    }

    let p4 = guard.ingest_sample(sample_at(4_000_000, 960, 2200, 960, 1, true));
    assert!(p4.is_ok());
    assert_eq!(guard.current_level(), ThermalLevel::Critical);
    assert!(guard.bypassed_nodes().contains(&NodeId(4)));
    assert!(!guard.bypassed_nodes().contains(&NodeId(1)));
    assert!(!guard.bypassed_nodes().contains(&NodeId(2)));

    let report = guard.audit_report();
    assert!(report.compliant);
    assert_eq!(report.escalation_count, 3);
}

#[test]
fn hysteresis_and_cooldown_prevent_oscillation() {
    let policy = match ThermalGuardPolicy::studio_default(48_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut guard = match ThermalThrottleGuard::new(policy) {
        Ok(g) => g,
        Err(_) => return,
    };

    assert!(
        guard
            .ingest_sample(sample_at(1_000_000, 880, 3000, 860, 0, false))
            .is_ok()
    );
    assert_eq!(guard.current_level(), ThermalLevel::Throttling);

    assert!(
        guard
            .ingest_sample(sample_at(2_000_000, 700, 4000, 300, 0, false))
            .is_ok()
    );
    assert_eq!(guard.current_level(), ThermalLevel::Throttling);

    assert!(
        guard
            .ingest_sample(sample_at(6_000_000, 790, 4000, 300, 0, false))
            .is_ok()
    );
    assert_eq!(guard.current_level(), ThermalLevel::Throttling);

    assert!(
        guard
            .ingest_sample(sample_at(6_500_000, 750, 4000, 300, 0, false))
            .is_ok()
    );
    assert_eq!(guard.current_level(), ThermalLevel::Elevated);

    assert!(
        guard
            .ingest_sample(sample_at(7_000_000, 600, 4000, 200, 0, false))
            .is_ok()
    );
    assert_eq!(guard.current_level(), ThermalLevel::Elevated);

    assert!(
        guard
            .ingest_sample(sample_at(11_000_000, 600, 4000, 200, 0, false))
            .is_ok()
    );
    assert_eq!(guard.current_level(), ThermalLevel::Nominal);
}

#[test]
fn emergency_xrun_burst_bypasses_dwell_time() {
    let policy = match ThermalGuardPolicy::live_stage_low_latency(48_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut guard = match ThermalThrottleGuard::new(policy) {
        Ok(g) => g,
        Err(_) => return,
    };

    assert!(
        guard
            .ingest_sample(sample_at(1_000_000, 790, 3400, 700, 0, false))
            .is_ok()
    );
    assert_eq!(guard.current_level(), ThermalLevel::Elevated);

    let plan = guard.ingest_sample(sample_at(1_050_000, 790, 3400, 950, 4, false));
    assert!(plan.is_ok());
    assert_eq!(guard.current_level(), ThermalLevel::Emergency);
    assert_eq!(guard.current_tier(), DegradationTier::SafeLimiterHold);
}

#[test]
fn slope_prediction_and_headroom_report() {
    let policy = match ThermalGuardPolicy::studio_default(48_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    let samples = vec![
        sample_at(0, 700, 4000, 500, 0, false),
        sample_at(2_000_000, 740, 3800, 600, 0, false),
    ];
    let slope = estimate_temp_slope_deci_c_per_sec(&samples);
    assert_eq!(slope, Ok(20));
    assert_eq!(classify_trend(20), ThermalTrend::Warming);
    assert_eq!(predict_temp_after_ms(740, 20, 5000), 840);

    let report = compute_headroom_report(&samples[1], 20, &policy);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.margin_to_critical_deci_c, 200);
        assert_eq!(r.estimated_seconds_to_critical, Some(10));
        assert_eq!(r.freq_ratio_permille, 950);
    }
}

#[test]
fn buffer_budget_and_validation_guards() {
    let budget = compute_buffer_budget_us(256, 48_000);
    assert_eq!(budget, Ok(5333));
    assert!(compute_buffer_budget_us(0, 48_000).is_err());
    assert!(compute_freq_ratio_permille(0, 4000).is_err());
    assert_eq!(compute_freq_ratio_permille(4400, 4000), Ok(1000));

    let policy = match ThermalGuardPolicy::studio_default(48_000) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut guard = match ThermalThrottleGuard::new(policy) {
        Ok(g) => g,
        Err(_) => return,
    };
    assert!(
        guard
            .ingest_sample(sample_at(2_000_000, 600, 4000, 400, 0, false))
            .is_ok()
    );
    assert!(
        guard
            .ingest_sample(sample_at(1_000_000, 600, 4000, 400, 0, false))
            .is_err()
    );
    assert!(
        guard
            .ingest_sample(sample_at(3_000_000, 2000, 4000, 400, 0, false))
            .is_err()
    );
}

#[test]
fn fingerprint_determinism_and_manual_reset() {
    let make_guard = || {
        let p = ThermalGuardPolicy::studio_default(48_000).ok()?;
        let mut g = ThermalThrottleGuard::new(p).ok()?;
        g.register_node(make_node(
            9,
            "延迟效果器",
            AudioNodeCategory::InsertEffect,
            30,
            100,
            4,
            true,
            false,
        ))
        .ok()?;
        g.ingest_sample(sample_at(1_000_000, 880, 3000, 860, 0, false))
            .ok()?;
        Some(g)
    };

    let g1 = make_guard();
    let g2 = make_guard();
    assert!(g1.is_some() && g2.is_some());
    if let (Some(mut a), Some(b)) = (g1, g2) {
        assert_eq!(a.compute_fingerprint(), b.compute_fingerprint());
        assert!(a.reset_to_nominal(2_000_000).is_ok());
        assert_eq!(a.current_level(), ThermalLevel::Nominal);
        assert_eq!(a.current_buffer_frames(), 256);
        assert!(a.bypassed_nodes().is_empty());
        assert!(a.capped_oversampling().is_empty());
    }
}
