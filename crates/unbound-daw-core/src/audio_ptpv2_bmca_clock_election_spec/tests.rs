use super::*;

fn make_id(last: u8) -> ClockIdentity {
    match ClockIdentity::new([0x00, 0x1B, 0x21, 0xFF, 0xFE, 0x10, 0x00, last]) {
        Ok(id) => id,
        Err(err) => unreachable_test_err(err),
    }
}

fn unreachable_test_err(err: PtpError) -> ClockIdentity {
    assert!(err.message.is_empty(), "测试构造时钟标识失败: {}", err);
    ClockIdentity([0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01])
}

fn make_port(last: u8, port_num: u16) -> PortIdentity {
    match PortIdentity::new(make_id(last), port_num) {
        Ok(port) => port,
        Err(err) => {
            assert!(err.message.is_empty(), "测试构造端口身份失败: {}", err);
            PortIdentity {
                clock_identity: make_id(1),
                port_number: 1,
            }
        }
    }
}

fn make_quality(class: u8, accuracy: u8, variance: u16) -> ClockQuality {
    match ClockQuality::new(class, accuracy, variance) {
        Ok(q) => q,
        Err(err) => {
            assert!(err.message.is_empty(), "测试构造时钟质量失败: {}", err);
            ClockQuality {
                clock_class: 248,
                clock_accuracy: 0xFE,
                offset_scaled_log_variance: 0xFFFF,
            }
        }
    }
}

fn make_dataset(
    gm_last: u8,
    priority1: u8,
    class: u8,
    accuracy: u8,
    variance: u16,
    priority2: u8,
    steps: u16,
    sender: (u8, u16),
    receiver: (u8, u16),
    local_last: u8,
) -> AnnounceDataset {
    AnnounceDataset {
        domain_number: 0,
        grandmaster_priority1: priority1,
        grandmaster_clock_quality: make_quality(class, accuracy, variance),
        grandmaster_priority2: priority2,
        grandmaster_identity: make_id(gm_last),
        steps_removed: steps,
        sender_port_identity: make_port(sender.0, sender.1),
        receiver_port_identity: make_port(receiver.0, receiver.1),
        local_clock_identity: make_id(local_last),
        log_announce_interval: 1,
        announce_receipt_timeout: 3,
    }
}

#[test]
fn test_clock_identity_and_eui48_derivation() {
    assert!(ClockIdentity::new([0u8; 8]).is_err());
    assert!(ClockIdentity::new([0xFFu8; 8]).is_err());
    assert!(ClockIdentity::from_eui48([0u8; 6]).is_err());
    assert!(ClockIdentity::from_eui48([0xFFu8; 6]).is_err());

    let id = ClockIdentity::from_eui48([0xAA, 0xBB, 0xCC, 0x11, 0x22, 0x33]);
    assert!(id.is_ok());
    if let Ok(cid) = id {
        assert_eq!(
            cid.as_bytes(),
            [0xAA, 0xBB, 0xCC, 0xFF, 0xFE, 0x11, 0x22, 0x33]
        );
        assert!(cid.is_valid());
    }
}

#[test]
fn test_port_identity_and_quality_validation() {
    let cid = make_id(1);
    assert!(PortIdentity::new(cid, 0).is_err());
    assert!(PortIdentity::new(cid, 0xFFFF).is_err());
    assert!(PortIdentity::new(cid, 1).is_ok());
    assert!(PortIdentity::new(cid, 0xFFFE).is_ok());

    assert!(ClockQuality::new(0, 0x20, 100).is_err());
    assert!(ClockQuality::new(6, 0x10, 100).is_err());
    assert!(ClockQuality::new(6, 0x40, 100).is_err());
    assert!(ClockQuality::new(6, 0x20, 0x4E5D).is_ok());
    assert!(make_quality(255, 0xFE, 0xFFFF).is_slave_only());
    assert!(make_quality(6, 0x20, 0x4E5D).is_primary_reference());
}

#[test]
fn test_bmca_part1_priority_order() {
    let base = make_dataset(1, 128, 6, 0x20, 1000, 128, 0, (1, 1), (9, 1), 9);

    let better_p1 = make_dataset(2, 127, 248, 0xFE, 9999, 255, 0, (2, 1), (9, 2), 9);
    let r1 = compare_datasets(&base, &better_p1);
    assert_eq!(
        r1.ok(),
        Some(BmcaComparisonResult {
            decision: ComparisonDecision::BBetterThanA,
            reason: BmcaReason::Priority1,
        })
    );

    let worse_class = make_dataset(2, 128, 7, 0x20, 1000, 128, 0, (2, 1), (9, 2), 9);
    assert_eq!(
        compare_datasets(&base, &worse_class).ok(),
        Some(BmcaComparisonResult {
            decision: ComparisonDecision::ABetterThanB,
            reason: BmcaReason::ClockClass,
        })
    );

    let worse_acc = make_dataset(2, 128, 6, 0x21, 1000, 128, 0, (2, 1), (9, 2), 9);
    assert_eq!(
        compare_datasets(&base, &worse_acc).ok(),
        Some(BmcaComparisonResult {
            decision: ComparisonDecision::ABetterThanB,
            reason: BmcaReason::ClockAccuracy,
        })
    );

    let worse_var = make_dataset(2, 128, 6, 0x20, 2000, 128, 0, (2, 1), (9, 2), 9);
    assert_eq!(
        compare_datasets(&base, &worse_var).ok(),
        Some(BmcaComparisonResult {
            decision: ComparisonDecision::ABetterThanB,
            reason: BmcaReason::OffsetScaledLogVariance,
        })
    );

    let worse_p2 = make_dataset(2, 128, 6, 0x20, 1000, 129, 0, (2, 1), (9, 2), 9);
    assert_eq!(
        compare_datasets(&base, &worse_p2).ok(),
        Some(BmcaComparisonResult {
            decision: ComparisonDecision::ABetterThanB,
            reason: BmcaReason::Priority2,
        })
    );

    let worse_id = make_dataset(2, 128, 6, 0x20, 1000, 128, 0, (2, 1), (9, 2), 9);
    assert_eq!(
        compare_datasets(&base, &worse_id).ok(),
        Some(BmcaComparisonResult {
            decision: ComparisonDecision::ABetterThanB,
            reason: BmcaReason::GrandmasterIdentity,
        })
    );
}

#[test]
fn test_bmca_part2_topology_and_loop_errors() {
    let a_far_shorter = make_dataset(1, 128, 6, 0x20, 1000, 128, 1, (2, 1), (9, 1), 9);
    let b_far_longer = make_dataset(1, 128, 6, 0x20, 1000, 128, 3, (3, 1), (9, 2), 9);
    assert_eq!(
        compare_datasets(&a_far_shorter, &b_far_longer).ok(),
        Some(BmcaComparisonResult {
            decision: ComparisonDecision::ABetterByTopology,
            reason: BmcaReason::StepsRemoved,
        })
    );

    let a_one_step = make_dataset(1, 128, 6, 0x20, 1000, 128, 1, (5, 1), (4, 1), 9);
    let b_one_step = make_dataset(1, 128, 6, 0x20, 1000, 128, 2, (3, 1), (9, 2), 9);
    assert_eq!(
        compare_datasets(&a_one_step, &b_one_step).ok(),
        Some(BmcaComparisonResult {
            decision: ComparisonDecision::ABetterByTopology,
            reason: BmcaReason::ReceiverPortIdentity,
        })
    );

    let a_err1 = make_dataset(1, 128, 6, 0x20, 1000, 128, 1, (2, 1), (8, 1), 9);
    let b_err1 = make_dataset(1, 128, 6, 0x20, 1000, 128, 2, (3, 1), (9, 2), 9);
    assert_eq!(
        compare_datasets(&a_err1, &b_err1).ok(),
        Some(BmcaComparisonResult {
            decision: ComparisonDecision::Error1,
            reason: BmcaReason::TopologyError1,
        })
    );

    let a_same_steps = make_dataset(1, 128, 6, 0x20, 1000, 128, 2, (2, 1), (9, 1), 9);
    let b_same_steps = make_dataset(1, 128, 6, 0x20, 1000, 128, 2, (2, 2), (9, 2), 9);
    assert_eq!(
        compare_datasets(&a_same_steps, &b_same_steps).ok(),
        Some(BmcaComparisonResult {
            decision: ComparisonDecision::ABetterByTopology,
            reason: BmcaReason::SenderPortIdentity,
        })
    );

    let dup_a = make_dataset(1, 128, 6, 0x20, 1000, 128, 2, (2, 1), (9, 1), 9);
    let dup_b = make_dataset(1, 128, 6, 0x20, 1000, 128, 2, (2, 1), (9, 1), 9);
    assert_eq!(
        compare_datasets(&dup_a, &dup_b).ok(),
        Some(BmcaComparisonResult {
            decision: ComparisonDecision::Error2,
            reason: BmcaReason::TopologyError2,
        })
    );
}

#[test]
fn test_select_best_dataset_excludes_loops_and_over_steps() {
    let looped = make_dataset(9, 1, 6, 0x20, 100, 1, 2, (5, 1), (9, 1), 9);
    let over_hops = make_dataset(2, 10, 6, 0x20, 100, 1, 255, (2, 1), (9, 2), 9);
    let valid_good = make_dataset(3, 128, 6, 0x20, 500, 128, 1, (3, 1), (9, 3), 9);
    let valid_backup = make_dataset(4, 128, 248, 0xFE, 9000, 128, 1, (4, 1), (9, 4), 9);

    let trace = select_best_dataset(&[looped, over_hops, valid_good, valid_backup], 255);
    assert!(trace.is_ok());
    if let Ok(t) = trace {
        assert_eq!(t.winner_index, Some(2));
        assert_eq!(t.winner_port, Some(make_port(9, 3)));
        assert_eq!(t.excluded_ports.len(), 2);
    }
}

#[test]
fn test_port_state_machine_and_timeouts() {
    let s1 = transition_port_state(PortState::Initializing, PortEvent::InitializeComplete);
    assert_eq!(s1.ok(), Some(PortState::Listening));
    let s2 = transition_port_state(PortState::Listening, PortEvent::Decision(StateDecision::S1));
    assert_eq!(s2.ok(), Some(PortState::Uncalibrated));
    let s3 = transition_port_state(PortState::Uncalibrated, PortEvent::MasterClockSelected);
    assert_eq!(s3.ok(), Some(PortState::Slave));
    let s4 = transition_port_state(PortState::Slave, PortEvent::AnnounceReceiptTimeout);
    assert_eq!(s4.ok(), Some(PortState::Master));
    let s5 = transition_port_state(PortState::Master, PortEvent::FaultDetected);
    assert_eq!(s5.ok(), Some(PortState::Faulty));
    let s6 = transition_port_state(PortState::Faulty, PortEvent::Disable);
    assert_eq!(s6.ok(), Some(PortState::Disabled));
    let s7 = transition_port_state(PortState::Disabled, PortEvent::Enable);
    assert_eq!(s7.ok(), Some(PortState::Initializing));

    let pre = transition_port_state(PortState::Listening, PortEvent::Decision(StateDecision::M1));
    assert_eq!(pre.ok(), Some(PortState::PreMaster));
    let master = transition_port_state(PortState::PreMaster, PortEvent::QualificationTimeout);
    assert_eq!(master.ok(), Some(PortState::Master));

    assert!(transition_port_state(PortState::Slave, PortEvent::Powerup).is_err());

    let aes = profile_spec(MediaPtpProfile::Aes67);
    assert_eq!(
        compute_announce_interval_ns(aes.log_announce_interval).ok(),
        Some(2_000_000_000)
    );
    assert_eq!(
        compute_announce_receipt_timeout_ns(
            aes.log_announce_interval,
            aes.announce_receipt_timeout
        )
        .ok(),
        Some(6_000_000_000)
    );
    assert_eq!(
        compute_qualification_timeout_ns(aes.log_announce_interval, 2).ok(),
        Some(6_000_000_000)
    );

    let dante = profile_spec(MediaPtpProfile::Dante);
    assert_eq!(
        compute_announce_receipt_timeout_ns(
            dante.log_announce_interval,
            dante.announce_receipt_timeout
        )
        .ok(),
        Some(3_000_000_000)
    );
    assert_eq!(compute_announce_interval_ns(-3).ok(), Some(125_000_000));
}

#[test]
fn test_announce_watchdog_eviction() {
    let wd = AnnounceWatchdog::new(3_000_000_000);
    assert!(wd.is_ok());
    if let Ok(mut watchdog) = wd {
        let p1 = make_port(1, 1);
        let p2 = make_port(2, 1);
        watchdog.record_announce(p1, 1_000_000_000);
        watchdog.record_announce(p2, 2_500_000_000);
        assert_eq!(watchdog.tracked_count(), 2);

        let expired = watchdog.evict_expired(4_200_000_000);
        assert!(expired.contains(&p1));
        assert!(!expired.contains(&p2));
        assert_eq!(watchdog.tracked_count(), 1);
    }
}

#[test]
fn test_four_timestamp_delay_offset_and_spike_filter() {
    let sample = FourTimestampSample {
        sequence_id: 1,
        t1: PtpTimestamp {
            seconds: 100,
            nanoseconds: 1_000,
        },
        t2: PtpTimestamp {
            seconds: 100,
            nanoseconds: 1_700,
        },
        t3: PtpTimestamp {
            seconds: 100,
            nanoseconds: 2_000,
        },
        t4: PtpTimestamp {
            seconds: 100,
            nanoseconds: 2_300,
        },
        correction_sync_ns: 0,
        correction_delay_ns: 0,
    };
    let est = estimate_delay_and_offset(&sample);
    assert_eq!(
        est.ok(),
        Some(DelayOffsetEstimate {
            sequence_id: 1,
            mean_path_delay_ns: 500,
            offset_from_master_ns: 200,
        })
    );

    let cfg = SpikeFilterConfig {
        max_abs_offset_ns: 50_000,
        max_delay_ns: 100_000,
        mad_multiplier: 5.0,
        min_samples_for_mad: 3,
    };
    let samples = vec![
        FourTimestampSample {
            sequence_id: 10,
            t1: PtpTimestamp {
                seconds: 10,
                nanoseconds: 1_000,
            },
            t2: PtpTimestamp {
                seconds: 10,
                nanoseconds: 1_510,
            },
            t3: PtpTimestamp {
                seconds: 10,
                nanoseconds: 2_000,
            },
            t4: PtpTimestamp {
                seconds: 10,
                nanoseconds: 2_490,
            },
            correction_sync_ns: 0,
            correction_delay_ns: 0,
        },
        FourTimestampSample {
            sequence_id: 11,
            t1: PtpTimestamp {
                seconds: 11,
                nanoseconds: 1_000,
            },
            t2: PtpTimestamp {
                seconds: 11,
                nanoseconds: 1_512,
            },
            t3: PtpTimestamp {
                seconds: 11,
                nanoseconds: 2_000,
            },
            t4: PtpTimestamp {
                seconds: 11,
                nanoseconds: 2_488,
            },
            correction_sync_ns: 0,
            correction_delay_ns: 0,
        },
        FourTimestampSample {
            sequence_id: 12,
            t1: PtpTimestamp {
                seconds: 12,
                nanoseconds: 1_000,
            },
            t2: PtpTimestamp {
                seconds: 12,
                nanoseconds: 1_508,
            },
            t3: PtpTimestamp {
                seconds: 12,
                nanoseconds: 2_000,
            },
            t4: PtpTimestamp {
                seconds: 12,
                nanoseconds: 2_492,
            },
            correction_sync_ns: 0,
            correction_delay_ns: 0,
        },
        FourTimestampSample {
            sequence_id: 13,
            t1: PtpTimestamp {
                seconds: 13,
                nanoseconds: 1_000,
            },
            t2: PtpTimestamp {
                seconds: 13,
                nanoseconds: 21_500,
            },
            t3: PtpTimestamp {
                seconds: 13,
                nanoseconds: 2_000,
            },
            t4: PtpTimestamp {
                seconds: 13,
                nanoseconds: 2_500,
            },
            correction_sync_ns: 0,
            correction_delay_ns: 0,
        },
        FourTimestampSample {
            sequence_id: 14,
            t1: PtpTimestamp {
                seconds: 14,
                nanoseconds: 5_000,
            },
            t2: PtpTimestamp {
                seconds: 14,
                nanoseconds: 1_000,
            },
            t3: PtpTimestamp {
                seconds: 14,
                nanoseconds: 5_000,
            },
            t4: PtpTimestamp {
                seconds: 14,
                nanoseconds: 1_000,
            },
            correction_sync_ns: 0,
            correction_delay_ns: 0,
        },
    ];

    let report = filter_delay_offset_spikes(&samples, &cfg);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.accepted.len(), 3);
        assert!(rep.rejected_sequences.contains_key(&13));
        assert!(rep.rejected_sequences.contains_key(&14));
        assert_eq!(rep.median_path_delay_ns, Some(500));
        assert_eq!(rep.median_offset_ns, Some(10));
    }
}

#[test]
fn test_validate_bmca_topology_report_and_domain_mismatch() {
    let ds1 = make_dataset(1, 128, 6, 0x20, 1000, 128, 1, (1, 1), (9, 1), 9);
    let mut ds2 = make_dataset(2, 128, 6, 0x20, 1000, 128, 1, (2, 1), (9, 2), 9);
    ds2.domain_number = 2;
    assert!(compare_datasets(&ds1, &ds2).is_err());

    let cfg = SpikeFilterConfig {
        max_abs_offset_ns: 50_000,
        max_delay_ns: 100_000,
        mad_multiplier: 4.0,
        min_samples_for_mad: 3,
    };
    let report = validate_bmca_topology(MediaPtpProfile::Aes67, 0, &[ds1], &[], &cfg);
    assert!(report.is_valid());
    assert_eq!(report.winner_port, Some(make_port(9, 1)));

    let invalid = validate_bmca_topology(MediaPtpProfile::Aes67, 200, &[], &[], &cfg);
    assert!(!invalid.is_valid());
    assert!(!invalid.issues.is_empty());
}
