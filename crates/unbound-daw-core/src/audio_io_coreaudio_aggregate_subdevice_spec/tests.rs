use super::*;

fn make_rates(values: &[u32]) -> BTreeSet<u32> {
    values.iter().copied().collect()
}

fn make_subdevice(
    uid: &str,
    transport: SubDeviceTransport,
    tier: ClockStabilityTier,
    in_ch: u16,
    out_ch: u16,
    nominal_hz: u32,
    rates: &[u32],
    safety_offset: u32,
    drift_ppm: u32,
) -> SubDeviceSpec {
    SubDeviceSpec {
        uid: uid.to_string(),
        display_name: format!("设备-{uid}"),
        transport,
        input_channels: in_ch,
        output_channels: out_ch,
        nominal_sample_rate_hz: nominal_hz,
        supported_sample_rates_hz: make_rates(rates),
        safety_offset_frames: safety_offset,
        stability_tier: tier,
        clock_state: SubDeviceClockState {
            measured_drift_ppm: drift_ppm,
            is_online: true,
            has_external_clock_lock: false,
        },
        requested_drift_compensation: None,
        requested_drift_quality: None,
    }
}

#[test]
fn auto_selects_best_master_and_enables_drift_on_slaves() {
    let usb_mic = make_subdevice(
        "usb.mic.1",
        SubDeviceTransport::Usb,
        ClockStabilityTier::HardwareCrystal,
        2,
        0,
        48_000,
        &[44_100, 48_000, 96_000],
        64,
        120,
    );
    let mut tb_iface = make_subdevice(
        "tb.iface.1",
        SubDeviceTransport::Thunderbolt,
        ClockStabilityTier::WordClockOrPtp,
        8,
        8,
        48_000,
        &[48_000, 96_000],
        32,
        10,
    );
    tb_iface.clock_state.has_external_clock_lock = true;

    let policy = AggregateDevicePolicy::default();
    let plan = match plan_aggregate_topology(&[usb_mic, tb_iface], &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "规划应成功: {err}");
            return;
        }
    };

    assert_eq!(plan.master_clock_uid, "tb.iface.1");
    assert_eq!(plan.common_sample_rate_hz, 96_000);
    assert_eq!(plan.total_input_channels, 10);
    assert_eq!(plan.total_output_channels, 8);

    let master = plan.nodes.get("tb.iface.1");
    assert!(master.is_some());
    if let Some(m) = master {
        assert!(m.is_master_clock);
        assert!(!m.drift_compensation_enabled);
    }

    let slave = plan.nodes.get("usb.mic.1");
    assert!(slave.is_some());
    if let Some(s) = slave {
        assert!(!s.is_master_clock);
        assert!(s.drift_compensation_enabled);
        assert_eq!(s.drift_quality, DriftCompensationQuality::High);
    }

    assert!(format_topology_summary_zh(&plan).contains("主时钟=tb.iface.1"));
}

#[test]
fn strict_mode_rejects_drift_enabled_on_master() {
    let mut master = make_subdevice(
        "builtin.out",
        SubDeviceTransport::BuiltIn,
        ClockStabilityTier::HardwareCrystal,
        0,
        2,
        48_000,
        &[48_000],
        32,
        0,
    );
    master.requested_drift_compensation = Some(true);

    let policy = AggregateDevicePolicy {
        strict_drift_override: true,
        master_clock_policy: MasterClockPolicy::ExplicitUid("builtin.out".to_string()),
        ..AggregateDevicePolicy::default()
    };

    let err = plan_aggregate_topology(&[master], &policy);
    assert_eq!(
        err,
        Err(AggregateDeviceError::MasterClockDriftForbidden(
            "builtin.out".to_string()
        ))
    );
}

#[test]
fn relaxed_mode_forces_master_drift_off_with_warning() {
    let mut master = make_subdevice(
        "builtin.out",
        SubDeviceTransport::BuiltIn,
        ClockStabilityTier::HardwareCrystal,
        0,
        2,
        48_000,
        &[48_000],
        32,
        0,
    );
    master.requested_drift_compensation = Some(true);

    let policy = AggregateDevicePolicy {
        strict_drift_override: false,
        master_clock_policy: MasterClockPolicy::ExplicitUid("builtin.out".to_string()),
        ..AggregateDevicePolicy::default()
    };

    let plan = match plan_aggregate_topology(&[master], &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "非严格模式应强制关闭并成功: {err}");
            return;
        }
    };

    if let Some(m) = plan.nodes.get("builtin.out") {
        assert!(!m.drift_compensation_enabled);
    } else {
        assert!(false, "应包含主时钟节点");
    }
    assert!(!plan.warnings_zh.is_empty());
}

#[test]
fn sample_rate_negotiation_policies_work() {
    let dev_a = make_subdevice(
        "a",
        SubDeviceTransport::Usb,
        ClockStabilityTier::HardwareCrystal,
        2,
        2,
        48_000,
        &[44_100, 48_000, 96_000],
        64,
        15,
    );
    let dev_b = make_subdevice(
        "b",
        SubDeviceTransport::BuiltIn,
        ClockStabilityTier::HardwareCrystal,
        2,
        2,
        44_100,
        &[44_100, 48_000],
        32,
        10,
    );

    let target_ok = negotiate_common_sample_rate(
        &[dev_a.clone(), dev_b.clone()],
        "b",
        SampleRateNegotiationPolicy::PreferTargetRate(44_100),
    );
    assert_eq!(target_ok, Ok(44_100));

    let target_fallback = negotiate_common_sample_rate(
        &[dev_a.clone(), dev_b.clone()],
        "b",
        SampleRateNegotiationPolicy::PreferTargetRate(192_000),
    );
    assert_eq!(target_fallback, Ok(48_000));

    let lock_master = negotiate_common_sample_rate(
        &[dev_a, dev_b],
        "b",
        SampleRateNegotiationPolicy::LockToMasterNominal,
    );
    assert_eq!(lock_master, Ok(44_100));
}

#[test]
fn rejects_no_common_sample_rate_and_nested_aggregate() {
    let dev_a = make_subdevice(
        "a",
        SubDeviceTransport::Usb,
        ClockStabilityTier::HardwareCrystal,
        2,
        0,
        48_000,
        &[48_000],
        64,
        0,
    );
    let dev_b = make_subdevice(
        "b",
        SubDeviceTransport::Usb,
        ClockStabilityTier::HardwareCrystal,
        0,
        2,
        44_100,
        &[44_100],
        64,
        0,
    );
    let policy = AggregateDevicePolicy::default();
    assert_eq!(
        plan_aggregate_topology(&[dev_a, dev_b], &policy),
        Err(AggregateDeviceError::NoCommonSampleRate)
    );

    let nested = make_subdevice(
        "nested.agg",
        SubDeviceTransport::Aggregate,
        ClockStabilityTier::SoftwareSynced,
        2,
        2,
        48_000,
        &[48_000],
        64,
        0,
    );
    assert_eq!(
        plan_aggregate_topology(&[nested], &policy),
        Err(AggregateDeviceError::NestedAggregateForbidden(
            "nested.agg".to_string()
        ))
    );
}

#[test]
fn validates_drift_threshold_and_quality_codes() {
    let master = make_subdevice(
        "master",
        SubDeviceTransport::Pci,
        ClockStabilityTier::WordClockOrPtp,
        8,
        8,
        48_000,
        &[48_000],
        16,
        0,
    );
    let mut slave = make_subdevice(
        "slave",
        SubDeviceTransport::Bluetooth,
        ClockStabilityTier::WirelessPacketized,
        0,
        2,
        48_000,
        &[48_000],
        128,
        6_500,
    );
    let policy = AggregateDevicePolicy::default();
    assert_eq!(
        plan_aggregate_topology(&[master.clone(), slave.clone()], &policy),
        Err(AggregateDeviceError::DriftExceedsThreshold {
            uid: "slave".to_string(),
            drift_ppm: 6_500,
            limit_ppm: 5_000,
        })
    );

    slave.clock_state.measured_drift_ppm = 300;
    slave.requested_drift_quality = Some(DriftCompensationQuality::Maximum);
    let plan = match plan_aggregate_topology(&[master, slave], &policy) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "降低漂移后应成功: {err}");
            return;
        }
    };
    if let Some(node) = plan.nodes.get("slave") {
        assert_eq!(node.drift_quality.raw_code(), 127);
    } else {
        assert!(false, "应包含从属节点");
    }

    assert_eq!(
        DriftCompensationQuality::from_raw_code(64),
        Ok(DriftCompensationQuality::Medium)
    );
    assert_eq!(
        DriftCompensationQuality::from_raw_code(55),
        Err(AggregateDeviceError::InvalidDriftQualityRaw(55))
    );
}

#[test]
fn master_failover_promotes_next_best_online_device() {
    let master = make_subdevice(
        "m1",
        SubDeviceTransport::Thunderbolt,
        ClockStabilityTier::WordClockOrPtp,
        8,
        8,
        48_000,
        &[48_000],
        32,
        5,
    );
    let backup = make_subdevice(
        "m2",
        SubDeviceTransport::BuiltIn,
        ClockStabilityTier::HardwareCrystal,
        2,
        2,
        48_000,
        &[48_000],
        48,
        15,
    );
    let mut offline = make_subdevice(
        "m3",
        SubDeviceTransport::Usb,
        ClockStabilityTier::WordClockOrPtp,
        2,
        2,
        48_000,
        &[48_000],
        16,
        1,
    );
    offline.clock_state.is_online = false;

    let policy = AggregateDevicePolicy {
        master_clock_policy: MasterClockPolicy::ExplicitUid("m1".to_string()),
        ..AggregateDevicePolicy::default()
    };
    let result = match failover_master_clock(&[master, backup, offline], &policy, "m1") {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "主时钟切换应成功: {err}");
            return;
        }
    };

    assert_eq!(result.previous_master_uid, "m1");
    assert_eq!(result.new_master_uid, "m2");
    assert_eq!(result.updated_plan.master_clock_uid, "m2");
    assert!(result.reason_zh.contains("m2"));
}

#[test]
fn topology_fingerprint_is_order_independent() {
    let dev_a = make_subdevice(
        "alpha",
        SubDeviceTransport::Usb,
        ClockStabilityTier::HardwareCrystal,
        2,
        0,
        48_000,
        &[48_000],
        64,
        20,
    );
    let dev_b = make_subdevice(
        "beta",
        SubDeviceTransport::BuiltIn,
        ClockStabilityTier::HardwareCrystal,
        0,
        2,
        48_000,
        &[48_000],
        32,
        10,
    );
    let policy = AggregateDevicePolicy::default();

    let plan1 = plan_aggregate_topology(&[dev_a.clone(), dev_b.clone()], &policy);
    let plan2 = plan_aggregate_topology(&[dev_b, dev_a], &policy);
    assert!(plan1.is_ok() && plan2.is_ok());
    if let (Ok(p1), Ok(p2)) = (plan1, plan2) {
        assert_eq!(p1.fingerprint_hex, p2.fingerprint_hex);
        assert_eq!(p1.master_clock_uid, p2.master_clock_uid);
    }
}

#[test]
fn error_messages_are_simplified_chinese() {
    let samples = [
        AggregateDeviceError::EmptyAggregateIdentity,
        AggregateDeviceError::EmptySubDeviceList,
        AggregateDeviceError::NoCommonSampleRate,
        AggregateDeviceError::InvalidDriftQualityRaw(99),
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
