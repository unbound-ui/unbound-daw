use super::{
    AnnounceDataset, BmcaDecision, BmcaTieBreakReason, ClockAccuracy, ClockIdentity, ClockQuality,
    DomainIsolationPolicy, DomainProfile, PortIdentity, PtpBmcaError, PtpDomainBmcaRegistry,
    PtpDomainNumber, PtpPortState, compare_datasets,
};

fn make_dataset(
    domain: u8,
    id: u64,
    priority1: u8,
    clock_class: u8,
    accuracy: ClockAccuracy,
    variance: u16,
    priority2: u8,
    steps_removed: u16,
    is_local: bool,
) -> AnnounceDataset {
    let clock_id = match ClockIdentity::from_u64(id) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            unreachable_fallback()
        }
    };
    let port_id = match PortIdentity::new(clock_id, 1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            unreachable_port()
        }
    };
    let domain_num = match PtpDomainNumber::new(domain) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            PtpDomainNumber::aes67_default()
        }
    };
    let quality = match ClockQuality::new(clock_class, accuracy, variance) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            ClockQuality {
                clock_class: 248,
                clock_accuracy: ClockAccuracy::Unknown,
                offset_scaled_log_variance: 0xffff,
            }
        }
    };
    AnnounceDataset {
        domain_number: domain_num,
        priority1,
        clock_quality: quality,
        priority2,
        grandmaster_identity: clock_id,
        steps_removed,
        sender: port_id,
        receiver: port_id,
        sequence_id: 1,
        announce_interval_ms: 125,
        last_received_ms: 1_000,
        is_local,
    }
}

fn unreachable_fallback() -> ClockIdentity {
    match ClockIdentity::from_bytes([1, 0, 0, 0, 0, 0, 0, 1]) {
        Ok(v) => v,
        Err(_) => loop {},
    }
}

fn unreachable_port() -> PortIdentity {
    PortIdentity {
        clock_identity: unreachable_fallback(),
        port_number: 1,
    }
}

#[test]
fn domain_number_and_chinese_errors() {
    assert_eq!(PtpDomainNumber::aes67_default().get(), 0);
    assert_eq!(PtpDomainNumber::smpte2059_default().get(), 127);

    let err = PtpDomainNumber::new(128).err();
    assert!(matches!(err, Some(PtpBmcaError::InvalidDomainNumber(128))));
    if let Some(e) = err {
        assert!(e.to_string().contains("非法的 PTP 域号 128"));
    }

    let zero_id = ClockIdentity::from_bytes([0; 8]).err();
    assert!(matches!(zero_id, Some(PtpBmcaError::InvalidClockIdentity)));
    if let Some(e) = zero_id {
        assert!(e.to_string().contains("非法的时钟标识"));
    }
}

#[test]
fn bmca_priority1_and_priority2_tie_break() {
    let a = make_dataset(
        0,
        0x0011_2233_4455_6677,
        120,
        248,
        ClockAccuracy::Within1Us,
        100,
        128,
        0,
        true,
    );
    let b = make_dataset(
        0,
        0x0011_2233_4455_6688,
        128,
        6,
        ClockAccuracy::Within25Ns,
        10,
        10,
        0,
        false,
    );
    assert_eq!(
        compare_datasets(&a, &b),
        BmcaDecision::ABetter(BmcaTieBreakReason::Priority1)
    );

    let c = make_dataset(
        0,
        0x0011_2233_4455_6699,
        128,
        248,
        ClockAccuracy::Within1Us,
        100,
        120,
        0,
        false,
    );
    let d = make_dataset(
        0,
        0x0011_2233_4455_66aa,
        128,
        248,
        ClockAccuracy::Within1Us,
        100,
        128,
        0,
        false,
    );
    assert_eq!(
        compare_datasets(&c, &d),
        BmcaDecision::ABetter(BmcaTieBreakReason::Priority2)
    );
}

#[test]
fn bmca_clock_quality_cascade_and_gm_id() {
    let a = make_dataset(
        0,
        0x1000_0000_0000_0002,
        128,
        6,
        ClockAccuracy::Within100Ns,
        50,
        128,
        0,
        false,
    );
    let b = make_dataset(
        0,
        0x1000_0000_0000_0001,
        128,
        13,
        ClockAccuracy::Within25Ns,
        10,
        1,
        0,
        false,
    );
    assert_eq!(
        compare_datasets(&a, &b),
        BmcaDecision::ABetter(BmcaTieBreakReason::ClockClass)
    );

    let c = make_dataset(
        0,
        0x1000_0000_0000_0002,
        128,
        6,
        ClockAccuracy::Within25Ns,
        50,
        128,
        0,
        false,
    );
    let d = make_dataset(
        0,
        0x1000_0000_0000_0001,
        128,
        6,
        ClockAccuracy::Within100Ns,
        10,
        1,
        0,
        false,
    );
    assert_eq!(
        compare_datasets(&c, &d),
        BmcaDecision::ABetter(BmcaTieBreakReason::ClockAccuracy)
    );

    let e = make_dataset(
        0,
        0x1000_0000_0000_0002,
        128,
        6,
        ClockAccuracy::Within25Ns,
        20,
        128,
        0,
        false,
    );
    let f = make_dataset(
        0,
        0x1000_0000_0000_0001,
        128,
        6,
        ClockAccuracy::Within25Ns,
        30,
        1,
        0,
        false,
    );
    assert_eq!(
        compare_datasets(&e, &f),
        BmcaDecision::ABetter(BmcaTieBreakReason::OffsetScaledLogVariance)
    );

    let g = make_dataset(
        0,
        0x1000_0000_0000_0001,
        128,
        6,
        ClockAccuracy::Within25Ns,
        20,
        128,
        0,
        false,
    );
    let h = make_dataset(
        0,
        0x1000_0000_0000_0002,
        128,
        6,
        ClockAccuracy::Within25Ns,
        20,
        128,
        0,
        false,
    );
    assert_eq!(
        compare_datasets(&g, &h),
        BmcaDecision::ABetter(BmcaTieBreakReason::GrandmasterIdentity)
    );
}

#[test]
fn bmca_same_gm_topology_steps_removed() {
    let mut a = make_dataset(
        0,
        0x0011_2233_4455_0001,
        128,
        6,
        ClockAccuracy::Within25Ns,
        10,
        128,
        1,
        false,
    );
    let mut b = a;
    b.steps_removed = 3;
    a.sender = match PortIdentity::new(a.grandmaster_identity, 2) {
        Ok(v) => v,
        Err(_) => unreachable_port(),
    };
    assert_eq!(
        compare_datasets(&a, &b),
        BmcaDecision::ABetterByTopology(BmcaTieBreakReason::StepsRemoved)
    );
}

#[test]
fn cross_domain_isolation_and_quarantine() {
    let domain0 = PtpDomainNumber::aes67_default();
    let policy =
        match DomainIsolationPolicy::new(domain0, DomainProfile::Aes67Media, true, 2, false, 3) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
    let local = make_dataset(
        0,
        0x00aa_bbcc_ddee_0001,
        128,
        248,
        ClockAccuracy::Within1Us,
        1000,
        128,
        0,
        true,
    );
    let mut registry = PtpDomainBmcaRegistry::new();
    assert!(registry.create_domain(policy, local).is_ok());

    let foreign_wrong_domain = make_dataset(
        127,
        0x00aa_bbcc_ddee_00ff,
        10,
        6,
        ClockAccuracy::Within25Ns,
        10,
        10,
        0,
        false,
    );

    let first_err = registry.ingest_announce(domain0, foreign_wrong_domain, 1000);
    assert!(matches!(
        first_err,
        Err(PtpBmcaError::CrossDomainViolation {
            target_domain: 0,
            incoming_domain: 127,
            ..
        })
    ));

    let second_err = registry.ingest_announce(domain0, foreign_wrong_domain, 1125);
    assert!(matches!(
        second_err,
        Err(PtpBmcaError::CrossDomainViolation { .. })
    ));

    let valid_domain_same_sender = make_dataset(
        0,
        0x00aa_bbcc_ddee_00ff,
        10,
        6,
        ClockAccuracy::Within25Ns,
        10,
        10,
        0,
        false,
    );
    let quarantined_err = registry.ingest_announce(domain0, valid_domain_same_sender, 1250);
    assert!(matches!(
        quarantined_err,
        Err(PtpBmcaError::SenderQuarantined {
            domain_number: 0,
            ..
        })
    ));

    let snapshot = registry.audit_isolation_snapshot();
    assert_eq!(snapshot.total_rejected_cross_domain, 3);
    let entry = snapshot.domains.get(&0);
    assert!(entry.is_some());
    if let Some(d0) = entry {
        assert_eq!(d0.quarantined_senders.len(), 1);
    }
}

#[test]
fn arbitration_expiry_and_priority_update() {
    let domain0 = PtpDomainNumber::aes67_default();
    let policy =
        match DomainIsolationPolicy::new(domain0, DomainProfile::Aes67Media, true, 3, false, 3) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "{e}");
                return;
            }
        };
    let local = make_dataset(
        0,
        0x0011_0000_0000_0002,
        128,
        248,
        ClockAccuracy::Within10Us,
        500,
        128,
        0,
        true,
    );
    let better_foreign = make_dataset(
        0,
        0x0011_0000_0000_0001,
        120,
        248,
        ClockAccuracy::Within10Us,
        500,
        128,
        0,
        false,
    );

    let mut registry = PtpDomainBmcaRegistry::new();
    assert!(registry.create_domain(policy, local).is_ok());
    assert!(
        registry
            .ingest_announce(domain0, better_foreign, 1000)
            .is_ok()
    );

    let res1 = registry.arbitrate_domain(domain0);
    assert!(res1.is_ok());
    if let Ok(r) = res1 {
        assert_eq!(r.port_state, PtpPortState::Slave);
        assert_eq!(r.winning_grandmaster, better_foreign.grandmaster_identity);
        assert_eq!(r.tie_break_reason, BmcaTieBreakReason::Priority1);
        assert!(r.grandmaster_changed);
        assert_eq!(r.election_epoch, 1);
    }

    assert!(registry.update_local_priorities(domain0, 100, 128).is_ok());
    let res2 = registry.arbitrate_domain(domain0);
    assert!(res2.is_ok());
    if let Ok(r) = res2 {
        assert_eq!(r.port_state, PtpPortState::Master);
        assert_eq!(r.winning_grandmaster, local.grandmaster_identity);
        assert!(r.grandmaster_changed);
        assert_eq!(r.election_epoch, 2);
    }

    let evicted = registry.evict_expired(domain0, 2000);
    assert_eq!(evicted, Ok(1));

    let res3 = registry.arbitrate_domain(domain0);
    assert!(res3.is_ok());
    if let Ok(r) = res3 {
        assert_eq!(r.port_state, PtpPortState::Master);
        assert_eq!(r.candidate_count, 1);
    }
}

#[test]
fn multi_domain_isolation_and_deterministic_fingerprint() {
    let d0 = PtpDomainNumber::aes67_default();
    let d127 = PtpDomainNumber::smpte2059_default();

    let mut registry = PtpDomainBmcaRegistry::new();
    let p0 = match DomainIsolationPolicy::new(d0, DomainProfile::Aes67Media, true, 3, false, 3) {
        Ok(v) => v,
        Err(_) => return,
    };
    let p127 =
        match DomainIsolationPolicy::new(d127, DomainProfile::Smpte2059Broadcast, true, 3, true, 3)
        {
            Ok(v) => v,
            Err(_) => return,
        };
    assert!(
        registry
            .create_domain(
                p0,
                make_dataset(
                    0,
                    0x01,
                    128,
                    248,
                    ClockAccuracy::Within1Us,
                    100,
                    128,
                    0,
                    true
                ),
            )
            .is_ok()
    );
    assert!(
        registry
            .create_domain(
                p127,
                make_dataset(
                    127,
                    0x02,
                    128,
                    255,
                    ClockAccuracy::Unknown,
                    0xffff,
                    128,
                    0,
                    true
                ),
            )
            .is_ok()
    );
    assert!(
        registry
            .ingest_announce(
                d127,
                make_dataset(
                    127,
                    0x03,
                    64,
                    6,
                    ClockAccuracy::Within25Ns,
                    10,
                    64,
                    0,
                    false
                ),
                500,
            )
            .is_ok()
    );

    let r0 = registry.arbitrate_domain(d0);
    let r127 = registry.arbitrate_domain(d127);
    assert!(r0.is_ok() && r127.is_ok());
    if let (Ok(a), Ok(b)) = (r0, r127) {
        assert_eq!(a.port_state, PtpPortState::Master);
        assert_eq!(b.port_state, PtpPortState::Slave);
    }

    let snap1 = registry.audit_isolation_snapshot();
    let snap2 = registry.audit_isolation_snapshot();
    assert_eq!(snap1.fingerprint, snap2.fingerprint);
    assert_eq!(snap1.domains.len(), 2);
}
