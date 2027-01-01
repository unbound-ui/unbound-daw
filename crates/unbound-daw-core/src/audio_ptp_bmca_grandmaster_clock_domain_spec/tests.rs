use super::*;
use std::cmp::Ordering;

fn make_identity(tail: u8) -> ClockIdentity {
    match ClockIdentity::new([0x00, 0x1D, 0xC1, 0xFF, 0xFE, 0x10, 0x20, tail]) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "构造合法时钟标识失败：{}", err);
            loop {}
        }
    }
}

fn make_dataset(
    node_id: &str,
    domain_number: u8,
    priority1: u8,
    clock_class: u8,
    clock_accuracy: u8,
    variance: u16,
    priority2: u8,
    tail: u8,
) -> PtpClockDataset {
    PtpClockDataset {
        node_id: node_id.to_string(),
        domain_number,
        priority1,
        clock_quality: ClockQuality {
            clock_class,
            clock_accuracy,
            offset_scaled_log_variance: variance,
        },
        priority2,
        clock_identity: make_identity(tail),
        steps_removed: 0,
        announce_interval_ms: 250,
        announce_receipt_timeout: 3,
        nominal_sample_rate_hz: 48_000,
        slave_only: clock_class == 255,
        port_count: 1,
    }
}

fn build_coordinator(
    domain: u8,
    hysteresis: BmcaHysteresisPolicy,
    drift: DriftThresholdConfig,
) -> PtpClockDomainCoordinator {
    match PtpClockDomainCoordinator::new(domain, hysteresis, drift) {
        Ok(coord) => coord,
        Err(err) => {
            assert!(false, "创建时钟域协调器失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn validates_domain_range_and_dataset_fields() {
    let invalid_domain = PtpClockDomainCoordinator::new(
        128,
        BmcaHysteresisPolicy::default(),
        DriftThresholdConfig::default(),
    );
    assert!(matches!(
        invalid_domain,
        Err(PtpDomainError::InvalidDomainNumber { domain: 128 })
    ));
    if let Err(err) = invalid_domain {
        assert!(err.to_string().contains("0..=127"));
    }

    assert!(matches!(
        ClockIdentity::new([0u8; 8]),
        Err(PtpDomainError::ReservedClockIdentity { .. })
    ));
    assert!(matches!(
        ClockIdentity::new([0xFFu8; 8]),
        Err(PtpDomainError::ReservedClockIdentity { .. })
    ));

    let mut bad_ds = make_dataset("node-a", 0, 128, 6, 0x21, 0x4E5D, 128, 1);
    bad_ds.clock_quality.clock_accuracy = 0xFF;
    assert!(matches!(
        bad_ds.validate(),
        Err(PtpDomainError::InvalidClockAccuracy { accuracy: 0xFF })
    ));

    let mut bad_slave = make_dataset("node-s", 0, 128, 248, 0x21, 0x4E5D, 128, 2);
    bad_slave.slave_only = true;
    assert!(matches!(
        bad_slave.validate(),
        Err(PtpDomainError::InvalidSlaveOnlyClockClass { clock_class: 248 })
    ));

    let mut bad_interval = make_dataset("node-i", 0, 128, 248, 0x21, 0x4E5D, 128, 3);
    bad_interval.announce_interval_ms = 10;
    assert!(matches!(
        bad_interval.validate(),
        Err(PtpDomainError::InvalidAnnounceInterval { interval_ms: 10 })
    ));

    let mut bad_timeout = make_dataset("node-t", 0, 128, 248, 0x21, 0x4E5D, 128, 4);
    bad_timeout.announce_receipt_timeout = 1;
    assert!(matches!(
        bad_timeout.validate(),
        Err(PtpDomainError::InvalidAnnounceReceiptTimeout { timeout: 1 })
    ));

    let mut bad_rate = make_dataset("node-r", 0, 128, 248, 0x21, 0x4E5D, 128, 5);
    bad_rate.nominal_sample_rate_hz = 32_000;
    assert!(matches!(
        bad_rate.validate(),
        Err(PtpDomainError::UnsupportedSampleRate {
            sample_rate_hz: 32_000
        })
    ));

    let mut bad_ports = make_dataset("node-p", 0, 128, 248, 0x21, 0x4E5D, 128, 6);
    bad_ports.port_count = 0;
    assert!(matches!(
        bad_ports.validate(),
        Err(PtpDomainError::ZeroPortCount { .. })
    ));

    let mut empty_id = make_dataset("   ", 0, 128, 248, 0x21, 0x4E5D, 128, 7);
    assert!(matches!(
        empty_id.validate(),
        Err(PtpDomainError::EmptyNodeId)
    ));
    empty_id.node_id = "valid".to_string();
    empty_id.domain_number = 200;
    assert!(matches!(
        empty_id.validate(),
        Err(PtpDomainError::InvalidDomainNumber { domain: 200 })
    ));
}

#[test]
fn rejects_duplicate_registration_and_domain_mismatch() {
    let mut coord = build_coordinator(
        127,
        BmcaHysteresisPolicy::default(),
        DriftThresholdConfig::default(),
    );
    assert_eq!(coord.domain_number(), 127);

    let ds_a = make_dataset("gm-a", 127, 100, 6, 0x20, 0x4000, 128, 1);
    assert!(coord.register_node(ds_a.clone(), 100).is_ok());

    let dup_id = coord.register_node(ds_a, 100);
    assert!(matches!(
        dup_id,
        Err(PtpDomainError::DuplicateNodeId { .. })
    ));

    let dup_clock = make_dataset("gm-b", 127, 100, 6, 0x20, 0x4000, 128, 1);
    assert!(matches!(
        coord.register_node(dup_clock, 100),
        Err(PtpDomainError::DuplicateClockIdentity { .. })
    ));

    let wrong_domain = make_dataset("gm-c", 0, 100, 6, 0x20, 0x4000, 128, 2);
    assert!(matches!(
        coord.register_node(wrong_domain, 100),
        Err(PtpDomainError::DomainMismatch {
            domain_target: 127,
            actual: 0,
            ..
        })
    ));

    let regressed = coord.record_announce("gm-a", 50);
    assert!(matches!(
        regressed,
        Err(PtpDomainError::TimestampRegression {
            previous_ms: 100,
            provided_ms: 50
        })
    ));
}

#[test]
fn bmca_comparator_follows_strict_lexicographical_total_order() {
    let base = make_dataset("base", 0, 128, 6, 0x21, 0x4E5D, 128, 10);

    let better_p1 = make_dataset("p1", 0, 64, 248, 0xFE, 0xFFFF, 255, 99);
    let d1 = compare_bmca_datasets(&better_p1, &base);
    assert_eq!(d1.ordering, Ordering::Less);
    assert_eq!(d1.deciding_field, BmcaComparisonField::Priority1);

    let better_class = make_dataset("cls", 0, 128, 5, 0xFE, 0xFFFF, 255, 99);
    let d2 = compare_bmca_datasets(&better_class, &base);
    assert_eq!(d2.ordering, Ordering::Less);
    assert_eq!(d2.deciding_field, BmcaComparisonField::ClockClass);

    let better_acc = make_dataset("acc", 0, 128, 6, 0x20, 0xFFFF, 255, 99);
    let d3 = compare_bmca_datasets(&better_acc, &base);
    assert_eq!(d3.ordering, Ordering::Less);
    assert_eq!(d3.deciding_field, BmcaComparisonField::ClockAccuracy);

    let better_var = make_dataset("var", 0, 128, 6, 0x21, 0x4000, 255, 99);
    let d4 = compare_bmca_datasets(&better_var, &base);
    assert_eq!(d4.ordering, Ordering::Less);
    assert_eq!(
        d4.deciding_field,
        BmcaComparisonField::OffsetScaledLogVariance
    );

    let better_p2 = make_dataset("p2", 0, 128, 6, 0x21, 0x4E5D, 64, 99);
    let d5 = compare_bmca_datasets(&better_p2, &base);
    assert_eq!(d5.ordering, Ordering::Less);
    assert_eq!(d5.deciding_field, BmcaComparisonField::Priority2);

    let better_id = make_dataset("id", 0, 128, 6, 0x21, 0x4E5D, 128, 5);
    let d6 = compare_bmca_datasets(&better_id, &base);
    assert_eq!(d6.ordering, Ordering::Less);
    assert_eq!(d6.deciding_field, BmcaComparisonField::ClockIdentity);

    let mut more_steps = base.clone();
    more_steps.steps_removed = 2;
    let d7 = compare_bmca_datasets(&base, &more_steps);
    assert_eq!(d7.ordering, Ordering::Less);
    assert_eq!(d7.deciding_field, BmcaComparisonField::StepsRemoved);

    let d8 = compare_bmca_datasets(&base, &base);
    assert_eq!(d8.ordering, Ordering::Equal);
    assert_eq!(d8.deciding_field, BmcaComparisonField::Equal);
}

#[test]
fn grandmaster_hysteresis_hold_timer_and_anti_flap_lock_work() {
    let policy = BmcaHysteresisPolicy {
        min_hold_duration_ms: 1_000,
        required_consecutive_wins: 2,
        flap_window_ms: 20_000,
        max_switches_in_window: 2,
        anti_flap_lock_duration_ms: 10_000,
        allow_fault_preemption_during_lock: true,
    };
    let mut coord = build_coordinator(0, policy, DriftThresholdConfig::default());

    let gm1 = make_dataset("gm-1", 0, 120, 6, 0x21, 0x4E5D, 128, 1);
    assert!(coord.register_node(gm1, 0).is_ok());

    let initial = coord.run_bmca(0);
    assert_eq!(
        initial,
        Ok(GrandmasterSwitchOutcome::InitialElection {
            grandmaster_id: "gm-1".to_string()
        })
    );
    assert_eq!(coord.current_grandmaster(), Some("gm-1"));
    assert_eq!(coord.port_state("gm-1"), Ok(PtpPortState::Master));

    let gm2 = make_dataset("gm-2", 0, 100, 6, 0x21, 0x4E5D, 128, 2);
    assert!(coord.register_node(gm2, 500).is_ok());

    let blocked_hold = coord.run_bmca(500);
    assert_eq!(
        blocked_hold,
        Ok(GrandmasterSwitchOutcome::BlockedByHoldTimer {
            current_grandmaster_id: "gm-1".to_string(),
            challenger_id: "gm-2".to_string(),
            remaining_hold_ms: 500,
        })
    );

    let pending = coord.run_bmca(1_200);
    assert_eq!(
        pending,
        Ok(GrandmasterSwitchOutcome::PendingHysteresis {
            current_grandmaster_id: "gm-1".to_string(),
            challenger_id: "gm-2".to_string(),
            consecutive_wins: 1,
            required_wins: 2,
        })
    );

    let switched = coord.run_bmca(1_400);
    assert_eq!(
        switched,
        Ok(GrandmasterSwitchOutcome::Switched {
            previous_grandmaster_id: "gm-1".to_string(),
            new_grandmaster_id: "gm-2".to_string(),
            deciding_field: BmcaComparisonField::Priority1,
            forced_by_failover: false,
        })
    );
    assert_eq!(coord.port_state("gm-2"), Ok(PtpPortState::Master));
    assert_eq!(coord.port_state("gm-1"), Ok(PtpPortState::Slave));

    let gm3 = make_dataset("gm-3", 0, 80, 6, 0x21, 0x4E5D, 128, 3);
    assert!(coord.register_node(gm3, 2_500).is_ok());
    let _ = coord.run_bmca(2_500);
    let switched2 = coord.run_bmca(2_600);
    assert!(matches!(
        switched2,
        Ok(GrandmasterSwitchOutcome::Switched {
            ref new_grandmaster_id,
            forced_by_failover: false,
            ..
        }) if new_grandmaster_id == "gm-3"
    ));

    let gm4 = make_dataset("gm-4", 0, 60, 6, 0x21, 0x4E5D, 128, 4);
    assert!(coord.register_node(gm4, 4_000).is_ok());
    let locked = coord.run_bmca(4_000);
    assert_eq!(
        locked,
        Ok(GrandmasterSwitchOutcome::BlockedByAntiFlapLock {
            current_grandmaster_id: "gm-3".to_string(),
            challenger_id: "gm-4".to_string(),
            lock_until_ms: 12_600,
        })
    );

    let fault_res = coord.apply_port_event(
        "gm-3",
        PtpPortEvent::FaultDetected {
            reason: "光口链路断开".to_string(),
        },
        4_500,
    );
    assert_eq!(fault_res, Ok(PtpPortState::Faulty));

    let failover = coord.run_bmca(4_500);
    assert_eq!(
        failover,
        Ok(GrandmasterSwitchOutcome::Switched {
            previous_grandmaster_id: "gm-3".to_string(),
            new_grandmaster_id: "gm-4".to_string(),
            deciding_field: BmcaComparisonField::Priority1,
            forced_by_failover: true,
        })
    );
}

#[test]
fn port_state_machine_and_announce_timeout_failover() {
    let mut coord = build_coordinator(
        0,
        BmcaHysteresisPolicy::default(),
        DriftThresholdConfig::default(),
    );

    let primary = make_dataset("primary", 0, 100, 6, 0x20, 0x4000, 128, 1);
    let mut backup = make_dataset("backup", 0, 110, 6, 0x21, 0x4500, 128, 2);
    backup.port_count = 2;
    let slave_only = make_dataset("console-slave", 0, 128, 255, 0xFE, 0xFFFF, 128, 3);

    assert!(coord.register_node(primary, 0).is_ok());
    assert!(coord.register_node(backup, 0).is_ok());
    assert!(coord.register_node(slave_only, 0).is_ok());
    assert!(coord.run_bmca(0).is_ok());

    assert_eq!(
        coord.apply_port_event("backup", PtpPortEvent::QualifiedAsPassive, 100),
        Ok(PtpPortState::Passive)
    );

    assert!(coord.record_announce("backup", 600).is_ok());
    assert!(coord.record_announce("console-slave", 600).is_ok());

    let failover_res = coord.evaluate_announce_timeouts(800);
    assert!(failover_res.is_ok());
    if let Ok((timed_out, outcome)) = failover_res {
        assert_eq!(timed_out, vec!["primary".to_string()]);
        assert_eq!(
            outcome,
            GrandmasterSwitchOutcome::Switched {
                previous_grandmaster_id: "primary".to_string(),
                new_grandmaster_id: "backup".to_string(),
                deciding_field: BmcaComparisonField::Priority1,
                forced_by_failover: true,
            }
        );
    }

    assert_eq!(coord.port_state("primary"), Ok(PtpPortState::Faulty));
    assert_eq!(coord.port_state("backup"), Ok(PtpPortState::Master));
    assert_eq!(coord.port_state("console-slave"), Ok(PtpPortState::Slave));

    let illegal_jump = coord.apply_port_event("primary", PtpPortEvent::QualifiedAsGrandmaster, 900);
    assert!(matches!(
        illegal_jump,
        Err(PtpDomainError::InvalidPortTransition {
            from: PtpPortState::Faulty,
            ..
        })
    ));

    let cleared = coord.apply_port_event("primary", PtpPortEvent::FaultCleared, 950);
    assert_eq!(cleared, Ok(PtpPortState::Listening));
    assert!(!coord.transition_log().is_empty());
}

#[test]
fn drift_ppm_monitoring_and_deterministic_topology_audit_report() {
    let drift_cfg = DriftThresholdConfig {
        warn_drift_ppm: 5.0,
        critical_drift_ppm: 20.0,
        max_phase_offset_ns: 1_000,
        lock_settle_samples: 2,
    };
    let mut coord = build_coordinator(0, BmcaHysteresisPolicy::default(), drift_cfg);

    let gm = make_dataset("gm-studio", 0, 100, 6, 0x20, 0x4000, 128, 1);
    let mut slave_a = make_dataset("daw-a", 0, 128, 248, 0x22, 0x4E5D, 128, 2);
    slave_a.nominal_sample_rate_hz = 48_000;
    let mut slave_b = make_dataset("daw-b", 0, 128, 255, 0xFE, 0xFFFF, 128, 3);
    slave_b.nominal_sample_rate_hz = 96_000;

    assert!(coord.register_node(gm, 0).is_ok());
    assert!(coord.register_node(slave_a, 0).is_ok());
    assert!(coord.register_node(slave_b, 0).is_ok());
    assert!(coord.run_bmca(0).is_ok());

    let obs1 = coord.record_drift_telemetry(DriftTelemetrySample {
        node_id: "daw-a".to_string(),
        timestamp_ms: 100,
        measured_sample_rate_hz: 48_000.096,
        phase_offset_ns: 120,
    });
    assert!(obs1.is_ok());
    if let Ok(rep) = obs1 {
        assert_eq!(rep.lock_state, SampleRateLockState::Acquiring);
        assert!((rep.drift_ppm - 2.0).abs() < 0.01);
    }

    let obs2 = coord.record_drift_telemetry(DriftTelemetrySample {
        node_id: "daw-a".to_string(),
        timestamp_ms: 200,
        measured_sample_rate_hz: 48_000.048,
        phase_offset_ns: -80,
    });
    assert!(obs2.is_ok());
    if let Ok(rep) = obs2 {
        assert_eq!(rep.lock_state, SampleRateLockState::Locked);
        assert_eq!(rep.consecutive_in_spec, 2);
    }

    let warn_obs = coord.record_drift_telemetry(DriftTelemetrySample {
        node_id: "gm-studio".to_string(),
        timestamp_ms: 300,
        measured_sample_rate_hz: 48_000.48,
        phase_offset_ns: 200,
    });
    assert!(warn_obs.is_ok());
    if let Ok(rep) = warn_obs {
        assert_eq!(rep.lock_state, SampleRateLockState::DriftWarning);
    }

    let exceeded_obs = coord.record_drift_telemetry(DriftTelemetrySample {
        node_id: "daw-b".to_string(),
        timestamp_ms: 400,
        measured_sample_rate_hz: 96_002.88,
        phase_offset_ns: 1_500,
    });
    assert!(exceeded_obs.is_ok());
    if let Ok(rep) = exceeded_obs {
        assert_eq!(rep.lock_state, SampleRateLockState::DriftExceeded);
    }

    let invalid_obs = coord.record_drift_telemetry(DriftTelemetrySample {
        node_id: "daw-a".to_string(),
        timestamp_ms: 450,
        measured_sample_rate_hz: -1.0,
        phase_offset_ns: 0,
    });
    assert!(matches!(
        invalid_obs,
        Err(PtpDomainError::InvalidTelemetry { .. })
    ));

    let report = coord.build_topology_audit_report(500);
    assert_eq!(report.domain_number, 0);
    assert_eq!(report.grandmaster_id.as_deref(), Some("gm-studio"));
    assert_eq!(report.total_nodes, 3);
    assert_eq!(report.locked_node_count, 1);
    assert_eq!(report.drift_warning_nodes, vec!["gm-studio".to_string()]);
    assert_eq!(report.drift_exceeded_nodes, vec!["daw-b".to_string()]);
    assert_eq!(
        report.bmca_ranking,
        vec!["gm-studio".to_string(), "daw-a".to_string()]
    );
    let ordered_ids: Vec<String> = report.nodes.iter().map(|n| n.node_id.clone()).collect();
    assert_eq!(
        ordered_ids,
        vec![
            "daw-a".to_string(),
            "daw-b".to_string(),
            "gm-studio".to_string()
        ]
    );
    assert!(!report.is_healthy);
    assert!(report.audit_findings.len() >= 3);
}

#[test]
fn handles_no_eligible_grandmaster_and_policy_validation_errors() {
    let mut bad_hyst = BmcaHysteresisPolicy::default();
    bad_hyst.required_consecutive_wins = 0;
    assert!(matches!(
        bad_hyst.validate(),
        Err(PtpDomainError::InvalidHysteresisPolicy { .. })
    ));

    let mut bad_drift = DriftThresholdConfig::default();
    bad_drift.critical_drift_ppm = bad_drift.warn_drift_ppm;
    assert!(matches!(
        bad_drift.validate(),
        Err(PtpDomainError::InvalidDriftConfig { .. })
    ));

    let mut coord = build_coordinator(
        1,
        BmcaHysteresisPolicy::default(),
        DriftThresholdConfig::default(),
    );
    let slave_only = make_dataset("only-slave", 1, 128, 255, 0xFE, 0xFFFF, 128, 9);
    assert!(coord.register_node(slave_only, 0).is_ok());
    assert_eq!(
        coord.run_bmca(10),
        Ok(GrandmasterSwitchOutcome::NoEligibleGrandmaster)
    );
    assert_eq!(coord.port_state("only-slave"), Ok(PtpPortState::Listening));
    let report = coord.build_topology_audit_report(20);
    assert!(!report.is_healthy);
    assert!(report.grandmaster_id.is_none());
}
