use super::*;

fn must_ok<T, E: fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "预期成功但返回错误：{err}");
            loop {}
        }
    }
}

fn make_node(
    node_id: &str,
    hex_id: &str,
    domain: u8,
    profile: AudioNetworkProfile,
    priority1: u8,
    quality: ClockQuality,
    priority2: u8,
    preferred_leader: bool,
    external_sync: bool,
    slave_only: bool,
) -> PtpClockNode {
    PtpClockNode {
        node_id: node_id.to_string(),
        clock_identity: must_ok(ClockIdentity::from_hex(hex_id)),
        domain_number: domain,
        profile,
        priority1,
        quality,
        priority2,
        steps_removed: 0,
        time_source: TimeSource::InternalOscillator,
        preferred_leader,
        external_word_clock_synced: external_sync,
        slave_only,
        online: true,
    }
}

#[test]
fn test_domain_profiles_and_interop_validation() {
    let aes67 = must_ok(PtpDomainConfig::aes67_default(48_000));
    let dante_v1 = must_ok(PtpDomainConfig::dante_native_default(48_000));
    let bridge = must_ok(PtpDomainConfig::dante_aes67_interop_default(48_000));
    let smpte = must_ok(PtpDomainConfig::smpte_2059_default(96_000));

    assert_eq!(aes67.domain_number, 0);
    assert!((aes67.sync_interval_ms() - 125.0).abs() < 1e-6);
    assert!((aes67.announce_timeout_ms() - 6_000.0).abs() < 1e-6);
    assert_eq!(smpte.domain_number, 127);

    let err_v1 = aes67.check_interop_with(&dante_v1);
    assert!(matches!(
        err_v1,
        Err(PtpDomainClockError::ProfileInteropConflict { .. })
    ));

    let advisories = must_ok(aes67.check_interop_with(&bridge));
    assert!(!advisories.is_empty());

    let bad_sr = PtpDomainConfig::aes67_default(22_050);
    assert!(matches!(
        bad_sr,
        Err(PtpDomainClockError::InvalidSampleRate(22_050))
    ));

    let bad_id = ClockIdentity::from_hex("00:00:00:00:00:00:00:00");
    assert!(matches!(
        bad_id,
        Err(PtpDomainClockError::InvalidClockIdentity(_))
    ));
}

#[test]
fn test_bmca_aes67_and_dante_leader_election() {
    let aes67 = must_ok(PtpDomainConfig::aes67_default(48_000));
    let mut nodes = BTreeMap::new();
    let gps_gm = make_node(
        "gm-gps",
        "00:1d:c1:ff:fe:00:00:01",
        0,
        AudioNetworkProfile::Aes67Media,
        128,
        ClockQuality::gps_locked(),
        128,
        false,
        false,
        false,
    );
    let backup = make_node(
        "backup-ocxo",
        "00:1d:c1:ff:fe:00:00:02",
        0,
        AudioNetworkProfile::Aes67Media,
        128,
        ClockQuality::holdover_in_spec(),
        128,
        false,
        false,
        false,
    );
    let slave = make_node(
        "stagebox-slave",
        "00:1d:c1:ff:fe:00:00:03",
        0,
        AudioNetworkProfile::Aes67Media,
        64,
        ClockQuality::slave_only(),
        64,
        false,
        false,
        true,
    );
    nodes.insert(gps_gm.node_id.clone(), gps_gm);
    nodes.insert(backup.node_id.clone(), backup);
    nodes.insert(slave.node_id.clone(), slave);

    let res = must_ok(elect_domain_grandmaster(&aes67, &nodes));
    assert_eq!(res.grandmaster_id, "gm-gps");
    assert_eq!(res.deciding_factor, BmcaComparisonReason::ClockClass);
    assert_eq!(
        res.port_roles.get("gm-gps"),
        Some(&PtpPortRole::Grandmaster)
    );
    assert_eq!(
        res.port_roles.get("backup-ocxo"),
        Some(&PtpPortRole::Passive)
    );
    assert_eq!(
        res.port_roles.get("stagebox-slave"),
        Some(&PtpPortRole::Slave)
    );

    let dante_cfg = must_ok(PtpDomainConfig::dante_native_default(48_000));
    let mut dante_nodes = BTreeMap::new();
    let n1 = make_node(
        "console-a",
        "00:1d:c1:ff:fe:10:00:05",
        0,
        AudioNetworkProfile::DanteNativeV1,
        128,
        ClockQuality::default_ordinary(),
        128,
        true,
        false,
        false,
    );
    let n2 = make_node(
        "io-rack-b",
        "00:1d:c1:ff:fe:10:00:01",
        0,
        AudioNetworkProfile::DanteNativeV1,
        100,
        ClockQuality::gps_locked(),
        100,
        false,
        true,
        false,
    );
    dante_nodes.insert(n1.node_id.clone(), n1);
    dante_nodes.insert(n2.node_id.clone(), n2);
    let dante_res = must_ok(elect_domain_grandmaster(&dante_cfg, &dante_nodes));
    assert_eq!(dante_res.grandmaster_id, "console-a");
    assert_eq!(
        dante_res.deciding_factor,
        BmcaComparisonReason::DantePreferredLeader
    );
}

#[test]
fn test_delay_measurement_asymmetry_and_outlier_rejection() {
    let mut est = must_ok(PtpOffsetEstimator::new(16, 0.25, 50_000));
    for i in 0..6u32 {
        let base = 1_000_000_000u64 + u64::from(i) * 125_000_000;
        let sample = PtpDelaySample {
            seq_id: i,
            t1_master_tx_ns: base,
            t2_slave_rx_ns: base + 12_500,
            t3_slave_tx_ns: base + 20_000,
            t4_master_rx_ns: base + 31_500,
            correction_sync_ns: 0,
            correction_delay_resp_ns: 0,
            asymmetry_compensation_ns: 500,
        };
        let (meas, rejected) = must_ok(est.push_sample(&sample));
        assert!(!rejected);
        assert_eq!(meas.mean_path_delay_ns, 12_000);
        assert_eq!(meas.offset_from_master_ns, 0);
    }

    let spike = PtpDelaySample {
        seq_id: 99,
        t1_master_tx_ns: 2_000_000_000,
        t2_slave_rx_ns: 2_000_500_000,
        t3_slave_tx_ns: 2_000_510_000,
        t4_master_rx_ns: 2_001_010_000,
        correction_sync_ns: 0,
        correction_delay_resp_ns: 0,
        asymmetry_compensation_ns: 0,
    };
    let (_, rejected) = must_ok(est.push_sample(&spike));
    assert!(rejected);

    let stats = must_ok(est.stats());
    assert_eq!(stats.sample_count, 6);
    assert_eq!(stats.rejected_outliers, 1);
    assert_eq!(stats.min_path_delay_ns, 12_000);
    assert!(stats.pdv_ns < 1.0);
}

#[test]
fn test_servo_lock_hysteresis_phase_step_and_holdover_fault() {
    let cfg = ClockServoConfig::aes67_strict();
    let mut servo = must_ok(PtpClockServo::new(cfg));
    assert_eq!(servo.state(), ClockLockState::Unlocked);

    let step_out = must_ok(servo.update(1_000_000_000, 500_000, 10_000, 100.0));
    assert_eq!(step_out.phase_step_applied_ns, -500_000);
    assert_eq!(servo.state(), ClockLockState::PhaseConverging);
    assert_eq!(servo.phase_steps_count(), 1);

    let mut ts = 1_125_000_000u64;
    for _ in 0..8 {
        let out = must_ok(servo.update(ts, 200, 10_000, 120.0));
        assert!(out.freq_adjust_ppm.is_finite());
        ts += 125_000_000;
    }
    assert_eq!(servo.state(), ClockLockState::Locked);

    let still_locked = must_ok(servo.update(ts, 2_500, 10_000, 120.0));
    assert_eq!(still_locked.state, ClockLockState::Locked);
    ts += 125_000_000;

    let unlocked = must_ok(servo.update(ts, 8_000, 10_000, 120.0));
    assert_eq!(unlocked.state, ClockLockState::PhaseConverging);
    ts += 125_000_000;

    let hold = must_ok(servo.advance_holdover(10_000, ts));
    assert_eq!(hold, ClockLockState::Holdover);
    assert!(servo.holdover_projected_phase_error_ns() > 0.0);

    ts += 25_000_000_000;
    let fault = servo.advance_holdover(25_000, ts);
    assert!(matches!(
        fault,
        Err(PtpDomainClockError::HoldoverBudgetExceeded { .. })
    ));
    assert_eq!(servo.state(), ClockLockState::Faulted);
}

#[test]
fn test_rtp_timestamp_mapping_and_drift_compensation_plan() {
    let rtp0 = must_ok(ptp_ns_to_rtp_timestamp(0, 48_000, 100));
    assert_eq!(rtp0, 100);
    let rtp1s = must_ok(ptp_ns_to_rtp_timestamp(1_000_000_000, 48_000, 100));
    assert_eq!(rtp1s, 48_100);

    let stream = Aes67StreamSpec {
        stream_id: "aes67-main-bus".to_string(),
        sample_rate_hz: 48_000,
        channels: 8,
        packet_time_us: 1_000,
        link_offset_us: 2_000,
        rtp_timestamp_offset: 0,
        sync_mode: MediaClockSyncMode::HardwarePllLocked,
    };
    assert_eq!(stream.samples_per_packet(), 48);

    let plan_locked = must_ok(compute_drift_compensation_plan(
        &stream,
        12.5,
        25_000.0,
        ClockLockState::Locked,
    ));
    assert!(!plan_locked.requires_asrc);
    assert!((plan_locked.resample_ratio - 1.0).abs() < 1e-12);
    assert!(!plan_locked.link_margin_sufficient);
    assert!(plan_locked.projected_uncompensated_slip_sec.is_some());

    let plan_holdover = must_ok(compute_drift_compensation_plan(
        &stream,
        12.5,
        25_000.0,
        ClockLockState::Holdover,
    ));
    assert!(plan_holdover.requires_asrc);
    assert!((plan_holdover.resample_ratio - 1.000_012_5).abs() < 1e-12);
}

#[test]
fn test_coordinator_end_to_end_audit_and_deterministic_fingerprint() {
    let cfg = must_ok(PtpDomainConfig::dante_aes67_interop_default(48_000));
    let mut coord = must_ok(PtpDomainClockCoordinator::new(
        cfg,
        ClockServoConfig::aes67_strict(),
    ));

    must_ok(coord.register_node(make_node(
        "bridge-gm",
        "00:1d:c1:ff:fe:20:00:01",
        0,
        AudioNetworkProfile::DanteAes67Bridge,
        128,
        ClockQuality::gps_locked(),
        128,
        true,
        true,
        false,
    )));
    must_ok(coord.register_node(make_node(
        "daw-client",
        "00:1d:c1:ff:fe:20:00:02",
        0,
        AudioNetworkProfile::Aes67Media,
        200,
        ClockQuality::slave_only(),
        200,
        false,
        false,
        true,
    )));
    must_ok(coord.register_stream(Aes67StreamSpec {
        stream_id: "daw-monitor-lr".to_string(),
        sample_rate_hz: 48_000,
        channels: 2,
        packet_time_us: 1_000,
        link_offset_us: 4_000,
        rtp_timestamp_offset: 0,
        sync_mode: MediaClockSyncMode::HardwarePllLocked,
    }));

    let election = must_ok(coord.elect_grandmaster());
    assert_eq!(election.grandmaster_id, "bridge-gm");

    let mut ts = 10_000_000_000u64;
    for seq in 0..10u32 {
        let sample = PtpDelaySample {
            seq_id: seq,
            t1_master_tx_ns: ts,
            t2_slave_rx_ns: ts + 15_200,
            t3_slave_tx_ns: ts + 25_000,
            t4_master_rx_ns: ts + 39_800,
            correction_sync_ns: 0,
            correction_delay_resp_ns: 0,
            asymmetry_compensation_ns: 0,
        };
        let (_, rejected) = must_ok(coord.ingest_delay_sample(&sample, ts + 40_000));
        assert!(!rejected);
        ts += 125_000_000;
    }

    assert_eq!(coord.servo().state(), ClockLockState::Locked);
    let report = must_ok(coord.audit_domain());
    assert!(report.passed);
    assert_eq!(report.compliance_score_bps, 10_000);
    assert_eq!(report.grandmaster_id.as_deref(), Some("bridge-gm"));
    assert_eq!(report.fingerprint_fnv1a64, coord.state_fingerprint());
    assert!(report.summary_zh.contains("通过"));

    must_ok(coord.set_node_online("bridge-gm", false));
    let failed_election = coord.elect_grandmaster();
    assert!(matches!(
        failed_election,
        Err(PtpDomainClockError::NoActiveGrandmaster)
    ));
}

#[test]
fn test_chinese_error_messages_and_duplicate_identity_invariant() {
    let err = PtpDomainClockError::NoActiveGrandmaster;
    assert!(err.to_string().contains("主时钟"));

    let cfg = must_ok(PtpDomainConfig::aes67_default(48_000));
    let mut coord = must_ok(PtpDomainClockCoordinator::new(
        cfg,
        ClockServoConfig::aes67_strict(),
    ));
    must_ok(coord.register_node(make_node(
        "node-a",
        "00:1d:c1:ff:fe:99:00:01",
        0,
        AudioNetworkProfile::Aes67Media,
        128,
        ClockQuality::default_ordinary(),
        128,
        false,
        false,
        false,
    )));
    must_ok(coord.register_node(make_node(
        "node-b",
        "00:1d:c1:ff:fe:99:00:01",
        0,
        AudioNetworkProfile::Aes67Media,
        128,
        ClockQuality::default_ordinary(),
        128,
        false,
        false,
        false,
    )));
    let audit = coord.audit_domain();
    assert!(matches!(
        audit,
        Err(PtpDomainClockError::InvariantViolation(_))
    ));
}
